//! QuickSettings M3 Expressive tiles (`wide_tile` & `split_tile`).

use crate::icons::{IconName, vector_icon};
use crate::theme::{ExpdTheme, with_alpha};
use crate::{UiInteractionEvent, emit_ui_interaction};
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

/// Simple M3 Expressive QuickSettings toggle tile (`WideTile`).
pub fn wide_tile<'a, Message: Clone + 'a>(
    icon: IconName,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    active: bool,
    theme: &ExpdTheme,
    on_toggle: Message,
) -> Element<'a, Message> {
    let c = theme.colors;
    let bg = if active {
        c.primary_container
    } else {
        c.surface_container_high
    };
    let fg = if active {
        c.on_primary_container
    } else {
        c.on_surface
    };
    let sub_fg = if active {
        with_alpha(c.on_primary_container, 0.78)
    } else {
        c.on_surface_variant
    };
    let radius = if active { 22.0 } else { 18.0 };

    let sub = subtitle.into();
    let mut text_col = column![text(title.into()).size(theme.typo.body).color(fg)].spacing(1);
    if !sub.is_empty() {
        text_col = text_col.push(text(sub).size(theme.typo.caption).color(sub_fg));
    }

    button(
        row![vector_icon(icon, 19.0, fg), text_col]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(58.0))
    .padding([10.0, 14.0])
    .style(move |_, status| {
        let fill = match status {
            button::Status::Hovered => with_alpha(bg, 0.88),
            button::Status::Pressed => with_alpha(bg, 0.76),
            _ => bg,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: fg,
            border: Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press_with(move || {
        emit_ui_interaction(UiInteractionEvent::TileClick);
        on_toggle.clone()
    })
    .into()
}

/// M3 Expressive Split QuickSettings tile (`SplitTile`):
/// left half toggles, right chevron opens expandable subpage (`render_qs_menu` / Wi-Fi / BT / Audio / Night Light).
pub fn split_tile<'a, Message: Clone + 'a>(
    icon: IconName,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    active: bool,
    theme: &ExpdTheme,
    on_toggle: Message,
    on_menu: Message,
) -> Element<'a, Message> {
    let c = theme.colors;
    let bg = if active {
        c.primary_container
    } else {
        c.surface_container_high
    };
    let fg = if active {
        c.on_primary_container
    } else {
        c.on_surface
    };
    let sub_fg = if active {
        with_alpha(c.on_primary_container, 0.78)
    } else {
        c.on_surface_variant
    };
    let div_col = with_alpha(fg, 0.16);
    let radius = if active { 22.0 } else { 18.0 };

    let sub = subtitle.into();
    let mut text_col = column![text(title.into()).size(theme.typo.body).color(fg)].spacing(1);
    if !sub.is_empty() {
        text_col = text_col.push(text(sub).size(theme.typo.caption).color(sub_fg));
    }

    let left_btn = button(
        row![vector_icon(icon, 19.0, fg), text_col]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([10.0, 12.0])
    .style(move |_, status| {
        let fill = match status {
            button::Status::Hovered => with_alpha(fg, 0.08),
            button::Status::Pressed => with_alpha(fg, 0.14),
            _ => Color::TRANSPARENT,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: fg,
            border: Border {
                radius: iced::border::Radius {
                    top_left: radius,
                    bottom_left: radius,
                    top_right: 0.0,
                    bottom_right: 0.0,
                },
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press_with(move || {
        emit_ui_interaction(UiInteractionEvent::TileClick);
        on_toggle.clone()
    });

    let divider = container(iced::widget::Space::new().width(1.0).height(24.0))
        .center_y(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(div_col)),
            ..Default::default()
        });

    let right_btn = button(
        container(vector_icon(IconName::ChevronRight, 16.0, fg))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(36.0))
    .height(Length::Fill)
    .padding(0)
    .style(move |_, status| {
        let fill = match status {
            button::Status::Hovered => with_alpha(fg, 0.08),
            button::Status::Pressed => with_alpha(fg, 0.14),
            _ => Color::TRANSPARENT,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: fg,
            border: Border {
                radius: iced::border::Radius {
                    top_left: 0.0,
                    bottom_left: 0.0,
                    top_right: radius,
                    bottom_right: radius,
                },
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press_with(move || {
        emit_ui_interaction(UiInteractionEvent::PanelOpen);
        on_menu.clone()
    });

    container(row![left_btn, divider, right_btn].align_y(Alignment::Center))
        .width(Length::Fill)
        .height(Length::Fixed(58.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}
