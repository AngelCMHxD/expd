//! Material 3 Expressive sliders (`A17Slider` for QuickSettings & `m3e_slider` for Settings).

use crate::icons::{IconName, vector_icon};
use crate::theme::ExpdTheme;
use crate::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::border::Radius;
use iced::widget::{Slider, slider};
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size, mouse, window,
};
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

/// Material 3 Expressive rounded-track slider (`m3e_slider`).
pub fn m3e_slider<'a, Message: Clone + 'a>(
    range: RangeInclusive<f32>,
    value: f32,
    theme: &ExpdTheme,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Slider<'a, f32, Message> {
    let c = theme.colors;
    slider(range, value, move |v| {
        emit_ui_interaction(UiInteractionEvent::Slider(v));
        on_change(v)
    })
    .height(22.0)
    .style(move |_iced_theme, status| {
        let hovered = matches!(status, slider::Status::Hovered | slider::Status::Dragged);
        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(c.primary),
                    Background::Color(c.surface_container_highest),
                ),
                width: 10.0,
                border: Border {
                    radius: 5.0.into(),
                    ..Default::default()
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Rectangle {
                    width: if hovered { 6 } else { 4 },
                    height: 18,
                    border_radius: 3.0.into(),
                },
                background: Background::Color(c.primary),
                border_width: 2.0,
                border_color: c.surface,
            },
            breakpoint: slider::Breakpoint {
                color: c.outline_variant,
            },
        }
    })
}

// ───────────────────── Android 17 / M3E Asymmetric A17Slider ─────────────────────

#[derive(Debug)]
struct A17SliderState {
    dragging: bool,
    drag_value: f32,
    hold_until: Option<Instant>,
    last_emit: Option<Instant>,
    pending_emit: Option<f32>,
}

impl Default for A17SliderState {
    fn default() -> Self {
        Self {
            dragging: false,
            drag_value: 0.0,
            hold_until: None,
            last_emit: None,
            pending_emit: None,
        }
    }
}

/// Exact `v2.1.0` Android 17 / M3E slider:
/// - `40px` tall, `34px` asymmetric active (`rL=12, rR=4`) & inactive (`rL=4, rR=12`) tracks
/// - Detached `4×38` vertical handle pill with `5px` gaps on each side
/// - Embedded `16px` icon at right end (`on_surface`) that flips cleanly to left of handle
///   (`on_primary`) when the right track narrows below `34px`
/// - `28ms` drag emit throttle + `220ms` release hold preventing PipeWire/Backlight snap-back
pub struct A17Slider<'a, Message> {
    value: f32,
    min: f32,
    max: f32,
    muted: bool,
    active_color: Color,
    track_color: Color,
    right_icon: Element<'a, Message>,
    left_icon: Element<'a, Message>,
    on_change: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<'a, Message: 'a> A17Slider<'a, Message> {
    pub fn new(
        icon: IconName,
        value: f32,
        range: RangeInclusive<f32>,
        theme: &ExpdTheme,
        muted: bool,
        on_change: impl Fn(f32) -> Message + 'a,
    ) -> Self {
        let c = theme.colors;
        let active_color = if muted { c.outline_variant } else { c.primary };
        let left_fg = if muted { c.on_surface } else { c.on_primary };
        Self {
            value,
            min: *range.start(),
            max: *range.end(),
            muted,
            active_color,
            track_color: c.surface_container_high,
            right_icon: vector_icon(icon, 16.0, c.on_surface).into(),
            left_icon: vector_icon(icon, 16.0, left_fg).into(),
            on_change: Box::new(on_change),
        }
    }

    fn normalized(&self, raw: f32) -> f32 {
        let span = (self.max - self.min).abs();
        if span < 1e-6 {
            0.0
        } else {
            ((raw - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        }
    }

    fn denormalized(&self, norm: f32) -> f32 {
        self.min + (self.max - self.min) * norm.clamp(0.0, 1.0)
    }

    fn display_norm(&self, state: &A17SliderState) -> f32 {
        if state.dragging || state.hold_until.is_some_and(|t| Instant::now() < t) {
            state.drag_value.clamp(0.0, 1.0)
        } else {
            self.normalized(self.value)
        }
    }

    fn norm_from_cursor(bounds: Rectangle, cursor_x: f32) -> f32 {
        let handle_w = 4.0_f32;
        let min_x = bounds.x + handle_w * 0.5;
        let max_x = (bounds.x + bounds.width - handle_w * 0.5).max(min_x + 1.0);
        ((cursor_x - min_x) / (max_x - min_x)).clamp(0.0, 1.0)
    }
}

impl<'a, Message: 'a> Widget<Message, iced::Theme, iced::Renderer> for A17Slider<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<A17SliderState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(A17SliderState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.right_icon), Tree::new(&self.left_icon)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.right_icon, &mut self.left_icon]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(40.0))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_ref::<A17SliderState>();
        let w = limits.resolve(Length::Fill, Length::Fixed(40.0), Size::new(200.0, 40.0)).width;
        let h = 40.0_f32;

        let handle_w = 4.0_f32;
        let gap = 5.0_f32;
        let min_x = handle_w * 0.5;
        let max_x = (w - handle_w * 0.5).max(min_x + 1.0);
        let val = self.display_norm(state);
        let handle_x = min_x + (max_x - min_x) * val;

        let icon_limits = Limits::new(Size::ZERO, Size::new(16.0, 16.0));
        let mut right_node = self
            .right_icon
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &icon_limits);
        right_node.move_to_mut(Point::new((w - 28.0).max(0.0), (h - 16.0) * 0.5));

        let mut left_node = self
            .left_icon
            .as_widget_mut()
            .layout(&mut tree.children[1], renderer, &icon_limits);
        let left_x = (handle_x - handle_w * 0.5 - gap - 28.0).max(10.0);
        left_node.move_to_mut(Point::new(left_x, (h - 16.0) * 0.5));

        Node::with_children(Size::new(w, h), vec![right_node, left_node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<A17SliderState>();
        let bounds = layout.bounds();
        let now = Instant::now();

        if let Some(until) = state.hold_until
            && now >= until
        {
            state.hold_until = None;
            shell.invalidate_layout();
            shell.request_redraw();
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let norm = Self::norm_from_cursor(bounds, bounds.x + pos.x);
                    state.dragging = true;
                    state.drag_value = norm;
                    state.hold_until = None;
                    state.last_emit = Some(now);
                    state.pending_emit = None;
                    let v = self.denormalized(norm);
                    emit_ui_interaction(UiInteractionEvent::Slider(norm));
                    shell.publish((self.on_change)(v));
                    shell.capture_event();
                    shell.invalidate_layout();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let norm = Self::norm_from_cursor(bounds, position.x);
                state.drag_value = norm;
                let due = state
                    .last_emit
                    .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_millis(28));
                if due {
                    state.last_emit = Some(now);
                    state.pending_emit = None;
                    let v = self.denormalized(norm);
                    emit_ui_interaction(UiInteractionEvent::Slider(norm));
                    shell.publish((self.on_change)(v));
                } else {
                    state.pending_emit = Some(norm);
                }
                shell.capture_event();
                shell.invalidate_layout();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                state.hold_until = Some(now + Duration::from_millis(220));
                if let Some(norm) = state.pending_emit.take() {
                    let v = self.denormalized(norm);
                    shell.publish((self.on_change)(v));
                }
                shell.capture_event();
                shell.invalidate_layout();
                shell.request_redraw();
            }
            Event::Window(window::Event::RedrawRequested(_)) => {
                if state.dragging
                    && let Some(norm) = state.pending_emit
                    && state.last_emit.is_none_or(|t| {
                        now.saturating_duration_since(t) >= Duration::from_millis(28)
                    })
                {
                    state.last_emit = Some(now);
                    state.pending_emit = None;
                    shell.publish((self.on_change)(self.denormalized(norm)));
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<A17SliderState>();
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        _layout: Layout<'_>,
        _renderer: &iced::Renderer,
        _operation: &mut dyn Operation,
    ) {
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

        let state = tree.state.downcast_ref::<A17SliderState>();
        let bounds = layout.bounds();
        let val = self.display_norm(state);
        let _ = self.muted;

        let handle_w = 4.0_f32;
        let gap = 5.0_f32;
        let bar_h = 34.0_f32;
        let bar_y = bounds.y + (bounds.height - bar_h) * 0.5;
        let min_x = bounds.x + handle_w * 0.5;
        let max_x = (bounds.x + bounds.width - handle_w * 0.5).max(min_x + 1.0);
        let handle_x = min_x + (max_x - min_x) * val;

        // Left active track (asymmetric: 12px outer, 4px inner)
        let left_w = (handle_x - handle_w * 0.5 - gap - bounds.x).max(0.0);
        if left_w > 1.5 {
            let rl = 12.0_f32.min(left_w * 0.5).min(bar_h * 0.5);
            let rr = 4.0_f32.min(left_w * 0.5).min(bar_h * 0.5);
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle::new(Point::new(bounds.x, bar_y), Size::new(left_w, bar_h)),
                    border: Border {
                        radius: Radius {
                            top_left: rl,
                            bottom_left: rl,
                            top_right: rr,
                            bottom_right: rr,
                        },
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(self.active_color),
            );
        }

        // Detached 4×38 vertical pill handle
        renderer.fill_quad(
            Quad {
                bounds: Rectangle::new(
                    Point::new(handle_x - handle_w * 0.5, bounds.y + 1.0),
                    Size::new(handle_w, bounds.height - 2.0),
                ),
                border: Border {
                    radius: 2.0.into(),
                    ..Default::default()
                },
                shadow: Shadow::default(),
                snap: true,
            },
            Background::Color(self.active_color),
        );

        // Right inactive track (asymmetric: 4px inner, 12px outer)
        let right_x = handle_x + handle_w * 0.5 + gap;
        let right_w = (bounds.x + bounds.width - right_x).max(0.0);
        if right_w > 1.5 {
            let rl = 4.0_f32.min(right_w * 0.5).min(bar_h * 0.5);
            let rr = 12.0_f32.min(right_w * 0.5).min(bar_h * 0.5);
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle::new(Point::new(right_x, bar_y), Size::new(right_w, bar_h)),
                    border: Border {
                        radius: Radius {
                            top_left: rl,
                            bottom_left: rl,
                            top_right: rr,
                            bottom_right: rr,
                        },
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(self.track_color),
            );
        }

        // Flip icon to left of handle when right track narrows below 34px
        let icon_on_left = right_w < 34.0;
        let mut children = layout.children();
        let right_layout = children.next().unwrap();
        let left_layout = children.next().unwrap();
        if icon_on_left {
            self.left_icon.as_widget().draw(
                &tree.children[1],
                renderer,
                theme,
                style,
                left_layout,
                cursor,
                viewport,
            );
        } else {
            self.right_icon.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                right_layout,
                cursor,
                viewport,
            );
        }
    }
}

impl<'a, Message: 'a> From<A17Slider<'a, Message>> for Element<'a, Message> {
    fn from(s: A17Slider<'a, Message>) -> Self {
        Element::new(s)
    }
}

/// Convenience constructor for the exact `v2.1.0` Android 17 / M3E asymmetric slider.
pub fn a17_slider<'a, Message: 'a>(
    icon: IconName,
    value: f32,
    range: RangeInclusive<f32>,
    muted: bool,
    theme: &ExpdTheme,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    A17Slider::new(icon, value, range, theme, muted, on_change).into()
}
