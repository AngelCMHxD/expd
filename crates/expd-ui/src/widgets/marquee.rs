//! Overflow-detecting ping-pong horizontal scrolling text widget (`MarqueeText`) matching
//! `v2.1.0` `TopBarMediaPill.qml`:
//! - Smooth `320ms OutCubic` return to `0` on unhover (no abrupt snap-back)
//! - Optional soft horizontal gradient edge fades (`16px` left, `22px` right)
//! - Consumes `0%` CPU when text fits or when settled at rest

use crate::theme::with_alpha;
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::gradient::Linear;
use iced::{
    Background, Border, Color, Element, Event, Gradient, Length, Point, Radians, Rectangle, Shadow,
    Size, Vector, mouse, window,
};
use std::time::{Duration, Instant};

const SCROLL_SPEED_PX_PER_SEC: f32 = 34.0;
const EDGE_PAUSE_SEC: f32 = 0.65;
const RESET_DURATION_SEC: f32 = 0.32;

struct MarqueeState {
    offset: f32,
    overflow: f32,
    dir: f32, // +1.0 scrolling left (increasing offset), -1.0 returning
    pause_remaining: f32,
    reset_start_offset: f32,
    reset_elapsed: f32,
    resetting: bool,
    was_active: bool,
    last_frame: Option<Instant>,
}

impl Default for MarqueeState {
    fn default() -> Self {
        Self {
            offset: 0.0,
            overflow: 0.0,
            dir: 1.0,
            pause_remaining: 0.40,
            reset_start_offset: 0.0,
            reset_elapsed: 0.0,
            resetting: false,
            was_active: false,
            last_frame: None,
        }
    }
}

pub struct MarqueeText<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    max_width: f32,
    active: bool,
    fade_color: Option<Color>,
}

impl<'a, Message, Theme, Renderer> MarqueeText<'a, Message, Theme, Renderer> {
    pub fn new(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        max_width: f32,
        active: bool,
    ) -> Self {
        Self {
            content: content.into(),
            max_width: max_width.max(24.0),
            active,
            fade_color: None,
        }
    }

    /// Draws soft `16px` left / `22px` right gradient edge fades matching `v2.1.0` `TopBarMediaPill`.
    pub fn fade_color(mut self, color: Color) -> Self {
        self.fade_color = Some(color);
        self
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for MarqueeText<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<MarqueeState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(MarqueeState::default())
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
        let state = tree.state.downcast_mut::<MarqueeState>();
        let avail_w = limits.max().width.min(self.max_width);
        let child_limits = Limits::new(Size::ZERO, Size::new(f32::INFINITY, limits.max().height));
        let mut child_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        let natural = child_node.size();
        let overflow = (natural.width - avail_w).max(0.0);
        state.overflow = overflow;

        if overflow <= 1.0 {
            state.offset = 0.0;
            state.dir = 1.0;
            state.pause_remaining = 0.40;
            state.resetting = false;
            state.last_frame = None;
        } else if self.active {
            if !state.was_active {
                state.resetting = false;
                state.dir = 1.0;
                state.pause_remaining = 0.40;
            }
            state.offset = state.offset.clamp(0.0, overflow);
        } else if state.was_active && state.offset > 0.5 {
            state.resetting = true;
            state.reset_start_offset = state.offset;
            state.reset_elapsed = 0.0;
        }
        state.was_active = self.active;

        child_node.move_to_mut(Point::new(-state.offset, 0.0));
        Node::with_children(
            Size::new(natural.width.min(avail_w), natural.height),
            vec![child_node],
        )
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

        let state = tree.state.downcast_mut::<MarqueeState>();
        let needs_tick = (self.active && state.overflow > 1.0) || state.resetting;
        if !needs_tick {
            state.last_frame = None;
            return;
        }

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let dt = match state.last_frame {
                Some(prev) => {
                    let elapsed = now.saturating_duration_since(prev);
                    if elapsed < Duration::from_millis(2) {
                        shell.request_redraw();
                        return;
                    }
                    elapsed.as_secs_f32().min(0.05)
                }
                None => 1.0 / 60.0,
            };
            state.last_frame = Some(*now);

            if state.resetting {
                state.reset_elapsed += dt;
                let raw = (state.reset_elapsed / RESET_DURATION_SEC).clamp(0.0, 1.0);
                // OutCubic
                let eased = 1.0 - (1.0 - raw).powi(3);
                state.offset = state.reset_start_offset * (1.0 - eased);
                shell.invalidate_layout();
                if raw >= 1.0 {
                    state.offset = 0.0;
                    state.resetting = false;
                    state.last_frame = None;
                } else {
                    shell.request_redraw();
                }
            } else {
                if state.pause_remaining > 0.0 {
                    state.pause_remaining = (state.pause_remaining - dt).max(0.0);
                } else {
                    state.offset += state.dir * SCROLL_SPEED_PX_PER_SEC * dt;
                    if state.offset >= state.overflow {
                        state.offset = state.overflow;
                        state.dir = -1.0;
                        state.pause_remaining = EDGE_PAUSE_SEC;
                    } else if state.offset <= 0.0 {
                        state.offset = 0.0;
                        state.dir = 1.0;
                        state.pause_remaining = EDGE_PAUSE_SEC;
                    }
                    shell.invalidate_layout();
                }
                shell.request_redraw();
            }
        } else {
            shell.request_redraw();
        }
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
        let state = tree.state.downcast_ref::<MarqueeState>();
        let bounds = layout.bounds();
        let clip_rect = bounds.intersection(viewport).unwrap_or(bounds);
        let child_layout = layout.children().next().unwrap();
        renderer.with_layer(clip_rect, |renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                &clip_rect,
            );

            if let Some(fade_col) = self.fade_color
                && fade_col.a > 0.05
            {
                let transparent = with_alpha(fade_col, 0.0);
                if state.offset > 1.0 {
                    let lw = 14.0_f32.min(bounds.width * 0.35);
                    let grad = Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                        .add_stop(0.0, fade_col)
                        .add_stop(1.0, transparent);
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle::new(bounds.position(), Size::new(lw, bounds.height)),
                            border: Border::default(),
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Background::Gradient(Gradient::Linear(grad)),
                    );
                }
                if state.overflow > 1.0 && state.offset < state.overflow - 1.0 {
                    let rw = 20.0_f32.min(bounds.width * 0.4);
                    let grad = Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                        .add_stop(0.0, transparent)
                        .add_stop(1.0, fade_col);
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle::new(
                                Point::new(bounds.x + bounds.width - rw, bounds.y),
                                Size::new(rw, bounds.height),
                            ),
                            border: Border::default(),
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Background::Gradient(Gradient::Linear(grad)),
                    );
                }
            }
        });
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
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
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

impl<'a, Message: 'a, Theme: 'a, Renderer> From<MarqueeText<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(m: MarqueeText<'a, Message, Theme, Renderer>) -> Self {
        Self::new(m)
    }
}
