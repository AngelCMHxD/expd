//! Overflow-detecting ping-pong horizontal scrolling text widget (`MarqueeText`).
//! Consumes 0% CPU when text fits or when `active == false`; self-ticks on `RedrawRequested`
//! with a 2ms guard when overflowing and active.

use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector, mouse, window};
use std::time::{Duration, Instant};

const SCROLL_SPEED_PX_PER_SEC: f32 = 34.0;
const EDGE_PAUSE_SEC: f32 = 0.75;

struct MarqueeState {
    offset: f32,
    overflow: f32,
    dir: f32, // +1.0 scrolling left (increasing offset), -1.0 returning
    pause_remaining: f32,
    last_frame: Option<Instant>,
}

impl Default for MarqueeState {
    fn default() -> Self {
        Self {
            offset: 0.0,
            overflow: 0.0,
            dir: 1.0,
            pause_remaining: EDGE_PAUSE_SEC,
            last_frame: None,
        }
    }
}

pub struct MarqueeText<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    max_width: f32,
    active: bool,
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
        }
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
        // Measure child unconstrained horizontally to detect exact overflow.
        let child_limits = Limits::new(Size::ZERO, Size::new(f32::INFINITY, limits.max().height));
        let mut child_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        let natural = child_node.size();
        let overflow = (natural.width - avail_w).max(0.0);
        state.overflow = overflow;
        if overflow <= 1.0 || !self.active {
            state.offset = 0.0;
            state.dir = 1.0;
            state.pause_remaining = EDGE_PAUSE_SEC;
            state.last_frame = None;
        } else {
            state.offset = state.offset.clamp(0.0, overflow);
        }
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
        if !self.active || state.overflow <= 1.0 {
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
