//! Self-measuring Dual-Spring `MorphBox` custom `iced::advanced::Widget`.
//!
//! Proven in Phase 0 on live Umbriel:
//! - Measures its child's natural height dynamically inside `layout()` (zero hardcoded heights,
//!   zero awkward bottom gaps!).
//! - Uses a dual `MorphSpring` per axis:
//!   - `outer` (`SPATIAL` underdamped) draws the bouncy card surface, border, and `with_layer` clip.
//!   - `inner` (`EFFECTS` critically damped, `damping = 2 * sqrt(k)`) lays out the child
//!     monotonically so shrink-undershoot never causes text-wrap flicker!
//! - Self-ticks on `Window::RedrawRequested(now)` (with a `2ms` guard preventing same-frame
//!   winit layout invalidation loops) and calls `shell.request_redraw()` ONLY while moving.
//! - Emits `on_target_size(Size)` only when target `(w, h)` changes so `expd-shell` updates
//!   Wayland `set_input_zone` once per transition instead of every 144Hz frame.

use crate::motion::{MorphSpring, MotionScale, SPATIAL_DEFAULT, SpringPreset};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::{
    Background, Border, Color, Element, Event, Length, Padding, Rectangle, Shadow, Size, Vector,
    mouse, window,
};
use std::time::{Duration, Instant};

struct MorphState {
    width: MorphSpring,
    height: MorphSpring,
    initialized: bool,
    last_frame: Option<Instant>,
    last_reported_target: Size,
    measured_target_h: f32,
}

impl MorphState {
    fn new(initial_w: f32, preset: SpringPreset) -> Self {
        Self {
            width: MorphSpring::new(initial_w, preset),
            height: MorphSpring::new(120.0, preset),
            initialized: false,
            last_frame: None,
            last_reported_target: Size::ZERO,
            measured_target_h: 120.0,
        }
    }

    fn is_moving(&self) -> bool {
        !self.width.is_settled() || !self.height.is_settled()
    }
}

pub struct MorphBox<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    target_width: f32,
    min_height: f32,
    max_height: f32,
    padding: Padding,
    background: Color,
    border: Border,
    shadow: Shadow,
    preset: SpringPreset,
    motion_scale: MotionScale,
    on_target_size: Option<Box<dyn Fn(Size) -> Message + 'a>>,
}

impl<'a, Message, Theme, Renderer> MorphBox<'a, Message, Theme, Renderer> {
    pub fn new(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        target_width: f32,
    ) -> Self {
        Self {
            content: content.into(),
            target_width: target_width.max(64.0),
            min_height: 48.0,
            max_height: 900.0,
            padding: Padding::from(14.0),
            background: Color::from_rgba(0.10, 0.13, 0.12, 0.88),
            border: Border {
                color: Color::from_rgba(0.30, 0.36, 0.34, 0.55),
                width: 1.0,
                radius: 22.0.into(),
            },
            shadow: Shadow::default(),
            preset: SPATIAL_DEFAULT,
            motion_scale: MotionScale::default(),
            on_target_size: None,
        }
    }

    pub fn min_height(mut self, h: f32) -> Self {
        self.min_height = h.max(16.0);
        self
    }

    pub fn max_height(mut self, h: f32) -> Self {
        self.max_height = h.max(self.min_height);
        self
    }

    pub fn padding(mut self, p: impl Into<Padding>) -> Self {
        self.padding = p.into();
        self
    }

    pub fn background(mut self, c: Color) -> Self {
        self.background = c;
        self
    }

    pub fn border(mut self, b: Border) -> Self {
        self.border = b;
        self
    }

    pub fn shadow(mut self, s: Shadow) -> Self {
        self.shadow = s;
        self
    }

    pub fn preset(mut self, preset: SpringPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn motion_scale(mut self, scale: MotionScale) -> Self {
        self.motion_scale = scale;
        self
    }

    pub fn on_target_size(mut self, f: impl Fn(Size) -> Message + 'a) -> Self {
        self.on_target_size = Some(Box::new(f));
        self
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for MorphBox<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<MorphState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(MorphState::new(self.target_width, self.preset))
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_mut::<MorphState>();
        let pad_x = self.padding.left + self.padding.right;
        let pad_y = self.padding.top + self.padding.bottom;

        if (state.width.target() - self.target_width).abs() > 0.5 {
            state.width.set_target(self.target_width);
        }

        // Lay out inner child with monotonic (zero-overshoot) inner width, unclamped by outer bounce!
        let inner_w = (state.width.inner_value() - pad_x).max(32.0);
        let child_limits = Limits::new(
            Size::new(inner_w, 0.0),
            Size::new(inner_w, (self.max_height - pad_y).max(32.0)),
        );
        let mut child_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        child_node.move_to_mut(iced::Point::new(self.padding.left, self.padding.top));

        let measured_h = (child_node.size().height + pad_y).clamp(self.min_height, self.max_height);
        state.measured_target_h = measured_h;

        if !state.initialized {
            state.width.snap(self.target_width);
            state.height.snap(measured_h);
            state.initialized = true;
        } else if (state.height.target() - measured_h).abs() > 0.5 {
            state.height.set_target(measured_h);
        }

        let outer_w = state.width.outer_value().max(64.0).min(limits.max().width);
        let outer_h = state
            .height
            .outer_value()
            .max(self.min_height)
            .min(limits.max().height);

        Node::with_children(Size::new(outer_w, outer_h), vec![child_node])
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

        let state = tree.state.downcast_mut::<MorphState>();

        // Emit on_target_size only when target dimensions meaningfully change (for Wayland input_zone).
        let target_size = Size::new(self.target_width, state.measured_target_h);
        if let Some(cb) = &self.on_target_size
            && ((target_size.width - state.last_reported_target.width).abs() > 0.5
                || (target_size.height - state.last_reported_target.height).abs() > 0.5)
        {
            state.last_reported_target = target_size;
            shell.publish(cb(target_size));
        }

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if state.is_moving() {
                // Guard against same-frame layout invalidation loops in winit (>= 2ms elapsed).
                let step_dt = match state.last_frame {
                    Some(prev) => {
                        let elapsed = now.saturating_duration_since(prev);
                        if elapsed < Duration::from_millis(2) {
                            shell.request_redraw();
                            return;
                        }
                        elapsed.as_secs_f32()
                    }
                    None => 1.0 / 60.0,
                };
                state.last_frame = Some(*now);
                let w_moving = state.width.step(step_dt, self.motion_scale);
                let h_moving = state.height.step(step_dt, self.motion_scale);
                shell.invalidate_layout();
                if w_moving || h_moving {
                    shell.request_redraw();
                } else {
                    state.last_frame = None;
                }
            } else {
                state.last_frame = None;
            }
        } else if state.is_moving() {
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.content.as_widget_mut().operate(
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
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();

        if self.background.a > 0.001
            || (self.border.width > 0.0 && self.border.color.a > 0.001)
            || self.shadow.color.a > 0.001
        {
            renderer.fill_quad(
                Quad {
                    bounds,
                    border: self.border,
                    shadow: self.shadow,
                    ..Quad::default()
                },
                Background::Color(self.background),
            );
        }

        let content_layout = layout.children().next().unwrap();
        let clip_rect = bounds.intersection(viewport).unwrap_or(bounds);
        renderer.with_layer(clip_rect, |renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                content_layout,
                cursor,
                &clip_rect,
            );
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a, Theme: 'a, Renderer> From<MorphBox<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(mb: MorphBox<'a, Message, Theme, Renderer>) -> Self {
        Self::new(mb)
    }
}
