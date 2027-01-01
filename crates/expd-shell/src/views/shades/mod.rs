//! Unified lazy `TopMorphShade` Wayland overlay hosting all 5 Phase 3 shades inside ONE
//! GPU surface (`calendar`, `media`, `mediaVolume`, `keyboard`, `notifications`, `qs`):
//! - Powered by `expd_ui::MorphBox` (dual-spring width & height morphing, zero text-wrap flicker)
//! - Smooth horizontal card X glide (`SPATIAL_DEFAULT`) when switching directly between shades
//! - Crisp pop-in / pop-out spring (`scale 0.86 <-> 1.0`, `translate_y ±12 <-> 0`, `opacity 0 <-> 1`)
//! - Transparent backdrop click-to-dismiss + `Esc` subpage-back / close + `260ms` DPMS close failsafe

pub mod calendar;
pub mod keyboard;
pub mod media;
pub mod notifications;
pub mod quick_settings;

use calendar::{CalendarShadeMessage, CalendarShadeState};
use expd_core::audio::AudioState;
use expd_core::backlight::BacklightState;
use expd_core::bluetooth::BluetoothState;
use expd_core::calendar::CalendarState;
use expd_core::config::ShellConfig;
use expd_core::mpris::MediaState;
use expd_core::network::NetworkState;
use expd_core::notifications::NotificationEntry;
use expd_core::power_profiles::PowerProfileState;
use expd_core::runtime::MemoryStats;
use expd_core::umbriel::UmbrielState;
use expd_core::upower::BatteryState;
use expd_ui::icons::AppIconCache;
use expd_ui::motion::{EFFECTS_FAST, MotionScale, SPATIAL_DEFAULT, SPATIAL_FAST, Spring};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::{MorphBox, UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::{
    Border, Color, Element, Event, Length, Padding, Point, Rectangle, Shadow, Size, Transformation,
    Vector, mouse, window,
};
use keyboard::KeyboardShadeMessage;
use media::{MediaShadeMessage, MediaShadeState};
use notifications::{NotificationsShadeMessage, NotificationsShadeState};
use quick_settings::{QsContext, QsMessage, QsPage, QsShadeState};
use std::cell::RefCell;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadeKind {
    Calendar,
    Media,
    MediaVolume,
    Keyboard,
    Notifications,
    QuickSettings,
}

impl ShadeKind {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "calendar" => Some(Self::Calendar),
            "media" => Some(Self::Media),
            "mediavolume" | "media-volume" | "media_volume" => Some(Self::MediaVolume),
            "keyboard" | "kb" => Some(Self::Keyboard),
            "notifications" | "notif" => Some(Self::Notifications),
            "qs" | "quicksettings" | "quick-settings" => Some(Self::QuickSettings),
            _ => None,
        }
    }

    pub fn bar_id(self) -> &'static str {
        match self {
            Self::Calendar => "calendar",
            Self::Media | Self::MediaVolume => "media",
            Self::Keyboard => "keyboard",
            Self::Notifications => "notifications",
            Self::QuickSettings => "qs",
        }
    }

    pub fn preferred_width(self) -> f32 {
        match self {
            Self::Calendar => 324.0,
            Self::Media => 396.0,
            Self::MediaVolume => 276.0,
            Self::Keyboard => 312.0,
            Self::Notifications => 388.0,
            Self::QuickSettings => 372.0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ShadeMessage {
    BackdropClicked,
    Calendar(CalendarShadeMessage),
    Media(MediaShadeMessage),
    Keyboard(KeyboardShadeMessage),
    Notifications(NotificationsShadeMessage),
    Qs(QsMessage),
}

#[derive(Debug, Clone)]
pub enum ShadeSurfaceAction {
    None,
    Open {
        output_key: Option<u32>,
        exclusive_keyboard: bool,
    },
    Close(window::Id),
    UpdateKeyboard {
        id: window::Id,
        exclusive: bool,
    },
}

pub struct TopShadeState {
    pub surface_id: Option<window::Id>,
    pub active: Option<ShadeKind>,
    pub rendered: Option<ShadeKind>,
    pub output_key: Option<u32>,
    pub media_volume_anchor_x: Option<f32>,

    // Animations
    pub awaiting_surface_map: bool,
    surface_opened_at: Option<Instant>,
    pub open_spring: Spring,
    pub fade_spring: Spring,
    close_started_at: Option<Instant>,
    exclusive_kb: bool,

    // Per-shade sub-states
    pub qs: QsShadeState,
    pub media: MediaShadeState,
    pub notifications: NotificationsShadeState,
    pub calendar: CalendarShadeState,
}

impl Default for TopShadeState {
    fn default() -> Self {
        Self {
            surface_id: None,
            active: None,
            rendered: None,
            output_key: None,
            media_volume_anchor_x: None,
            awaiting_surface_map: false,
            surface_opened_at: None,
            open_spring: Spring::new_normalized(0.0, SPATIAL_FAST),
            fade_spring: Spring::new_normalized(0.0, EFFECTS_FAST),
            close_started_at: None,
            exclusive_kb: false,
            qs: QsShadeState::default(),
            media: MediaShadeState::default(),
            notifications: NotificationsShadeState::default(),
            calendar: CalendarShadeState::default(),
        }
    }
}

impl TopShadeState {
    pub fn is_open(&self) -> bool {
        self.active.is_some()
    }

    pub fn active_bar_id(&self) -> Option<&'static str> {
        self.active.map(ShadeKind::bar_id)
    }

    pub fn needs_exclusive_keyboard(&self) -> bool {
        match self.active {
            Some(ShadeKind::Calendar) => self.calendar.composer_open,
            Some(ShadeKind::QuickSettings) => self.qs.has_text_input(),
            _ => false,
        }
    }

    pub fn sync_keyboard_mode(&mut self) -> ShadeSurfaceAction {
        let want = self.needs_exclusive_keyboard();
        if want != self.exclusive_kb
            && let Some(id) = self.surface_id
        {
            self.exclusive_kb = want;
            return ShadeSurfaceAction::UpdateKeyboard {
                id,
                exclusive: want,
            };
        }
        ShadeSurfaceAction::None
    }

    pub fn toggle(
        &mut self,
        kind: ShadeKind,
        qs_page: Option<QsPage>,
        anchor_x: Option<f32>,
        output_key: Option<u32>,
        cfg: &ShellConfig,
    ) -> ShadeSurfaceAction {
        if self.active == Some(kind) && qs_page.is_none() {
            return self.close();
        }
        self.open(kind, qs_page, anchor_x, output_key, cfg)
    }

    pub fn open(
        &mut self,
        kind: ShadeKind,
        qs_page: Option<QsPage>,
        anchor_x: Option<f32>,
        output_key: Option<u32>,
        cfg: &ShellConfig,
    ) -> ShadeSurfaceAction {
        self.close_started_at = None;
        self.media_volume_anchor_x = anchor_x;
        self.output_key = output_key;

        if kind == ShadeKind::Calendar {
            self.calendar.reset_to_today();
        }
        if kind != ShadeKind::Media {
            self.media.player_menu_open = false;
        }
        if kind == ShadeKind::QuickSettings {
            let page = qs_page.unwrap_or(QsPage::Main);
            self.qs.page = page;
            self.qs.wifi_pw_target = None;
            self.qs.hotspot_form_open = false;
            if page == QsPage::Edit {
                self.qs.load_edit_from_config(cfg);
            }
        }

        let was_mapped = self.surface_id.is_some();
        self.active = Some(kind);
        self.rendered = Some(kind);
        emit_ui_interaction(UiInteractionEvent::PanelOpen);

        if was_mapped {
            self.awaiting_surface_map = false;
            self.open_spring.set_target(1.0);
            self.fade_spring.set_target(1.0);
            self.sync_keyboard_mode()
        } else {
            self.open_spring.snap(0.0);
            self.fade_spring.snap(0.0);
            self.awaiting_surface_map = true;
            self.surface_opened_at = Some(Instant::now());
            self.exclusive_kb = self.needs_exclusive_keyboard();
            ShadeSurfaceAction::Open {
                output_key,
                exclusive_keyboard: self.exclusive_kb,
            }
        }
    }

    pub fn on_surface_opened(&mut self) {
        if self.awaiting_surface_map && self.active.is_some() {
            self.awaiting_surface_map = false;
            self.open_spring.set_target(1.0);
            self.fade_spring.set_target(1.0);
        }
    }

    pub fn close(&mut self) -> ShadeSurfaceAction {
        if self.active.is_none() && self.surface_id.is_none() {
            return ShadeSurfaceAction::None;
        }
        self.active = None;
        self.awaiting_surface_map = false;
        self.media.player_menu_open = false;
        self.calendar.composer_open = false;
        self.qs.wifi_pw_target = None;
        self.qs.hotspot_form_open = false;
        emit_ui_interaction(UiInteractionEvent::PanelClose);

        if self.surface_id.is_some() {
            self.open_spring.set_target(0.0);
            self.fade_spring.set_target(0.0);
            self.close_started_at = Some(Instant::now());
        } else {
            self.rendered = None;
        }
        ShadeSurfaceAction::None
    }

    pub fn is_animating(&self, media_playing: bool) -> bool {
        if self.awaiting_surface_map {
            return true;
        }
        if !self.open_spring.is_settled() || !self.fade_spring.is_settled() {
            return true;
        }
        if self.close_started_at.is_some() {
            return true;
        }
        if self.rendered == Some(ShadeKind::Media) && self.media.is_animating(media_playing) {
            return true;
        }
        false
    }

    pub fn tick(
        &mut self,
        now: Instant,
        dt: f32,
        media_playing: bool,
        scale: MotionScale,
    ) -> ShadeSurfaceAction {
        // Fallback if WindowOpened wasn't delivered within 60ms
        if self.awaiting_surface_map
            && self
                .surface_opened_at
                .is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_millis(60))
        {
            self.on_surface_opened();
        }

        if dt > 0.0 {
            self.open_spring.step(dt, scale);
            self.fade_spring.step(dt, scale);
            if self.rendered == Some(ShadeKind::Media) {
                self.media.tick(now, dt, media_playing, scale);
            }
        }

        if let Some(t0) = self.close_started_at {
            let timed_out = now.saturating_duration_since(t0) >= Duration::from_millis(260);
            let settled = self.fade_spring.value() <= 0.02 && self.open_spring.value() <= 0.04;
            if timed_out || settled {
                self.close_started_at = None;
                self.rendered = None;
                self.exclusive_kb = false;
                if let Some(id) = self.surface_id.take() {
                    return ShadeSurfaceAction::Close(id);
                }
            }
        }

        ShadeSurfaceAction::None
    }
}

pub struct TopShadeContext<'a> {
    pub state: &'a TopShadeState,
    pub cfg: &'a ShellConfig,
    pub theme: &'a ExpdTheme,
    pub compositor: &'a UmbrielState,
    pub audio: &'a AudioState,
    pub backlight: &'a BacklightState,
    pub media: &'a MediaState,
    pub network: &'a NetworkState,
    pub bluetooth: &'a BluetoothState,
    pub power: &'a PowerProfileState,
    pub battery: &'a BatteryState,
    pub notifications: &'a [NotificationEntry],
    pub dnd: bool,
    pub calendar: &'a CalendarState,
    pub memory: MemoryStats,
    pub icon_cache: &'a RefCell<AppIconCache>,
    pub now_local: chrono::DateTime<chrono::Local>,
    pub from_bottom: bool,
    pub motion_scale: MotionScale,
}

pub fn view<'a>(ctx: &TopShadeContext<'a>) -> Element<'a, ShadeMessage> {
    let Some(kind) = ctx.state.rendered else {
        return iced::widget::Space::new()
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    };

    let c = ctx.theme.colors;
    let is_media = kind == ShadeKind::Media;

    let inner: Element<'a, ShadeMessage> = match kind {
        ShadeKind::Keyboard => keyboard::view(ctx.compositor, ctx.theme).map(ShadeMessage::Keyboard),
        ShadeKind::Calendar => calendar::view(
            &ctx.state.calendar,
            ctx.calendar,
            ctx.now_local,
            ctx.cfg.appearance.use_24h_clock,
            ctx.theme,
        )
        .map(ShadeMessage::Calendar),
        ShadeKind::Media => {
            media::view_media(&ctx.state.media, ctx.media, ctx.icon_cache, ctx.theme)
                .map(ShadeMessage::Media)
        }
        ShadeKind::MediaVolume => {
            media::view_media_volume(ctx.media, ctx.audio, ctx.icon_cache, ctx.theme)
                .map(ShadeMessage::Media)
        }
        ShadeKind::Notifications => notifications::view(
            &ctx.state.notifications,
            ctx.notifications,
            ctx.dnd,
            ctx.icon_cache,
            ctx.theme,
        )
        .map(ShadeMessage::Notifications),
        ShadeKind::QuickSettings => {
            let qs_ctx = QsContext {
                state: &ctx.state.qs,
                cfg: ctx.cfg,
                audio: ctx.audio,
                backlight: ctx.backlight,
                network: ctx.network,
                bluetooth: ctx.bluetooth,
                power: ctx.power,
                battery: ctx.battery,
                dnd: ctx.dnd,
                memory: ctx.memory,
                theme: ctx.theme,
            };
            quick_settings::view(&qs_ctx).map(ShadeMessage::Qs)
        }
    };

    let pad = if is_media {
        Padding::from(0.0)
    } else if kind == ShadeKind::MediaVolume {
        Padding::from(12.0)
    } else if kind == ShadeKind::Notifications {
        Padding::from(14.0)
    } else {
        Padding::from(16.0)
    };

    let bg = if is_media {
        c.surface_container
    } else {
        c.glass_surface()
    };
    let border_col = if is_media {
        Color::from_rgba(1.0, 1.0, 1.0, 0.16)
    } else {
        c.glass_border()
    };

    let card = MorphBox::new(inner, kind.preferred_width())
        .min_height(76.0)
        .max_height(820.0)
        .padding(pad)
        .background(bg)
        .border(Border {
            color: border_col,
            width: 1.0,
            radius: 28.0.into(),
        })
        .shadow(Shadow {
            color: with_alpha(Color::BLACK, 0.28),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        })
        .preset(SPATIAL_DEFAULT)
        .motion_scale(ctx.motion_scale);

    Element::new(ShadeHost {
        card: card.into(),
        kind,
        media_volume_anchor_x: ctx.state.media_volume_anchor_x,
        from_bottom: ctx.from_bottom,
        open_p: ctx.state.open_spring.value().clamp(0.0, 1.15),
        fade_p: ctx.state.fade_spring.value().clamp(0.0, 1.0),
        motion_scale: ctx.motion_scale,
    })
}

// ───────────────────── Custom ShadeHost Positioning & Glide Widget ─────────────────────

struct ShadeHostState {
    card_x: Spring,
    initialized: bool,
    last_frame: Option<Instant>,
}

impl Default for ShadeHostState {
    fn default() -> Self {
        Self {
            card_x: Spring::new(0.0, SPATIAL_DEFAULT),
            initialized: false,
            last_frame: None,
        }
    }
}

struct ShadeHost<'a> {
    card: Element<'a, ShadeMessage>,
    kind: ShadeKind,
    media_volume_anchor_x: Option<f32>,
    from_bottom: bool,
    open_p: f32,
    fade_p: f32,
    motion_scale: MotionScale,
}

impl<'a> ShadeHost<'a> {
    fn target_x(&self, vw: f32, card_w: f32) -> f32 {
        match self.kind {
            ShadeKind::Calendar => 12.0,
            ShadeKind::MediaVolume => {
                let ax = self
                    .media_volume_anchor_x
                    .unwrap_or_else(|| vw - card_w * 0.5 - 72.0);
                (ax - card_w * 0.5).clamp(12.0, (vw - card_w - 12.0).max(12.0))
            }
            ShadeKind::Media => (vw - card_w - 72.0).max(12.0),
            ShadeKind::Keyboard | ShadeKind::Notifications | ShadeKind::QuickSettings => {
                (vw - card_w - 12.0).max(12.0)
            }
        }
    }
}

impl<'a> Widget<ShadeMessage, iced::Theme, iced::Renderer> for ShadeHost<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ShadeHostState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ShadeHostState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.card)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.card));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_mut::<ShadeHostState>();
        let vp = limits.max();
        let card_limits = Limits::new(Size::ZERO, Size::new((vp.width - 24.0).max(120.0), (vp.height - 20.0).max(120.0)));
        let mut card_node =
            self.card
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &card_limits);
        let card_sz = card_node.size();

        let tx = self.target_x(vp.width, card_sz.width);
        if !state.initialized {
            state.card_x.snap(tx);
            state.initialized = true;
        } else if (state.card_x.target() - tx).abs() > 0.5 {
            state.card_x.set_target(tx);
        }

        let x = state
            .card_x
            .value()
            .clamp(8.0, (vp.width - card_sz.width - 8.0).max(8.0));
        let y = if self.from_bottom {
            (vp.height - card_sz.height - 6.0).max(6.0)
        } else {
            6.0
        };
        card_node.move_to_mut(Point::new(x, y));

        Node::with_children(vp, vec![card_node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, ShadeMessage>,
        viewport: &Rectangle,
    ) {
        let card_layout = layout.children().next().unwrap();
        let card_bounds = card_layout.bounds();

        // Click outside the card dismisses the shade immediately.
        if let Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left | mouse::Button::Right,
        )) = event
            && !cursor.is_over(card_bounds)
            && cursor.position().is_some()
        {
            shell.publish(ShadeMessage::BackdropClicked);
            shell.capture_event();
            return;
        }

        self.card.as_widget_mut().update(
            &mut tree.children[0],
            event,
            card_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let state = tree.state.downcast_mut::<ShadeHostState>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if !state.card_x.is_settled() {
                let dt = match state.last_frame {
                    Some(prev) => {
                        let el = now.saturating_duration_since(prev);
                        if el < Duration::from_millis(2) {
                            shell.request_redraw();
                            return;
                        }
                        el.as_secs_f32()
                    }
                    None => 1.0 / 60.0,
                };
                state.last_frame = Some(*now);
                let moving = state.card_x.step(dt, self.motion_scale);
                shell.invalidate_layout();
                if moving {
                    shell.request_redraw();
                } else {
                    state.last_frame = None;
                }
            } else {
                state.last_frame = None;
            }
        } else if !state.card_x.is_settled() {
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let card_layout = layout.children().next().unwrap();
        if cursor.is_over(card_layout.bounds()) {
            self.card.as_widget().mouse_interaction(
                &tree.children[0],
                card_layout,
                cursor,
                viewport,
                renderer,
            )
        } else {
            mouse::Interaction::default()
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.card.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        if self.fade_p <= 0.01 {
            return;
        }
        let card_layout = layout.children().next().unwrap();
        let b = card_layout.bounds();

        let p = self.open_p;
        let scale = (0.88 + 0.12 * p).clamp(0.84, 1.05);
        let dy = (1.0 - p) * if self.from_bottom { 12.0 } else { -12.0 };

        let needs_tx = (scale - 1.0).abs() > 0.002 || dy.abs() > 0.2;
        if needs_tx {
            let pivot_x = match self.kind {
                ShadeKind::Calendar => b.x,
                ShadeKind::MediaVolume => b.center_x(),
                _ => b.x + b.width,
            };
            let pivot_y = if self.from_bottom { b.y + b.height } else { b.y };
            let tx = Transformation::translate(pivot_x, pivot_y + dy)
                * Transformation::scale(scale)
                * Transformation::translate(-pivot_x, -pivot_y);
            renderer.with_transformation(tx, |renderer| {
                self.card.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    card_layout,
                    cursor,
                    viewport,
                );
            });
        } else {
            self.card.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                card_layout,
                cursor,
                viewport,
            );
        }
    }
}
