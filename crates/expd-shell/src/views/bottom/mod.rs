//! Unified lazy `BottomMorphShade` Wayland overlay hosting `Launcher`, `WallpaperPicker`,
//! and `SessionOverlay` inside ONE GPU surface — exact match to `v2.1.0` `BottomMorphShade.qml`:
//! - Dual-spring `MorphBox` for smooth width + height morphing between overlays
//! - Dual horizontal cross-slide (`210ms OutCubic`, `in_op 0.35->1.0`, `out_op 1.0->0.25`)
//! - Bottom-anchored pop-in (`scale 0.86->1.0`, `dy 18->0`, `fade 45ms`) and close (`130ms InCubic`)
//! - Backdrop click-to-dismiss + `260ms` DPMS close failsafe

pub mod launcher;
pub mod session;
pub mod wallpaper_picker;

use expd_core::config::ShellConfig;
use expd_core::desktop::AppCatalog;
use expd_core::wallpaper::WallpaperState;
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
use launcher::{LauncherMessage, LauncherState};
use session::SessionOverlayMessage;
use std::cell::RefCell;
use std::time::{Duration, Instant};
use wallpaper_picker::{WallpaperPickerMessage, WallpaperPickerState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomShadeKind {
    Launcher,
    Wallpapers,
    Session,
}

impl BottomShadeKind {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "launcher" | "apps" => Some(Self::Launcher),
            "wallpapers" | "wallpaper" => Some(Self::Wallpapers),
            "session" | "power" => Some(Self::Session),
            _ => None,
        }
    }

    pub fn order(self) -> i32 {
        match self {
            Self::Launcher => 0,
            Self::Wallpapers => 1,
            Self::Session => 2,
        }
    }

    pub fn preferred_size(self) -> (f32, f32) {
        match self {
            Self::Launcher => (680.0, 540.0),
            Self::Wallpapers => (720.0, 490.0),
            Self::Session => (468.0, 162.0),
        }
    }
}

#[derive(Debug, Clone)]
pub enum BottomShadeMessage {
    SurfaceConfigured,
    BackdropClicked,
    Launcher(LauncherMessage),
    Wallpapers(WallpaperPickerMessage),
    Session(SessionOverlayMessage),
}

#[derive(Debug, Clone)]
pub enum BottomShadeSurfaceAction {
    None,
    Open { output_key: Option<u32> },
    Close(window::Id),
}

const BOTTOM_POP: SpringPreset = SpringPreset {
    stiffness: 480.0,
    damping: 23.0,
};
const OPEN_FADE_MS: f32 = 45.0;
const CLOSE_FADE_MS: f32 = 120.0;
const CLOSE_MOTION_MS: f32 = 130.0;
const SLIDE_MS: f32 = 210.0;

#[inline]
fn ease_out_quad(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u
}

#[inline]
fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

#[inline]
fn ease_in_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

#[inline]
fn scaled_dur(ms: f32, scale: MotionScale) -> f32 {
    if scale.reduce_motion {
        1.0
    } else {
        (ms / scale.speed.clamp(0.25, 4.0)).max(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BottomAnimPhase {
    Hidden,
    AwaitingConfigure,
    Open,
    Closing,
}

pub struct BottomShadeState {
    pub surface_id: Option<window::Id>,
    pub active: Option<BottomShadeKind>,
    pub rendered: Option<BottomShadeKind>,
    pub outgoing: Option<BottomShadeKind>,
    pub output_key: Option<u32>,

    phase: BottomAnimPhase,
    pub awaiting_surface_map: bool,
    surface_opened_at: Option<Instant>,
    fade_in_at: Option<Instant>,
    close_started_at: Option<Instant>,
    pub open_spring: Spring,
    pub opacity: f32,
    pub close_t: f32,

    slide_started_at: Option<Instant>,
    pub slide_dir: f32,
    pub morph_slide_t: f32,

    pub launcher: LauncherState,
    pub wallpapers: WallpaperPickerState,
}

impl Default for BottomShadeState {
    fn default() -> Self {
        Self {
            surface_id: None,
            active: None,
            rendered: None,
            outgoing: None,
            output_key: None,
            phase: BottomAnimPhase::Hidden,
            awaiting_surface_map: false,
            surface_opened_at: None,
            fade_in_at: None,
            close_started_at: None,
            open_spring: Spring::new_normalized(0.0, BOTTOM_POP),
            opacity: 0.0,
            close_t: 0.0,
            slide_started_at: None,
            slide_dir: 1.0,
            morph_slide_t: 1.0,
            launcher: LauncherState::default(),
            wallpapers: WallpaperPickerState::default(),
        }
    }
}

impl BottomShadeState {
    pub fn is_open(&self) -> bool {
        self.active.is_some()
    }

    pub fn is_open_on(&self, output_key: Option<u32>) -> bool {
        self.active.is_some() && (self.output_key.is_none() || self.output_key == output_key)
    }

    pub fn toggle(
        &mut self,
        kind: BottomShadeKind,
        output_key: Option<u32>,
        apps: &AppCatalog,
        cfg: &ShellConfig,
    ) -> BottomShadeSurfaceAction {
        if self.active == Some(kind) {
            return self.close();
        }
        self.open(kind, output_key, apps, cfg)
    }

    pub fn open(
        &mut self,
        kind: BottomShadeKind,
        output_key: Option<u32>,
        apps: &AppCatalog,
        cfg: &ShellConfig,
    ) -> BottomShadeSurfaceAction {
        let now = Instant::now();
        let was_open = self.surface_id.is_some() && self.rendered.is_some();
        let prev = self.rendered;

        if kind == BottomShadeKind::Launcher && prev != Some(BottomShadeKind::Launcher) {
            self.launcher.on_open(apps, cfg);
        }

        self.active = Some(kind);
        self.close_started_at = None;
        self.close_t = 0.0;

        if was_open && prev != Some(kind) {
            let p = prev.unwrap();
            self.slide_dir = if kind.order() >= p.order() { 1.0 } else { -1.0 };
            self.outgoing = Some(p);
            self.rendered = Some(kind);
            self.slide_started_at = Some(now);
            self.morph_slide_t = 0.0;
            self.phase = BottomAnimPhase::Open;
            self.opacity = 1.0;
            self.open_spring.set_target(1.0);
            emit_ui_interaction(UiInteractionEvent::PanelOpen);
            return BottomShadeSurfaceAction::None;
        }

        self.rendered = Some(kind);
        self.outgoing = None;
        self.slide_started_at = None;
        self.morph_slide_t = 1.0;

        if self.surface_id.is_some() {
            self.phase = BottomAnimPhase::Open;
            self.fade_in_at = Some(now);
            self.open_spring.set_target(1.0);
            emit_ui_interaction(UiInteractionEvent::PanelOpen);
            return BottomShadeSurfaceAction::None;
        }

        self.output_key = output_key;
        self.phase = BottomAnimPhase::AwaitingConfigure;
        self.awaiting_surface_map = true;
        self.surface_opened_at = Some(now);
        self.fade_in_at = None;
        self.opacity = 0.0;
        self.open_spring.snap(0.0);
        emit_ui_interaction(UiInteractionEvent::PanelOpen);
        BottomShadeSurfaceAction::Open { output_key }
    }

    pub fn on_surface_configured(&mut self) {
        if self.awaiting_surface_map {
            self.awaiting_surface_map = false;
            self.surface_opened_at = None;
            if self.active.is_some() {
                self.phase = BottomAnimPhase::Open;
                self.fade_in_at = Some(Instant::now());
                self.open_spring.snap(0.0);
                self.open_spring.set_target(1.0);
            }
        }
    }

    pub fn close(&mut self) -> BottomShadeSurfaceAction {
        if self.active.is_none() && self.surface_id.is_none() {
            return BottomShadeSurfaceAction::None;
        }
        self.active = None;
        self.outgoing = None;
        self.slide_started_at = None;
        self.morph_slide_t = 1.0;
        emit_ui_interaction(UiInteractionEvent::PanelClose);

        if self.surface_id.is_some() {
            if self.phase == BottomAnimPhase::AwaitingConfigure {
                return self.finish_close();
            }
            self.phase = BottomAnimPhase::Closing;
            self.close_started_at = Some(Instant::now());
            self.close_t = 0.0;
            return BottomShadeSurfaceAction::None;
        }
        self.finish_close()
    }

    fn finish_close(&mut self) -> BottomShadeSurfaceAction {
        self.phase = BottomAnimPhase::Hidden;
        self.rendered = None;
        self.outgoing = None;
        self.awaiting_surface_map = false;
        self.surface_opened_at = None;
        self.fade_in_at = None;
        self.close_started_at = None;
        self.slide_started_at = None;
        self.opacity = 0.0;
        self.close_t = 0.0;
        self.open_spring.snap(0.0);
        self.wallpapers.on_close();
        if let Some(id) = self.surface_id.take() {
            BottomShadeSurfaceAction::Close(id)
        } else {
            BottomShadeSurfaceAction::None
        }
    }

    pub fn is_animating(&self) -> bool {
        self.awaiting_surface_map
            || self.phase == BottomAnimPhase::Closing
            || self.fade_in_at.is_some()
            || self.slide_started_at.is_some()
            || !self.open_spring.is_settled()
            || (self.rendered == Some(BottomShadeKind::Launcher) && self.launcher.is_animating())
    }

    pub fn tick(
        &mut self,
        now: Instant,
        dt: f32,
        scale: MotionScale,
    ) -> BottomShadeSurfaceAction {
        // Failsafe if configure callback never fires
        if self.awaiting_surface_map
            && let Some(t0) = self.surface_opened_at
            && now.saturating_duration_since(t0) >= Duration::from_millis(90)
        {
            self.on_surface_configured();
        }

        if let Some(start) = self.slide_started_at {
            let dur = scaled_dur(SLIDE_MS, scale);
            let raw = (now.saturating_duration_since(start).as_secs_f32() * 1000.0 / dur)
                .clamp(0.0, 1.0);
            self.morph_slide_t = ease_out_cubic(raw);
            if raw >= 1.0 {
                self.slide_started_at = None;
                self.outgoing = None;
                self.morph_slide_t = 1.0;
            }
        }

        match self.phase {
            BottomAnimPhase::Hidden | BottomAnimPhase::AwaitingConfigure => {}
            BottomAnimPhase::Open => {
                if let Some(t0) = self.fade_in_at {
                    let dur = scaled_dur(OPEN_FADE_MS, scale);
                    let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / dur)
                        .clamp(0.0, 1.0);
                    self.opacity = ease_out_quad(raw);
                    if raw >= 1.0 {
                        self.fade_in_at = None;
                        self.opacity = 1.0;
                    }
                }
                if dt > 0.0 {
                    let _ = self.open_spring.step(dt, scale);
                    if self.rendered == Some(BottomShadeKind::Launcher) {
                        self.launcher.tick(now, dt, scale);
                    }
                }
            }
            BottomAnimPhase::Closing => {
                if let Some(t0) = self.close_started_at {
                    let el_ms = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                    let fade_dur = scaled_dur(CLOSE_FADE_MS, scale);
                    let mot_dur = scaled_dur(CLOSE_MOTION_MS, scale);
                    self.opacity = 1.0 - ease_out_quad((el_ms / fade_dur).clamp(0.0, 1.0));
                    self.close_t = ease_in_cubic((el_ms / mot_dur).clamp(0.0, 1.0));
                    if el_ms >= mot_dur.max(fade_dur) || el_ms >= 260.0 {
                        return self.finish_close();
                    }
                } else {
                    return self.finish_close();
                }
            }
        }
        BottomShadeSurfaceAction::None
    }
}

pub struct BottomShadeContext<'a> {
    pub state: &'a BottomShadeState,
    pub cfg: &'a ShellConfig,
    pub theme: &'a ExpdTheme,
    pub apps: &'a AppCatalog,
    pub wallpaper: &'a WallpaperState,
    pub icon_cache: &'a RefCell<AppIconCache>,
    pub motion_scale: MotionScale,
}

fn build_body<'a>(
    kind: BottomShadeKind,
    ctx: &BottomShadeContext<'a>,
    opacity: f32,
) -> Element<'a, BottomShadeMessage> {
    let faded = ctx.theme.with_opacity(opacity.clamp(0.0, 1.0));
    let theme_ref = &faded;
    let (_, target_h) = kind.preferred_size();
    let content: Element<'a, BottomShadeMessage> = match kind {
        BottomShadeKind::Launcher => {
            launcher::view(&ctx.state.launcher, ctx.apps, ctx.icon_cache, theme_ref)
                .map(BottomShadeMessage::Launcher)
        }
        BottomShadeKind::Wallpapers => {
            wallpaper_picker::view(&ctx.state.wallpapers, ctx.wallpaper, theme_ref)
                .map(BottomShadeMessage::Wallpapers)
        }
        BottomShadeKind::Session => {
            session::view(theme_ref, ctx.motion_scale).map(BottomShadeMessage::Session)
        }
    };
    iced::widget::container(content)
        .width(Length::Fill)
        .height(Length::Fixed(target_h))
        .into()
}

pub fn view<'a>(ctx: &BottomShadeContext<'a>) -> Element<'a, BottomShadeMessage> {
    let Some(kind) = ctx.state.rendered else {
        return iced::widget::Space::new()
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    };

    let fade_p = ctx.state.opacity.clamp(0.0, 1.0);
    let in_morph = ctx.state.slide_started_at.is_some()
        && ctx.state.outgoing.is_some_and(|o| o != kind)
        && ctx.state.morph_slide_t < 1.0;

    // Always keep `incoming` in slot 0 of `BottomSlideStack` so finishing a morph
    // never unmounts/rebuilds the active overlay's widget tree (preserving `text_input` focus).
    let inner: Element<'a, BottomShadeMessage> = if in_morph {
        let t = ctx.state.morph_slide_t.clamp(0.0, 1.0);
        let out_kind = ctx.state.outgoing.unwrap();
        let in_op = fade_p * (0.35 + 0.65 * t);
        let out_op = fade_p * (1.0 - 0.75 * t);
        let incoming = build_body(kind, ctx, in_op);
        let outgoing = build_body(out_kind, ctx, out_op);
        Element::new(BottomSlideStack {
            incoming,
            outgoing: Some(outgoing),
            incoming_w: kind.preferred_size().0,
            outgoing_w: out_kind.preferred_size().0,
            slide_t: t,
            slide_dir: ctx.state.slide_dir,
        })
    } else {
        let incoming = build_body(kind, ctx, fade_p);
        Element::new(BottomSlideStack {
            incoming,
            outgoing: None,
            incoming_w: kind.preferred_size().0,
            outgoing_w: 0.0,
            slide_t: 1.0,
            slide_dir: 0.0,
        })
    };

    let (target_w, _) = kind.preferred_size();
    let base_bg = ctx.theme.colors.glass_surface();
    let bg = with_alpha(base_bg, base_bg.a * fade_p);
    let base_border = ctx.theme.colors.glass_border();
    let border_col = with_alpha(base_border, base_border.a * fade_p);

    let card = MorphBox::new(inner, target_w)
        .min_height(140.0)
        .max_height(680.0)
        .padding(Padding::from(0.0))
        .background(bg)
        .border(Border {
            color: border_col,
            width: 1.0,
            radius: 28.0.into(),
        })
        .shadow(Shadow {
            color: with_alpha(Color::BLACK, 0.30 * fade_p),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        })
        .preset(SPATIAL_DEFAULT)
        .motion_scale(ctx.motion_scale);

    let (scale, dy) = if ctx.state.phase == BottomAnimPhase::Closing {
        let t = ctx.state.close_t;
        (1.0 - 0.14 * t, 18.0 * t)
    } else {
        let p = ctx.state.open_spring.value().clamp(0.0, 1.18);
        (0.86 + 0.14 * p, 18.0 * (1.0 - p))
    };

    let bottom_margin = if ctx.cfg.dock.mode == "off" { 18.0 } else { 12.0 };

    Element::new(BottomHost {
        card: card.into(),
        bottom_margin,
        awaiting_surface_map: ctx.state.awaiting_surface_map,
        scale,
        dy,
        fade_p,
    })
}

// ───────────────────── Cross-Overlay Horizontal Slide Stack ─────────────────────

struct BottomSlideStack<'a> {
    incoming: Element<'a, BottomShadeMessage>,
    outgoing: Option<Element<'a, BottomShadeMessage>>,
    incoming_w: f32,
    outgoing_w: f32,
    slide_t: f32,
    slide_dir: f32,
}

impl<'a> Widget<BottomShadeMessage, iced::Theme, iced::Renderer> for BottomSlideStack<'a> {
    fn children(&self) -> Vec<Tree> {
        match &self.outgoing {
            Some(out) => vec![Tree::new(&self.incoming), Tree::new(out)],
            None => vec![Tree::new(&self.incoming)],
        }
    }

    fn diff(&mut self, tree: &mut Tree) {
        match &mut self.outgoing {
            Some(out) => tree.diff_children(&mut [&mut self.incoming, out]),
            None => tree.diff_children(std::slice::from_mut(&mut self.incoming)),
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let max_h = limits.max().height;
        if let Some(out) = &mut self.outgoing {
            // Lay out each overlay at its fixed preferred width during a morph so neither
            // text nor wallpaper thumbnails reflow or re-rasterize as MorphBox springs.
            let in_w = self.incoming_w.max(64.0);
            let out_w = self.outgoing_w.max(64.0);
            let in_node = self.incoming.as_widget_mut().layout(
                &mut tree.children[0],
                renderer,
                &Limits::new(Size::new(in_w, 0.0), Size::new(in_w, max_h)),
            );
            let out_node = out.as_widget_mut().layout(
                &mut tree.children[1],
                renderer,
                &Limits::new(Size::new(out_w, 0.0), Size::new(out_w, max_h)),
            );
            let sz = Size::new(limits.max().width.min(in_w), in_node.size().height);
            Node::with_children(sz, vec![in_node, out_node])
        } else {
            let in_node = self.incoming.as_widget_mut().layout(
                &mut tree.children[0],
                renderer,
                limits,
            );
            let sz = in_node.size();
            Node::with_children(sz, vec![in_node])
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, BottomShadeMessage>,
        viewport: &Rectangle,
    ) {
        if let Some(in_layout) = layout.children().next() {
            self.incoming.as_widget_mut().update(
                &mut tree.children[0],
                event,
                in_layout,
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
        if let Some(in_layout) = layout.children().next() {
            self.incoming.as_widget().mouse_interaction(
                &tree.children[0],
                in_layout,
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
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            if let Some(in_layout) = layout.children().next() {
                self.incoming.as_widget_mut().operate(
                    &mut tree.children[0],
                    in_layout,
                    renderer,
                    operation,
                );
            }
        });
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

        let mut children = layout.children();
        let in_layout = children.next().unwrap();

        if let (Some(out), Some(out_layout)) = (&self.outgoing, children.next()) {
            let bounds = layout.bounds();
            let w = bounds.width;
            let out_dx = -self.slide_dir * self.slide_t * w;
            let in_dx = self.slide_dir * (1.0 - self.slide_t) * w;

            // MorphBox already clips strictly to the animating outer card bounds.
            renderer.with_transformation(Transformation::translate(out_dx, 0.0), |renderer| {
                out.as_widget().draw(
                    &tree.children[1],
                    renderer,
                    theme,
                    style,
                    out_layout,
                    mouse::Cursor::Unavailable,
                    viewport,
                );
            });
            renderer.with_transformation(Transformation::translate(in_dx, 0.0), |renderer| {
                self.incoming.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    in_layout,
                    cursor,
                    viewport,
                );
            });
        } else {
            self.incoming.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                in_layout,
                cursor,
                viewport,
            );
        }
    }
}

// ───────────────────── Bottom-Centered Backdrop & Pop Host ─────────────────────

#[derive(Default)]
struct BottomHostState {
    notified_configured: bool,
}

struct BottomHost<'a> {
    card: Element<'a, BottomShadeMessage>,
    bottom_margin: f32,
    awaiting_surface_map: bool,
    scale: f32,
    dy: f32,
    fade_p: f32,
}

impl<'a> Widget<BottomShadeMessage, iced::Theme, iced::Renderer> for BottomHost<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<BottomHostState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(BottomHostState::default())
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
        let vp = limits.max();
        let card_limits = Limits::new(
            Size::ZERO,
            Size::new((vp.width - 28.0).max(320.0), (vp.height - 24.0).max(160.0)),
        );
        let mut card_node =
            self.card
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &card_limits);
        let sz = card_node.size();
        let x = ((vp.width - sz.width) * 0.5).max(12.0);
        let y = (vp.height - sz.height - self.bottom_margin).max(12.0);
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
        shell: &mut Shell<'_, BottomShadeMessage>,
        viewport: &Rectangle,
    ) {
        let card_layout = layout.children().next().unwrap();
        let card_bounds = card_layout.bounds();

        if let Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left | mouse::Button::Right,
        )) = event
            && !cursor.is_over(card_bounds)
            && cursor.position().is_some()
        {
            shell.publish(BottomShadeMessage::BackdropClicked);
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

        let state = tree.state.downcast_mut::<BottomHostState>();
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
            shell.publish(BottomShadeMessage::SurfaceConfigured);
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
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.card.as_widget_mut().operate(
                &mut tree.children[0],
                layout.children().next().unwrap(),
                renderer,
                operation,
            );
        });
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

        if (scale - 1.0).abs() > 0.002 || dy.abs() > 0.15 {
            let pivot_x = b.center_x();
            let pivot_y = b.y + b.height;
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
