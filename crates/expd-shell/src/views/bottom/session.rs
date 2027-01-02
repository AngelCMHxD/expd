//! M3 Expressive Power & Session overlay content matching `v2.1.0` `SessionOverlayContent.qml`.
//!
//! 4 tactile cards (`Lock`, `Suspend`, `Reboot`, `Power Off`) with spring hover/press scale,
//! spring corner radius morph (`29 -> 18`), shortcut keycap badges (`1`–`4`), and `1-4` / `L-S-R-P`
//! keyboard shortcuts.

use expd_ui::icons::{IconName, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, SPATIAL_DEFAULT, SPATIAL_FAST, Spring};
use expd_ui::theme::{ExpdTheme, lerp_color, with_alpha};
use expd_ui::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{Space, column, row, text};
use iced::{
    Alignment, Background, Border, Element, Event, Length, Padding, Point, Rectangle, Shadow,
    Size, Transformation, mouse, window,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAction {
    Lock,
    Suspend,
    Reboot,
    PowerOff,
}

#[derive(Debug, Clone)]
pub enum SessionOverlayMessage {
    Run(SessionAction),
}

pub fn view<'a>(
    theme: &ExpdTheme,
    motion_scale: MotionScale,
) -> Element<'a, SessionOverlayMessage> {
    let c = &theme.colors;
    let header = row![
        text("Power & Session")
            .size(14)
            .font(theme.font_sans_semibold)
            .color(c.on_surface),
        Space::new().width(Length::Fill),
        text("Press 1–4 or Esc")
            .size(11)
            .font(theme.font_sans)
            .color(c.on_surface_variant),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let cards = row![
        Element::new(SessionCardWidget::new(
            "1",
            IconName::Lock,
            "Lock",
            SessionAction::Lock,
            false,
            theme.clone(),
            motion_scale,
        )),
        Element::new(SessionCardWidget::new(
            "2",
            IconName::Moon,
            "Suspend",
            SessionAction::Suspend,
            false,
            theme.clone(),
            motion_scale,
        )),
        Element::new(SessionCardWidget::new(
            "3",
            IconName::Restart,
            "Reboot",
            SessionAction::Reboot,
            false,
            theme.clone(),
            motion_scale,
        )),
        Element::new(SessionCardWidget::new(
            "4",
            IconName::Power,
            "Power Off",
            SessionAction::PowerOff,
            true,
            theme.clone(),
            motion_scale,
        )),
    ]
    .spacing(10)
    .width(Length::Fill);

    column![header, cards]
        .spacing(14)
        .padding(Padding::from(18.0))
        .width(Length::Fill)
        .into()
}

struct SessionCardState {
    hovered: bool,
    pressed: bool,
    scale: Spring,
    radius: Spring,
    hover_t: Spring,
    last_frame: Option<Instant>,
}

impl Default for SessionCardState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            scale: Spring::new_normalized(1.0, SPATIAL_FAST),
            radius: Spring::new(29.0, SPATIAL_DEFAULT),
            hover_t: Spring::new_normalized(0.0, EFFECTS_FAST),
            last_frame: None,
        }
    }
}

impl SessionCardState {
    fn is_animating(&self) -> bool {
        !self.scale.is_settled() || !self.radius.is_settled() || !self.hover_t.is_settled()
    }
}

struct SessionCardWidget<'a> {
    num: &'static str,
    label: &'static str,
    action: SessionAction,
    danger: bool,
    icon_normal: Element<'a, SessionOverlayMessage>,
    icon_hover: Element<'a, SessionOverlayMessage>,
    theme: ExpdTheme,
    motion_scale: MotionScale,
}

impl<'a> SessionCardWidget<'a> {
    fn new(
        num: &'static str,
        icon: IconName,
        label: &'static str,
        action: SessionAction,
        danger: bool,
        theme: ExpdTheme,
        motion_scale: MotionScale,
    ) -> Self {
        let hover_fg = if danger {
            theme.colors.on_error()
        } else {
            theme.colors.on_primary_container
        };
        let icon_normal = vector_icon(icon, 22.0, theme.colors.on_surface).into();
        let icon_hover = vector_icon(icon, 22.0, hover_fg).into();
        Self {
            num,
            label,
            action,
            danger,
            icon_normal,
            icon_hover,
            theme,
            motion_scale,
        }
    }
}

impl<'a> Widget<SessionOverlayMessage, iced::Theme, iced::Renderer> for SessionCardWidget<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SessionCardState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SessionCardState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.icon_normal), Tree::new(&self.icon_hover)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.icon_normal, &mut self.icon_hover]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(92.0))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let sz = limits.resolve(Length::Fill, Length::Fixed(92.0), Size::new(96.0, 92.0));
        let ic_lim = Limits::new(Size::ZERO, Size::new(22.0, 22.0));
        let n0 = self
            .icon_normal
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &ic_lim);
        let n1 = self
            .icon_hover
            .as_widget_mut()
            .layout(&mut tree.children[1], renderer, &ic_lim);
        Node::with_children(sz, vec![n0, n1])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, SessionOverlayMessage>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<SessionCardState>();
        let bounds = layout.bounds();
        let over = cursor.is_over(bounds);

        if over != state.hovered {
            state.hovered = over;
            if over {
                emit_ui_interaction(UiInteractionEvent::Hover);
            }
            state.radius.set_target(if over { 18.0 } else { 29.0 });
            state.hover_t.set_target(if over { 1.0 } else { 0.0 });
            state.scale.set_target(if state.pressed {
                0.93
            } else if over {
                1.04
            } else {
                1.0
            });
            shell.request_redraw();
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                state.pressed = true;
                state.scale.set_target(0.93);
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                state.scale.set_target(if over { 1.04 } else { 1.0 });
                if over {
                    emit_ui_interaction(UiInteractionEvent::TileClick);
                    shell.publish(SessionOverlayMessage::Run(self.action));
                }
                shell.request_redraw();
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.is_animating() {
                    let dt = match state.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32().min(0.05)
                        }
                        None => 1.0 / 60.0,
                    };
                    state.last_frame = Some(*now);
                    let mut m = false;
                    m |= state.scale.step(dt, self.motion_scale);
                    m |= state.radius.step(dt, self.motion_scale);
                    m |= state.hover_t.step(dt, self.motion_scale);
                    if m {
                        shell.request_redraw();
                    } else {
                        state.last_frame = None;
                    }
                } else {
                    state.last_frame = None;
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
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
        use iced::advanced::text::{self as adv_text, Renderer as _};

        let state = tree.state.downcast_ref::<SessionCardState>();
        let b = layout.bounds();
        let c = &self.theme.colors;
        let t = state.hover_t.value().clamp(0.0, 1.0);
        let scale = state.scale.value();
        let radius = state.radius.value().clamp(12.0, 32.0);

        let hover_bg = if self.danger {
            c.error
        } else {
            c.primary_container
        };
        let hover_fg = if self.danger {
            c.on_error()
        } else {
            c.on_primary_container
        };

        let card_bg = lerp_color(c.surface_container_high, hover_bg, t);
        let fg = lerp_color(c.on_surface, hover_fg, t);
        let cap_bg = lerp_color(c.surface_container_highest, with_alpha(hover_fg, 0.2), t);
        let cap_fg = lerp_color(c.on_surface_variant, hover_fg, t);

        let cx = b.center_x();
        let cy = b.center_y();
        let tx = Transformation::translate(cx, cy)
            * Transformation::scale(scale)
            * Transformation::translate(-cx, -cy);

        renderer.with_transformation(tx, |renderer| {
            // Card pill
            renderer.fill_quad(
                Quad {
                    bounds: b,
                    border: Border {
                        radius: radius.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(card_bg),
            );

            // Shortcut keycap badge (16x16, topMargin: 8)
            let cap_rect = Rectangle {
                x: cx - 8.0,
                y: b.y + 8.0,
                width: 16.0,
                height: 16.0,
            };
            renderer.fill_quad(
                Quad {
                    bounds: cap_rect,
                    border: Border {
                        radius: 6.0.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(cap_bg),
            );
            renderer.fill_text(
                adv_text::Text {
                    content: self.num.to_string(),
                    bounds: Size::new(16.0, 16.0),
                    size: 10.0.into(),
                    line_height: adv_text::LineHeight::default(),
                    font: self.theme.font_sans_bold,
                    align_x: adv_text::Alignment::Center,
                    align_y: iced::alignment::Vertical::Center,
                    shaping: adv_text::Shaping::Basic,
                    wrapping: adv_text::Wrapping::None,
                    ellipsize: adv_text::Ellipsize::None,
                },
                Point::new(cap_rect.center_x(), cap_rect.center_y()),
                cap_fg,
                cap_rect,
            );

            // Icon (22x22) + Label (12px Medium), verticalCenterOffset: +7
            let ic_idx = if t >= 0.5 { 1 } else { 0 };
            if let Some(ic_layout) = layout.children().nth(ic_idx) {
                let ic_x = cx - 11.0;
                let ic_y = cy + 7.0 - 18.0;
                let ic_tx = Transformation::translate(
                    ic_x - ic_layout.bounds().x,
                    ic_y - ic_layout.bounds().y,
                );
                let ic_widget = if ic_idx == 1 {
                    &self.icon_hover
                } else {
                    &self.icon_normal
                };
                renderer.with_transformation(ic_tx, |renderer| {
                    ic_widget.as_widget().draw(
                        &tree.children[ic_idx],
                        renderer,
                        theme,
                        style,
                        ic_layout,
                        cursor,
                        viewport,
                    );
                });
            }

            let label_y = cy + 7.0 + 13.0;
            renderer.fill_text(
                adv_text::Text {
                    content: self.label.to_string(),
                    bounds: Size::new(b.width - 8.0, 18.0),
                    size: 12.0.into(),
                    line_height: adv_text::LineHeight::default(),
                    font: self.theme.font_sans_medium,
                    align_x: adv_text::Alignment::Center,
                    align_y: iced::alignment::Vertical::Center,
                    shaping: adv_text::Shaping::Basic,
                    wrapping: adv_text::Wrapping::None,
                    ellipsize: adv_text::Ellipsize::None,
                },
                Point::new(cx, label_y),
                fg,
                b,
            );
        });
    }
}
