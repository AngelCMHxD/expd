//! Shared floating `ShellToolTip` overlay (`Layer::Overlay`, `keyboard = None`, empty `input_zone`).
//! Reused across TopBar, BottomDock, Shades, and Settings.

use expd_ui::theme::ExpdTheme;
use iced::widget::{Space, container, text};
use iced::{Background, Border, Color, Element, Length};

#[derive(Debug, Clone, Default)]
pub struct TooltipState {
    pub surface_id: Option<iced::window::Id>,
    pub text: Option<String>,
}

impl TooltipState {
    pub fn show(&mut self, label: String) -> bool {
        let was_hidden = self.text.is_none();
        self.text = Some(label);
        was_hidden && self.surface_id.is_none()
    }

    pub fn hide(&mut self) -> Option<iced::window::Id> {
        self.text = None;
        self.surface_id.take()
    }

    pub fn view<'a, Message: 'a>(&self, theme: &ExpdTheme) -> Element<'a, Message> {
        let Some(label) = &self.text else {
            return Space::new().into();
        };
        let c = theme.colors;
        let bg = c.surface_container_highest;
        let border_col = c.outline_variant;
        let fg = c.on_surface;
        let radius_sm = theme.radii.sm;

        container(
            container(
                text(label.clone())
                    .size(theme.typo.caption)
                    .font(theme.font_sans_medium)
                    .color(fg),
            )
                .padding([5.0, 10.0])
                .style(move |_| container::Style {
                    background: Some(Background::Color(bg)),
                    border: Border {
                        color: border_col,
                        width: 1.0,
                        radius: radius_sm.into(),
                    },
                    ..Default::default()
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            ..Default::default()
        })
        .into()
    }
}
