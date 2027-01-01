//! QuickSettings M3 Expressive tiles (`wide_tile`, `split_tile`, `compact_tile`)
//! matching `v2.1.0` `WideTile.qml` & `SplitTile.qml` visual anatomy.

use crate::icons::{IconName, vector_icon};
use crate::theme::{ExpdTheme, with_alpha};
use crate::{UiInteractionEvent, emit_ui_interaction};
use iced::widget::{button, column, container, mouse_area, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

/// Exact `v2.1.0` `WideTile` (`h=58`, `r: 18` active / `29` inactive, `primary/on_primary` active).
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
        c.primary
    } else {
        c.surface_container_high
    };
    let bg_hover = if active {
        with_alpha(c.primary, 0.92)
    } else {
        c.surface_container_highest
    };
    let fg = if active { c.on_primary } else { c.on_surface };
    let sub_fg = if active {
        with_alpha(c.on_primary, 0.78)
    } else {
        c.on_surface_variant
    };
    let radius = if active { 18.0 } else { 29.0 };

    let sub = subtitle.into();
    let mut text_col = column![
        text(title.into())
            .size(12.0)
            .font(theme.font_sans_semibold)
            .color(fg)
            .wrapping(text::Wrapping::None)
    ]
    .spacing(0);
    if !sub.is_empty() {
        text_col = text_col.push(
            text(sub)
                .size(10.0)
                .font(theme.font_sans)
                .color(sub_fg)
                .wrapping(text::Wrapping::None),
        );
    }

    button(
        row![vector_icon(icon, 18.0, fg), text_col]
            .spacing(11)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(58.0))
    .padding(iced::Padding {
        top: 8.0,
        right: 14.0,
        bottom: 8.0,
        left: 16.0,
    })
    .style(move |_, status| {
        let fill = match status {
            button::Status::Hovered => bg_hover,
            button::Status::Pressed => with_alpha(bg_hover, 0.85),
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
        emit_ui_interaction(UiInteractionEvent::Toggle(!active));
        on_toggle.clone()
    })
    .into()
}

/// Exact `v2.1.0` `SplitTile` (`h=62`, `r: 20` active / `31` inactive, `primary_container` active):
/// left `44×44` icon circle/squircle toggles feature; right body + chevron opens subpage.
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
    let chev_fg = if active {
        with_alpha(c.on_primary_container, 0.72)
    } else {
        c.on_surface_variant
    };
    let tile_radius = if active { 20.0 } else { 31.0 };
    let icon_radius = if active { 12.0 } else { 22.0 };
    let icon_bg = if active {
        with_alpha(c.primary, 0.24)
    } else {
        c.surface_container_highest
    };
    let icon_bg_hover = if active { c.primary } else { c.outline_variant };
    let icon_fg_hover = if active { c.on_primary } else { c.on_surface };

    let icon_btn = button(
        container(vector_icon(icon, 19.0, fg))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(44.0))
    .height(Length::Fixed(44.0))
    .padding(0)
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hovered {
                icon_bg_hover
            } else {
                icon_bg
            })),
            text_color: if hovered { icon_fg_hover } else { fg },
            border: Border {
                radius: icon_radius.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press_with(move || {
        emit_ui_interaction(UiInteractionEvent::Toggle(!active));
        on_toggle.clone()
    });

    let sub = subtitle.into();
    let mut text_col = column![
        text(title.into())
            .size(12.0)
            .font(theme.font_sans_semibold)
            .color(fg)
            .wrapping(text::Wrapping::None)
    ]
    .spacing(1)
    .width(Length::Fill);
    if !sub.is_empty() {
        text_col = text_col.push(
            text(sub)
                .size(10.0)
                .font(theme.font_sans)
                .color(sub_fg)
                .wrapping(text::Wrapping::None),
        );
    }

    let menu_btn = button(
        row![text_col, vector_icon(IconName::ChevronRight, 13.0, chev_fg)]
            .spacing(6)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(iced::Padding {
        top: 6.0,
        right: 12.0,
        bottom: 6.0,
        left: 8.0,
    })
    .style(move |_, status| {
        let fill = match status {
            button::Status::Hovered => with_alpha(fg, 0.06),
            button::Status::Pressed => with_alpha(fg, 0.12),
            _ => Color::TRANSPARENT,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: fg,
            border: Border {
                radius: iced::border::Radius {
                    top_left: 0.0,
                    bottom_left: 0.0,
                    top_right: tile_radius,
                    bottom_right: tile_radius,
                },
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press_with(move || {
        emit_ui_interaction(UiInteractionEvent::TileClick);
        on_menu.clone()
    });

    container(
        row![
            container(icon_btn).padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 9.0,
            }),
            menu_btn,
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(62.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: tile_radius.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}

/// Compact `1×1` QuickSettings tile (`h=58`, `r: 18` active / `29` inactive):
/// left-click toggles, optional right-click opens subpage.
pub fn compact_tile<'a, Message: Clone + 'a>(
    icon: IconName,
    active: bool,
    theme: &ExpdTheme,
    on_toggle: Message,
    on_menu: Option<Message>,
) -> Element<'a, Message> {
    let c = theme.colors;
    let bg = if active {
        c.primary
    } else {
        c.surface_container_high
    };
    let bg_hover = if active {
        with_alpha(c.primary, 0.92)
    } else {
        c.surface_container_highest
    };
    let fg = if active { c.on_primary } else { c.on_surface };
    let radius = if active { 18.0 } else { 29.0 };

    let btn = button(
        container(vector_icon(icon, 19.0, fg))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(58.0))
    .padding(0)
    .style(move |_, status| {
        let fill = match status {
            button::Status::Hovered => bg_hover,
            button::Status::Pressed => with_alpha(bg_hover, 0.85),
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
        emit_ui_interaction(UiInteractionEvent::Toggle(!active));
        on_toggle.clone()
    });

    if let Some(menu_msg) = on_menu {
        mouse_area(btn).on_right_press(menu_msg).into()
    } else {
        btn.into()
    }
}
