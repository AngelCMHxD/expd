//! Shared floating `ShellToolTip` overlay (`Layer::Overlay`, `keyboard = None`, empty `input_zone`).
//! Exact port of `v2.1.0` `ShellToolTip.qml`:
//! - Anchored as a full-width click-through strip strictly outside the TopBar (below a top bar or
//!   above a bottom bar) so it never steals pointer focus from hovered pills
//! - 320ms hover delay before appearing; 90ms hide grace so gliding between adjacent icons keeps
//!   the bubble open and smoothly springs its horizontal `anchor_x` position
//! - Pop spring (`0.88 <-> 1.0`) anchored to top-center (top bar) or bottom-center (bottom bar)
//!   with smooth opacity fade and automatic lazy Wayland surface creation/destruction

use expd_ui::motion::{
    EFFECTS_FAST, MorphSpring, MotionScale, SPATIAL_DEFAULT, SPATIAL_FAST, Spring,
};
use expd_ui::theme::{ExpdTheme, with_alpha};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{container, text};
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size,
    Transformation, Vector, mouse, window,
};
use std::time::{Duration, Instant};

const SHOW_DELAY: Duration = Duration::from_millis(320);
const HIDE_GRACE: Duration = Duration::from_millis(90);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TooltipSurfaceAction {
    None,
    Open {
        output_key: Option<u32>,
        from_bottom: bool,
    },
    Close(iced::window::Id),
}

pub struct TooltipState {
    pub surface_id: Option<iced::window::Id>,
    pub output_key: Option<u32>,
    pub from_bottom: bool,
    pending_text: String,
    displayed_text: String,
    active: bool,
    /// When opening a fresh Wayland surface, hold opacity/scale at the start values until the
    /// surface is actually mapped (or a short timeout elapses) so surface creation latency never
    /// eats the entrance pop animation.
    awaiting_surface_map: Option<Instant>,
    anchor_x: Spring,
    opacity: Spring,
    scale: Spring,
    delay_until: Option<Instant>,
    hide_until: Option<Instant>,
}

impl Default for TooltipState {
    fn default() -> Self {
        Self {
            surface_id: None,
            output_key: None,
            from_bottom: false,
            pending_text: String::new(),
            displayed_text: String::new(),
            active: false,
            awaiting_surface_map: None,
            anchor_x: Spring::new(0.0, SPATIAL_DEFAULT),
            opacity: Spring::new_normalized(0.0, EFFECTS_FAST),
            scale: Spring::new_normalized(0.88, SPATIAL_FAST),
            delay_until: None,
            hide_until: None,
        }
    }
}

impl TooltipState {
    /// Request showing a tooltip anchored horizontally at `anchor_x` (logical px on the bar).
    pub fn show(
        &mut self,
        label: String,
        anchor_x: f32,
        from_bottom: bool,
        output_key: Option<u32>,
    ) {
        self.show_at(label, anchor_x, from_bottom, output_key, Instant::now());
    }

    pub fn show_at(
        &mut self,
        label: String,
        anchor_x: f32,
        from_bottom: bool,
        output_key: Option<u32>,
        now: Instant,
    ) {
        let clean = label.trim().to_string();
        if clean.is_empty() {
            self.hide_at(true, now);
            return;
        }
        self.hide_until = None;
        let same_output = self.output_key == output_key;
        self.output_key = output_key;
        self.from_bottom = from_bottom;

        // Glide smoothly along X only if the bubble is already visible on the same monitor.
        let already_visible = self.opacity.value() > 0.15 && same_output && self.surface_id.is_some();
        if already_visible {
            self.anchor_x.set_target(anchor_x);
        } else {
            self.anchor_x.snap(anchor_x);
        }

        self.pending_text = clean.clone();
        self.displayed_text = clean;

        if self.active || already_visible {
            // Re-engage immediately if already active or still visibly fading out on the same output.
            self.delay_until = None;
            self.active = true;
            self.opacity.set_target(1.0);
            self.scale.set_target(1.0);
        } else {
            self.delay_until = Some(now + SHOW_DELAY);
        }
    }

    /// Request dismissing the tooltip (`immediate = true` skips the 90ms grace period).
    pub fn hide(&mut self, immediate: bool) {
        self.hide_at(immediate, Instant::now());
    }

    pub fn hide_at(&mut self, immediate: bool, now: Instant) {
        self.delay_until = None;
        if immediate {
            self.hide_until = None;
            self.active = false;
            self.pending_text.clear();
            if self.surface_id.is_some() {
                self.opacity.set_target(0.0);
                self.scale.set_target(0.88);
            } else {
                self.opacity.snap(0.0);
                self.scale.snap(0.88);
                self.displayed_text.clear();
            }
        } else if self.active || self.opacity.value() > 0.01 {
            self.hide_until = Some(now + HIDE_GRACE);
        } else {
            self.pending_text.clear();
        }
    }

    /// Called when the Wayland compositor has mapped `self.surface_id` so the entrance pop spring
    /// starts right on the first visible frame.
    pub fn on_surface_opened(&mut self) {
        if self.awaiting_surface_map.take().is_some() && self.active {
            self.opacity.snap(0.0);
            self.scale.snap(0.88);
            self.opacity.set_target(1.0);
            self.scale.set_target(1.0);
        }
    }

    pub fn has_pending_timer(&self) -> bool {
        self.delay_until.is_some()
            || self.hide_until.is_some()
            || self.awaiting_surface_map.is_some()
    }

    pub fn is_animating(&self) -> bool {
        self.awaiting_surface_map.is_some()
            || !self.opacity.is_settled()
            || !self.scale.is_settled()
            || !self.anchor_x.is_settled()
    }

    /// Advance show/hide timers and springs. Returns a surface lifecycle action when the overlay
    /// should be lazily created or destroyed.
    pub fn tick(&mut self, now: Instant, dt: f32, motion: MotionScale) -> TooltipSurfaceAction {
        let mut action = TooltipSurfaceAction::None;

        if let Some(t) = self.delay_until
            && now >= t
        {
            self.delay_until = None;
            if !self.pending_text.is_empty() {
                self.active = true;
                self.displayed_text = self.pending_text.clone();
                if self.surface_id.is_none() {
                    self.opacity.snap(0.0);
                    self.scale.snap(0.88);
                    self.awaiting_surface_map = Some(now + Duration::from_millis(60));
                    action = TooltipSurfaceAction::Open {
                        output_key: self.output_key,
                        from_bottom: self.from_bottom,
                    };
                } else {
                    self.awaiting_surface_map = None;
                    self.opacity.set_target(1.0);
                    self.scale.set_target(1.0);
                }
            }
        }

        if let Some(deadline) = self.awaiting_surface_map
            && now >= deadline
        {
            self.awaiting_surface_map = None;
            if self.active {
                self.opacity.set_target(1.0);
                self.scale.set_target(1.0);
            }
        }

        if let Some(t) = self.hide_until
            && now >= t
        {
            self.hide_until = None;
            self.awaiting_surface_map = None;
            self.active = false;
            self.pending_text.clear();
            self.opacity.set_target(0.0);
            self.scale.set_target(0.88);
        }

        if dt > 0.0 && self.awaiting_surface_map.is_none() {
            self.anchor_x.step(dt, motion);
            self.opacity.step(dt, motion);
            self.scale.step(dt, motion);
        }

        if !self.active && self.opacity.value() <= 0.01 && self.opacity.is_settled() {
            if self.pending_text.is_empty() {
                self.displayed_text.clear();
            }
            self.awaiting_surface_map = None;
            self.scale.snap(0.88);
            if let Some(id) = self.surface_id.take() {
                return TooltipSurfaceAction::Close(id);
            }
        }

        action
    }

    pub fn view<'a, Message: 'a>(
        &self,
        theme: &ExpdTheme,
        motion: MotionScale,
    ) -> Element<'a, Message> {
        let op = self.opacity.value().clamp(0.0, 1.0);
        let c = theme.colors;
        let bg = with_alpha(c.surface_container_highest, op);
        let border_col = with_alpha(c.glass_border(), c.glass_border().a * op);
        let fg = with_alpha(c.on_surface, op);

        let content = container(
            text(self.displayed_text.clone())
                .size(11.0)
                .font(theme.font_sans_medium)
                .align_x(iced::alignment::Horizontal::Center)
                .color(fg),
        )
        .max_width(320.0)
        .padding([5.0, 9.0]);

        PositionedTooltipBubble {
            content: content.into(),
            anchor_x: self.anchor_x.value(),
            scale: self.scale.value().clamp(0.75, 1.15),
            opacity: op,
            visible: !self.displayed_text.is_empty() && op > 0.01,
            from_bottom: self.from_bottom,
            bg,
            border_col,
            motion,
        }
        .into()
    }
}

struct BubbleMorphState {
    width: MorphSpring,
    height: MorphSpring,
    initialized: bool,
    last_tick: Option<Instant>,
    pill_bounds: Rectangle,
}

impl Default for BubbleMorphState {
    fn default() -> Self {
        Self {
            width: MorphSpring::new(0.0, SPATIAL_DEFAULT),
            height: MorphSpring::new(0.0, SPATIAL_DEFAULT),
            initialized: false,
            last_tick: None,
            pill_bounds: Rectangle::default(),
        }
    }
}

/// Full-strip container that places a self-measuring dual-spring (`MorphSpring`) tooltip bubble
/// centered at `anchor_x` (clamped 8px from screen edges) and applies the v2.1.0
/// `transformOrigin: Top/Bottom` pop scale animation.
struct PositionedTooltipBubble<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    anchor_x: f32,
    scale: f32,
    opacity: f32,
    visible: bool,
    from_bottom: bool,
    bg: Color,
    border_col: Color,
    motion: MotionScale,
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for PositionedTooltipBubble<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<BubbleMorphState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(BubbleMorphState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) -> Node {
        let raw_max = limits.max();
        let strip_w = if raw_max.width.is_finite() {
            raw_max.width.max(1.0)
        } else {
            1920.0
        };
        let strip_h = if raw_max.height.is_finite() {
            raw_max.height.max(1.0)
        } else {
            52.0
        };
        let strip = Size::new(strip_w, strip_h);
        let child_limits = Limits::new(
            Size::ZERO,
            Size::new((strip_w - 16.0).max(40.0), (strip_h - 8.0).max(20.0)),
        );
        let mut child =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        let target = child.size();

        let st = tree.state.downcast_mut::<BubbleMorphState>();
        if !st.initialized || self.opacity <= 0.12 {
            st.width.snap(target.width);
            st.height.snap(target.height);
            st.initialized = target.width > 0.0 && target.height > 0.0;
        } else {
            st.width.set_target(target.width);
            st.height.set_target(target.height);
        }

        let cur_w = st.width.outer_value().max(18.0);
        let cur_h = st.height.outer_value().max(18.0);

        let x = (self.anchor_x - cur_w * 0.5)
            .clamp(8.0, (strip_w - cur_w - 8.0).max(8.0))
            .round();
        let y = if self.from_bottom {
            (strip_h - cur_h - 4.0).max(0.0).round()
        } else {
            4.0
        };
        st.pill_bounds = Rectangle {
            x,
            y,
            width: cur_w,
            height: cur_h,
        };

        // Keep text centered at its natural size inside the morphing pill so shrink-undershoot
        // never triggers text wrap flicker.
        let cx = (x + (cur_w - target.width) * 0.5).round();
        let cy = (y + (cur_h - target.height) * 0.5).round();
        child.move_to_mut(Point::new(cx, cy));
        Node::with_children(strip, vec![child])
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        if !self.visible {
            return;
        }
        let st = tree.state.downcast_ref::<BubbleMorphState>();
        let b = st.pill_bounds;
        if b.width < 1.0 || b.height < 1.0 {
            return;
        }
        let child_layout = layout.children().next().unwrap();
        let origin_x = b.center_x();
        let origin_y = if self.from_bottom {
            b.y + b.height
        } else {
            b.y
        };
        let draw_pill = |r: &mut Renderer| {
            r.fill_quad(
                Quad {
                    bounds: b,
                    border: Border {
                        color: self.border_col,
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(self.bg),
            );
            r.with_layer(b, |clipped| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    clipped,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    &b,
                );
            });
        };

        let s = self.scale;
        if (s - 1.0).abs() > 0.001 {
            let xform = Transformation::translate(origin_x, origin_y)
                * Transformation::scale(s)
                * Transformation::translate(-origin_x, -origin_y);
            renderer.with_transformation(xform, draw_pill);
        } else {
            draw_pill(renderer);
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let st = tree.state.downcast_mut::<BubbleMorphState>();
            let active = !st.width.is_settled() || !st.height.is_settled();
            if active {
                // Guard against same-frame layout invalidation loops in winit.
                let elapsed = st
                    .last_tick
                    .map(|prev| now.saturating_duration_since(prev))
                    .unwrap_or(Duration::from_millis(16));
                if elapsed >= Duration::from_millis(2) {
                    let dt = elapsed.as_secs_f32().min(0.05);
                    st.last_tick = Some(*now);
                    st.width.step(dt, self.motion);
                    st.height.step(dt, self.motion);
                    shell.invalidate_layout();
                }
                shell.request_redraw();
            } else {
                st.last_tick = None;
            }
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        mouse::Interaction::None
    }

    fn overlay<'b>(
        &'b mut self,
        _tree: &'b mut Tree,
        _layout: Layout<'b>,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        _translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        None
    }
}

impl<'a, Message: 'a, Theme: 'a, Renderer> From<PositionedTooltipBubble<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(w: PositionedTooltipBubble<'a, Message, Theme, Renderer>) -> Self {
        Self::new(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_opens_slides_closes_and_reopens_cleanly() {
        let mut tip = TooltipState::default();
        let t0 = Instant::now();

        // 1. First hover arms 320ms delay, does not open immediately
        tip.show_at("Discord".into(), 1200.0, false, Some(1), t0);
        assert_eq!(
            tip.tick(t0 + Duration::from_millis(100), 0.016, MotionScale::default()),
            TooltipSurfaceAction::None
        );

        // 2. After 320ms, opens surface and animates in
        assert_eq!(
            tip.tick(t0 + Duration::from_millis(330), 0.016, MotionScale::default()),
            TooltipSurfaceAction::Open {
                output_key: Some(1),
                from_bottom: false
            }
        );
        let id1 = iced::window::Id::unique();
        tip.surface_id = Some(id1);
        tip.on_surface_opened();
        for step in 1..=50 {
            tip.tick(
                t0 + Duration::from_millis(330 + step * 16),
                0.016,
                MotionScale::default(),
            );
        }
        assert!(tip.opacity.value() > 0.95);
        assert_eq!(tip.displayed_text, "Discord");

        // 3. Glide to adjacent icon within 90ms grace keeps surface open & slides X
        let t_move = t0 + Duration::from_millis(1200);
        tip.hide_at(false, t_move);
        tip.show_at(
            "Steam".into(),
            1240.0,
            false,
            Some(1),
            t_move + Duration::from_millis(20),
        );
        assert_eq!(tip.displayed_text, "Steam");
        assert!(tip.active);
        assert_eq!(tip.surface_id, Some(id1));

        // 4. Leave completely -> 90ms grace -> fade out -> Close(id1)
        let t_leave = t_move + Duration::from_millis(100);
        tip.hide_at(false, t_leave);
        let mut closed = None;
        for step in 0..120 {
            let act = tip.tick(
                t_leave + Duration::from_millis(step * 16),
                0.016,
                MotionScale::default(),
            );
            if let TooltipSurfaceAction::Close(id) = act {
                closed = Some(id);
                break;
            }
        }
        assert_eq!(closed, Some(id1));
        assert!(tip.surface_id.is_none());

        // 5. Re-hover a second time -> opens cleanly again with non-empty text!
        let t_re = t_leave + Duration::from_millis(2000);
        tip.show_at("OBS".into(), 1100.0, false, Some(1), t_re);
        assert_eq!(
            tip.tick(t_re + Duration::from_millis(340), 0.016, MotionScale::default()),
            TooltipSurfaceAction::Open {
                output_key: Some(1),
                from_bottom: false
            }
        );
        assert_eq!(tip.displayed_text, "OBS");
    }
}
