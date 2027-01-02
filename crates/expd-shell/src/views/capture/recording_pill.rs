//! Floating click-through `RecordingPill` (`v2.1.0` `RecordingPill.qml` parity).
//!
//! Fullscreen overlay surface with a dynamic Wayland `input_zone` covering ONLY the
//! top-center pill (`topMargin: 42`, `height: 34`, `radius: 17`), plus an optional
//! red `2px` `#EF4444` region outline outset 3px outside the recorded rectangle so
//! the border itself is never captured in the video.

use crate::platform::InputRect;
use expd_core::runtime::RecordingState;
use expd_ui::theme::{ExpdTheme, with_alpha};
use iced::advanced::layout::{Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget};
use iced::widget::{button, container, row, text};
use iced::{
    Alignment, Background, Border, Color, Element, Event, Length, Padding, Point, Rectangle,
    Shadow, Size, Vector, mouse, window,
};
use std::time::Instant;

const PILL_TOP_MARGIN: f32 = 42.0;
const PILL_HEIGHT: f32 = 34.0;
const DOT_PULSE_PERIOD_SECS: f32 = 1.2; // 600ms down + 600ms up

#[derive(Debug, Clone)]
pub enum RecordingPillMessage {
    StopClicked,
    PillBoundsChanged(InputRect),
}

#[derive(Debug)]
pub struct RecordingPillState {
    pub surface_id: Option<window::Id>,
    pub active: bool,
    pub output_name: String,
    pub local_x: i32,
    pub local_y: i32,
    pub width: i32,
    pub height: i32,
    pub started_at: Instant,
    pub elapsed_secs: u64,
    pub dot_opacity: f32,
    pub last_input_rect: Option<InputRect>,
}

impl Default for RecordingPillState {
    fn default() -> Self {
        Self {
            surface_id: None,
            active: false,
            output_name: String::new(),
            local_x: 0,
            local_y: 0,
            width: 0,
            height: 0,
            started_at: Instant::now(),
            elapsed_secs: 0,
            dot_opacity: 1.0,
            last_input_rect: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordingPillAction {
    None,
    Open { output_name: String },
    Close(window::Id),
}

impl RecordingPillState {
    pub fn is_animating(&self) -> bool {
        self.active && self.surface_id.is_some()
    }

    pub fn sync_from_core(&mut self, rec: &RecordingState) -> RecordingPillAction {
        if rec.active && !self.active {
            self.active = true;
            self.output_name = rec.output.clone();
            self.local_x = rec.local_x;
            self.local_y = rec.local_y;
            self.width = rec.width;
            self.height = rec.height;
            self.started_at = Instant::now();
            self.elapsed_secs = 0;
            self.dot_opacity = 1.0;
            self.last_input_rect = None;
            return RecordingPillAction::Open {
                output_name: rec.output.clone(),
            };
        }
        if !rec.active && self.active {
            self.active = false;
            self.last_input_rect = None;
            if let Some(id) = self.surface_id.take() {
                return RecordingPillAction::Close(id);
            }
        }
        RecordingPillAction::None
    }

    pub fn tick(&mut self, now: Instant) {
        if !self.active {
            return;
        }
        let secs = now.saturating_duration_since(self.started_at).as_secs_f32();
        self.elapsed_secs = secs as u64;
        // Smooth 600ms InOutQuad oscillation between 1.0 and 0.35
        let phase = (secs % DOT_PULSE_PERIOD_SECS) / DOT_PULSE_PERIOD_SECS;
        let tri = if phase < 0.5 {
            phase * 2.0
        } else {
            (1.0 - phase) * 2.0
        };
        let eased = if tri < 0.5 {
            2.0 * tri * tri
        } else {
            1.0 - (-2.0 * tri + 2.0).powi(2) * 0.5
        };
        self.dot_opacity = 1.0 - 0.65 * eased;
    }

    pub fn view<'a>(&'a self, theme: &ExpdTheme) -> Element<'a, RecordingPillMessage> {
        let c = &theme.colors;
        let mins = self.elapsed_secs / 60;
        let secs = self.elapsed_secs % 60;
        let timer_str = format!("REC {:02}:{:02}", mins, secs);

        let dot_col = Color::from_rgba(1.0, 0x5C as f32 / 255.0, 0x5C as f32 / 255.0, self.dot_opacity);
        let dot = container(iced::widget::Space::new().width(Length::Fixed(9.0)).height(Length::Fixed(9.0)))
            .width(Length::Fixed(9.0))
            .height(Length::Fixed(9.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(dot_col)),
                border: Border {
                    radius: 4.5.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

        let timer_lbl = text(timer_str)
            .size(11)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..theme.font_mono
            })
            .color(c.on_surface);

        let stop_btn = button(
            text("Stop")
                .size(10)
                .font(theme.font_sans_semibold)
                .color(Color::WHITE),
        )
        .padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 8.0,
        })
        .height(Length::Fixed(22.0))
        .on_press(RecordingPillMessage::StopClicked)
        .style(|_t, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Color::from_rgb8(0xFF, 0x6B, 0x6B)
                }
                _ => Color::from_rgb8(0xE5, 0x48, 0x4D),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: Color::WHITE,
                border: Border {
                    radius: 11.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        });

        let pill_bg = c.glass_surface_high();
        let pill_border = with_alpha(Color::from_rgb8(0xFF, 0x5C, 0x5C), 0.55);
        let pill = container(
            row![dot, timer_lbl, stop_btn]
                .spacing(8)
                .align_y(Alignment::Center),
        )
        .height(Length::Fixed(PILL_HEIGHT))
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        })
        .center_y(Length::Fixed(PILL_HEIGHT))
        .style(move |_| container::Style {
            background: Some(Background::Color(pill_bg)),
            border: Border {
                color: pill_border,
                width: 1.0,
                radius: 17.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(Color::BLACK, 0.28),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            },
            ..Default::default()
        });

        let region = (self.width >= 4 && self.height >= 4).then_some(Rectangle {
            x: (self.local_x - 3) as f32,
            y: (self.local_y - 3) as f32,
            width: (self.width + 6) as f32,
            height: (self.height + 6) as f32,
        });

        Element::new(RecordingPillHost {
            pill: pill.into(),
            region,
        })
    }
}

#[derive(Default)]
struct RecordingPillHostState {
    last_reported: Option<InputRect>,
}

struct RecordingPillHost<'a> {
    pill: Element<'a, RecordingPillMessage>,
    region: Option<Rectangle>,
}

impl<'a> Widget<RecordingPillMessage, iced::Theme, iced::Renderer> for RecordingPillHost<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<RecordingPillHostState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(RecordingPillHostState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.pill)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.pill));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let vp = limits.max();
        let pill_limits = Limits::new(Size::ZERO, vp);
        let mut pill_node =
            self.pill
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &pill_limits);
        let sz = pill_node.size();
        let x = ((vp.width - sz.width) * 0.5).max(8.0);
        pill_node.move_to_mut(Point::new(x, PILL_TOP_MARGIN));
        Node::with_children(vp, vec![pill_node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, RecordingPillMessage>,
        viewport: &Rectangle,
    ) {
        let pill_layout = layout.children().next().unwrap();
        let b = pill_layout.bounds();
        self.pill.as_widget_mut().update(
            &mut tree.children[0],
            event,
            pill_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        if b.width > 10.0 && b.height > 10.0 {
            let rect = InputRect {
                x: b.x.floor() as i32,
                y: b.y.floor() as i32,
                width: b.width.ceil() as i32,
                height: b.height.ceil() as i32,
            };
            let state = tree.state.downcast_mut::<RecordingPillHostState>();
            if state.last_reported != Some(rect) {
                state.last_reported = Some(rect);
                shell.publish(RecordingPillMessage::PillBoundsChanged(rect));
            }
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
        let pill_layout = layout.children().next().unwrap();
        if cursor.is_over(pill_layout.bounds()) {
            self.pill.as_widget().mouse_interaction(
                &tree.children[0],
                pill_layout,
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
            self.pill.as_widget_mut().operate(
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

        // Red 2px outline outset 3px outside the captured region (click-through)
        if let Some(reg) = self.region {
            renderer.fill_quad(
                Quad {
                    bounds: reg,
                    border: Border {
                        color: Color::from_rgb8(0xEF, 0x44, 0x44),
                        width: 2.0,
                        radius: 0.0.into(),
                    },
                    ..Quad::default()
                },
                Background::Color(Color::TRANSPARENT),
            );
        }

        let pill_layout = layout.children().next().unwrap();
        self.pill.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            pill_layout,
            cursor,
            viewport,
        );
    }
}
