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
use expd_ui::motion::{MotionScale, SPATIAL_DEFAULT, Spring, SpringPreset};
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
    SurfaceConfigured,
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

/// Exact `v2.1.0` `TopMorphShade.qml` pop spring (`scale: 0.86 -> 1.0`, `y: -12 -> 0`).
const SHADE_POP: SpringPreset = SpringPreset {
    stiffness: 480.0,
    damping: 23.5,
};
const OPEN_FADE_MS: f32 = 110.0;
const CLOSE_FADE_MS: f32 = 120.0;
const CLOSE_MOTION_MS: f32 = 130.0;
const SLIDE_SWITCH_MS: f32 = 210.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShadeAnimPhase {
    Hidden,
    AwaitingConfigure,
    Open,
    Closing,
}

pub struct TopShadeState {
    pub surface_id: Option<window::Id>,
    pub active: Option<ShadeKind>,
    pub rendered: Option<ShadeKind>,
    pub outgoing: Option<ShadeKind>,
    pub output_key: Option<u32>,
    pub media_volume_anchor_x: Option<f32>,

    // Animations (synced to exact first configured Wayland frame!)
    phase: ShadeAnimPhase,
    pub awaiting_surface_map: bool,
    surface_opened_at: Option<Instant>,
    fade_in_at: Option<Instant>,
    close_started_at: Option<Instant>,
    pub open_spring: Spring,
    pub opacity: f32,
    pub close_t: f32,
    // Cross-shade dual horizontal morph slide (`210ms OutCubic`, `0.0 -> 1.0`)
    slide_started_at: Option<Instant>,
    pub slide_dir: f32,
    pub morph_slide_t: f32,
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
            outgoing: None,
            output_key: None,
            media_volume_anchor_x: None,
            phase: ShadeAnimPhase::Hidden,
            awaiting_surface_map: false,
            surface_opened_at: None,
            fade_in_at: None,
            close_started_at: None,
            open_spring: Spring::new_normalized(0.0, SHADE_POP),
            opacity: 0.0,
            close_t: 0.0,
            slide_started_at: None,
            slide_dir: 1.0,
            morph_slide_t: 1.0,
            exclusive_kb: false,
            qs: QsShadeState::default(),
            media: MediaShadeState::default(),
            notifications: NotificationsShadeState::default(),
            calendar: CalendarShadeState::default(),
        }
    }
}

impl TopShadeState {
    fn shade_order(kind: ShadeKind) -> i32 {
        match kind {
            ShadeKind::Calendar => 0,
            ShadeKind::Media | ShadeKind::MediaVolume => 1,
            ShadeKind::Keyboard => 2,
            ShadeKind::Notifications => 3,
            ShadeKind::QuickSettings => 4,
        }
    }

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
        notifications: &[NotificationEntry],
    ) -> ShadeSurfaceAction {
        if self.active == Some(kind) && qs_page.is_none() {
            return self.close();
        }
        self.open(kind, qs_page, anchor_x, output_key, cfg, notifications)
    }

    pub fn open(
        &mut self,
        kind: ShadeKind,
        qs_page: Option<QsPage>,
        anchor_x: Option<f32>,
        output_key: Option<u32>,
        cfg: &ShellConfig,
        notifications: &[NotificationEntry],
    ) -> ShadeSurfaceAction {
        let now = Instant::now();
        let prev_rendered = self.rendered;
        self.close_started_at = None;
        self.close_t = 0.0;
        self.media_volume_anchor_x = anchor_x;
        self.output_key = output_key;

        if kind == ShadeKind::Calendar {
            self.calendar.reset_to_today();
        }
        if kind == ShadeKind::Notifications {
            self.notifications.reset_scroll(notifications);
        }
        if kind != ShadeKind::Media {
            self.media.player_menu_open = false;
        }
        let was_mapped = self.surface_id.is_some();
        if kind == ShadeKind::QuickSettings {
            let page = qs_page.unwrap_or(QsPage::Main);
            if was_mapped && prev_rendered == Some(ShadeKind::QuickSettings) {
                self.qs.navigate(page);
            } else {
                self.qs.reset_page(page);
                if was_mapped {
                    self.qs.start_tile_reveal();
                } else {
                    self.qs.prepare_tile_reveal();
                }
            }
            self.qs.wifi_pw_target = None;
            self.qs.hotspot_form_open = false;
            if page == QsPage::Edit {
                self.qs.load_edit_from_config(cfg);
            }
        }

        self.active = Some(kind);
        self.rendered = Some(kind);
        emit_ui_interaction(UiInteractionEvent::PanelOpen);

        if was_mapped {
            if let Some(prev) = prev_rendered
                && prev != kind
                && self.phase == ShadeAnimPhase::Open
            {
                self.slide_dir = if Self::shade_order(kind) >= Self::shade_order(prev) {
                    1.0
                } else {
                    -1.0
                };
                self.outgoing = Some(prev);
                self.slide_started_at = Some(now);
                self.morph_slide_t = 0.0;
            } else if prev_rendered == Some(kind) {
                // Same shade — keep any existing animation intact
            } else {
                self.outgoing = None;
                self.slide_started_at = None;
                self.morph_slide_t = 1.0;
            }
            if self.phase == ShadeAnimPhase::Closing || self.phase == ShadeAnimPhase::Hidden {
                self.phase = ShadeAnimPhase::Open;
                self.fade_in_at = Some(now);
                self.open_spring.set_target(1.0);
            }
            self.sync_keyboard_mode()
        } else {
            self.open_spring.snap(0.0);
            self.opacity = 0.0;
            self.outgoing = None;
            self.slide_started_at = None;
            self.morph_slide_t = 1.0;
            self.phase = ShadeAnimPhase::AwaitingConfigure;
            self.awaiting_surface_map = true;
            self.surface_opened_at = Some(now);
            self.fade_in_at = None;
            self.exclusive_kb = self.needs_exclusive_keyboard();
            ShadeSurfaceAction::Open {
                output_key,
                exclusive_keyboard: self.exclusive_kb,
            }
        }
    }

    /// Triggered once `ShadeHost` receives its first configured Wayland redraw (`vp.width > 100`),
    /// guaranteeing the fade-in & pop spring start at `t = 0` on-screen rather than during
    /// swapchain creation!
    pub fn on_surface_configured(&mut self) {
        if self.phase == ShadeAnimPhase::AwaitingConfigure && self.active.is_some() {
            let now = Instant::now();
            self.phase = ShadeAnimPhase::Open;
            self.awaiting_surface_map = false;
            self.fade_in_at = Some(now);
            self.open_spring.snap(0.0);
            self.open_spring.set_target(1.0);
            self.opacity = 0.0;
            if self.active == Some(ShadeKind::QuickSettings) {
                self.qs.start_tile_reveal();
            }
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
            self.phase = ShadeAnimPhase::Closing;
            self.close_started_at = Some(Instant::now());
            self.close_t = 0.0;
        } else {
            self.phase = ShadeAnimPhase::Hidden;
            self.rendered = None;
            self.opacity = 0.0;
        }
        ShadeSurfaceAction::None
    }

    pub fn is_animating(&self, media_playing: bool) -> bool {
        match self.phase {
            ShadeAnimPhase::Hidden => false,
            ShadeAnimPhase::AwaitingConfigure | ShadeAnimPhase::Closing => true,
            ShadeAnimPhase::Open => {
                !self.open_spring.is_settled()
                    || self.opacity < 0.999
                    || self.slide_started_at.is_some()
                    || (self.rendered == Some(ShadeKind::Media)
                        && self.media.is_animating(media_playing))
                    || (self.rendered == Some(ShadeKind::Calendar) && self.calendar.is_animating())
                    || (self.rendered == Some(ShadeKind::QuickSettings) && self.qs.is_animating())
                    || (self.rendered == Some(ShadeKind::Notifications)
                        && self.notifications.is_animating())
            }
        }
    }

    pub fn tick(
        &mut self,
        now: Instant,
        dt: f32,
        media: &MediaState,
        notifications: &[NotificationEntry],
        scale: MotionScale,
    ) -> ShadeSurfaceAction {
        // Failsafe fallback if Wayland configure never fires within 120ms
        if self.phase == ShadeAnimPhase::AwaitingConfigure
            && self
                .surface_opened_at
                .is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_millis(120))
        {
            self.on_surface_configured();
        }

        match self.phase {
            ShadeAnimPhase::Hidden | ShadeAnimPhase::AwaitingConfigure => {}
            ShadeAnimPhase::Open => {
                if dt > 0.0 {
                    self.open_spring.step(dt, scale);
                    if self.rendered == Some(ShadeKind::Media) {
                        self.media.tick(now, dt, media, scale);
                    }
                    if self.rendered == Some(ShadeKind::Calendar) {
                        self.calendar
                            .tick(now, dt, chrono::Local::now().date_naive(), scale);
                    }
                    if self.rendered == Some(ShadeKind::QuickSettings) {
                        self.qs.tick(now, dt, scale);
                    }
                    if self.rendered == Some(ShadeKind::Notifications) {
                        self.notifications.tick(dt, notifications, scale);
                    }
                }
                if let Some(t0) = self.fade_in_at {
                    let el_ms = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                    let raw = (el_ms / OPEN_FADE_MS).clamp(0.0, 1.0);
                    // Smooth OutQuad fade-in (0 -> 1)
                    self.opacity = 1.0 - (1.0 - raw) * (1.0 - raw);
                } else {
                    self.opacity = 1.0;
                }
                if let Some(t0) = self.slide_started_at {
                    let el_ms = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                    let dur = if scale.reduce_motion {
                        1.0
                    } else {
                        (SLIDE_SWITCH_MS / scale.speed.clamp(0.25, 4.0)).max(1.0)
                    };
                    let raw = (el_ms / dur).clamp(0.0, 1.0);
                    let eased = 1.0 - (1.0 - raw).powi(3);
                    self.morph_slide_t = eased;
                    if raw >= 1.0 {
                        self.slide_started_at = None;
                        self.outgoing = None;
                        self.morph_slide_t = 1.0;
                    }
                }
            }
            ShadeAnimPhase::Closing => {
                let t0 = self.close_started_at.unwrap_or(now);
                let el_ms = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                let m_raw = (el_ms / CLOSE_MOTION_MS).clamp(0.0, 1.0);
                // Exact v2.1.0: 130ms InCubic scale & slide + 120ms OutQuad opacity fade
                self.close_t = m_raw * m_raw * m_raw;
                let f_raw = (el_ms / CLOSE_FADE_MS).clamp(0.0, 1.0);
                let f_eased = 1.0 - (1.0 - f_raw) * (1.0 - f_raw);
                self.opacity = (1.0 - f_eased).max(0.0);

                if m_raw >= 1.0
                    || now.saturating_duration_since(t0) >= Duration::from_millis(260)
                {
                    self.phase = ShadeAnimPhase::Hidden;
                    self.close_started_at = None;
                    self.rendered = None;
                    self.outgoing = None;
                    self.slide_started_at = None;
                    self.morph_slide_t = 1.0;
                    self.exclusive_kb = false;
                    self.opacity = 0.0;
                    self.close_t = 0.0;
                    if let Some(id) = self.surface_id.take() {
                        return ShadeSurfaceAction::Close(id);
                    }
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

fn build_shade_body<'a>(
    kind: ShadeKind,
    ctx: &TopShadeContext<'a>,
    opacity: f32,
) -> Element<'a, ShadeMessage> {
    let faded_theme = ctx.theme.with_opacity(opacity.clamp(0.0, 1.0));
    let theme_ref = &faded_theme;
    match kind {
        ShadeKind::Keyboard => keyboard::view(ctx.compositor, theme_ref).map(ShadeMessage::Keyboard),
        ShadeKind::Calendar => calendar::view(
            &ctx.state.calendar,
            ctx.calendar,
            ctx.now_local,
            ctx.cfg.appearance.use_24h_clock,
            theme_ref,
        )
        .map(ShadeMessage::Calendar),
        ShadeKind::Media => media::view_media(
            &ctx.state.media,
            ctx.media,
            ctx.icon_cache,
            theme_ref,
            opacity.clamp(0.0, 1.0),
        )
        .map(ShadeMessage::Media),
        ShadeKind::MediaVolume => {
            media::view_media_volume(ctx.media, ctx.audio, ctx.icon_cache, theme_ref)
                .map(ShadeMessage::Media)
        }
        ShadeKind::Notifications => notifications::view(
            &ctx.state.notifications,
            ctx.notifications,
            ctx.dnd,
            ctx.icon_cache,
            theme_ref,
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
                theme: theme_ref,
            };
            quick_settings::view(&qs_ctx).map(ShadeMessage::Qs)
        }
    }
}

pub fn view<'a>(ctx: &TopShadeContext<'a>) -> Element<'a, ShadeMessage> {
    let Some(kind) = ctx.state.rendered else {
        return iced::widget::Space::new()
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    };

    let fade_p = ctx.state.opacity.clamp(0.0, 1.0);
    let is_media = kind == ShadeKind::Media;
    let in_morph = ctx.state.slide_started_at.is_some()
        && ctx.state.outgoing.is_some_and(|o| o != kind)
        && ctx.state.morph_slide_t < 1.0;

    let inner: Element<'a, ShadeMessage> = if in_morph {
        let t = ctx.state.morph_slide_t.clamp(0.0, 1.0);
        let out_kind = ctx.state.outgoing.unwrap();
        let in_op = fade_p * (0.35 + 0.65 * t);
        let out_op = fade_p * (1.0 - 0.75 * t);
        let incoming = build_shade_body(kind, ctx, in_op);
        let outgoing = build_shade_body(out_kind, ctx, out_op);
        Element::new(ShadeSlideStack {
            outgoing,
            incoming,
            slide_t: t,
            slide_dir: ctx.state.slide_dir,
        })
    } else {
        build_shade_body(kind, ctx, fade_p)
    };

    let pad = if is_media {
        Padding::from(1.0)
    } else if kind == ShadeKind::MediaVolume {
        Padding::from(12.0)
    } else if kind == ShadeKind::Notifications {
        Padding::from(14.0)
    } else {
        Padding::from(16.0)
    };

    let base_bg = if is_media {
        Color::TRANSPARENT
    } else {
        ctx.theme.colors.glass_surface()
    };
    let bg = with_alpha(base_bg, base_bg.a * fade_p);
    let base_border = if is_media {
        Color::TRANSPARENT
    } else {
        ctx.theme.colors.glass_border()
    };
    let border_col = with_alpha(base_border, base_border.a * fade_p);

    let card = MorphBox::new(inner, kind.preferred_width())
        .min_height(76.0)
        .max_height(820.0)
        .padding(pad)
        .background(bg)
        .border(Border {
            color: border_col,
            width: if is_media { 0.0 } else { 1.0 },
            radius: 28.0.into(),
        })
        .shadow(Shadow {
            color: with_alpha(Color::BLACK, 0.28 * fade_p),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        })
        .preset(SPATIAL_DEFAULT)
        .motion_scale(ctx.motion_scale);

    let (scale, dy) = if ctx.state.phase == ShadeAnimPhase::Closing {
        let t = ctx.state.close_t;
        (
            1.0 - 0.14 * t,
            12.0 * t * if ctx.from_bottom { 1.0 } else { -1.0 },
        )
    } else {
        let p = ctx.state.open_spring.value().clamp(0.0, 1.18);
        (
            0.86 + 0.14 * p,
            12.0 * (1.0 - p) * if ctx.from_bottom { 1.0 } else { -1.0 },
        )
    };

    Element::new(ShadeHost {
        card: card.into(),
        kind,
        media_volume_anchor_x: ctx.state.media_volume_anchor_x,
        from_bottom: ctx.from_bottom,
        awaiting_surface_map: ctx.state.awaiting_surface_map,
        scale,
        dy,
        fade_p,
        motion_scale: ctx.motion_scale,
    })
}

// ───────────────────── Cross-Shade Dual Horizontal Slide Stack ─────────────────────

struct ShadeSlideStack<'a> {
    outgoing: Element<'a, ShadeMessage>,
    incoming: Element<'a, ShadeMessage>,
    slide_t: f32,
    slide_dir: f32,
}

impl<'a> Widget<ShadeMessage, iced::Theme, iced::Renderer> for ShadeSlideStack<'a> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.outgoing), Tree::new(&self.incoming)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.outgoing, &mut self.incoming]);
    }

    fn size(&self) -> Size<Length> {
        self.incoming.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let out_n = self
            .outgoing
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let in_n = self
            .incoming
            .as_widget_mut()
            .layout(&mut tree.children[1], renderer, limits);
        // Size strictly to incoming so MorphBox springs smoothly to the target shade's height!
        Node::with_children(in_n.size(), vec![out_n, in_n])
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
        if let Some(in_l) = layout.children().nth(1) {
            self.incoming.as_widget_mut().update(
                &mut tree.children[1],
                event,
                in_l,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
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
        if let Some(in_l) = layout.children().nth(1) {
            self.incoming.as_widget().mouse_interaction(
                &tree.children[1],
                in_l,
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
        if let Some(in_l) = layout.children().nth(1) {
            self.incoming
                .as_widget_mut()
                .operate(&mut tree.children[1], in_l, renderer, operation);
        }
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

        let mut ch = layout.children();
        let out_l = ch.next().unwrap();
        let in_l = ch.next().unwrap();
        let w = layout.bounds().width.max(1.0);
        let out_dx = -self.slide_dir * self.slide_t * w;
        let in_dx = self.slide_dir * (1.0 - self.slide_t) * w;

        // MorphBox already clips strictly to the animated card bounds, so both outgoing
        // and incoming shades can use the full animated height without premature clipping.
        renderer.with_transformation(Transformation::translate(out_dx, 0.0), |renderer| {
            self.outgoing.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                out_l,
                cursor,
                viewport,
            );
        });
        renderer.with_transformation(Transformation::translate(in_dx, 0.0), |renderer| {
            self.incoming.as_widget().draw(
                &tree.children[1],
                renderer,
                theme,
                style,
                in_l,
                cursor,
                viewport,
            );
        });
    }
}

// ───────────────────── Custom ShadeHost Positioning & Glide Widget ─────────────────────

struct ShadeHostState {
    card_x: Spring,
    initialized: bool,
    last_vp_width: f32,
    notified_configured: bool,
    last_frame: Option<Instant>,
}

impl Default for ShadeHostState {
    fn default() -> Self {
        Self {
            card_x: Spring::new(0.0, SPATIAL_DEFAULT),
            initialized: false,
            last_vp_width: 0.0,
            notified_configured: false,
            last_frame: None,
        }
    }
}

struct ShadeHost<'a> {
    card: Element<'a, ShadeMessage>,
    kind: ShadeKind,
    media_volume_anchor_x: Option<f32>,
    from_bottom: bool,
    awaiting_surface_map: bool,
    scale: f32,
    dy: f32,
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
        let vp_changed = (vp.width - state.last_vp_width).abs() > 1.0;
        state.last_vp_width = vp.width;

        // Snap on initial layout, before Wayland configure/map finishes, whenever the viewport
        // width changes (initial 0/tiny configure -> real monitor width), or while invisible.
        // Only spring horizontally when switching shades on an already-visible, configured surface!
        if !state.initialized || self.awaiting_surface_map || vp_changed || self.fade_p <= 0.02 {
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
        if self.awaiting_surface_map
            && !state.notified_configured
            && layout.bounds().width > 100.0
            && matches!(
                event,
                Event::Window(
                    iced::window::Event::Opened { .. }
                        | iced::window::Event::Resized(_)
                        | iced::window::Event::RedrawRequested(_)
                )
            )
        {
            state.notified_configured = true;
            shell.publish(ShadeMessage::SurfaceConfigured);
            shell.request_redraw();
        }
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

        let scale = self.scale.clamp(0.80, 1.08);
        let dy = self.dy;

        let needs_tx = (scale - 1.0).abs() > 0.002 || dy.abs() > 0.15;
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
