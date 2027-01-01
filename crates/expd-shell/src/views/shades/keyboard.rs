//! Exact `v2.1.0` `KeyboardShadeContent` (`312px` wide).
//! M3E segmented vertical list of keyboard layouts where the active layout morphs to a full
//! capsule (`r=27`, `primary/on_primary`) and inactive rows use `22px` outer / `6px` inner radii.

use expd_core::umbriel::UmbrielState;
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::theme::ExpdTheme;
use iced::border::Radius;
use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

#[derive(Debug, Clone)]
pub enum KeyboardShadeMessage {
    SwitchLayout(usize),
    OpenConfig,
}

pub fn short_code_for(name: &str) -> String {
    let lo = name.to_ascii_lowercase();
    if lo.contains("spanish") || lo.contains("español") || lo == "es" {
        "ES".into()
    } else if lo.contains("english (uk)") || lo.contains("british") || lo == "gb" {
        "GB".into()
    } else if lo.contains("english") || lo == "us" {
        "US".into()
    } else if lo.contains("french") || lo.contains("français") || lo == "fr" {
        "FR".into()
    } else if lo.contains("german") || lo.contains("deutsch") || lo == "de" {
        "DE".into()
    } else if lo.contains("portuguese") || lo.contains("português") || lo == "pt" {
        "PT".into()
    } else if lo.contains("italian") || lo == "it" {
        "IT".into()
    } else if lo.contains("russian") || lo == "ru" {
        "RU".into()
    } else if lo.contains("japanese") || lo == "jp" {
        "あ".into()
    } else if lo.contains("korean") || lo == "kr" {
        "한".into()
    } else if lo.contains("chinese") || lo == "cn" {
        "中".into()
    } else {
        name.chars()
            .filter(|c| c.is_alphanumeric())
            .take(2)
            .collect::<String>()
            .to_uppercase()
    }
}

pub fn view<'a>(
    compositor: &'a UmbrielState,
    theme: &ExpdTheme,
) -> Element<'a, KeyboardShadeMessage> {
    let c = theme.colors;

    let header = row![
        text("Keyboard Layout")
            .size(15.0)
            .font(theme.font_sans_semibold)
            .color(c.on_surface),
        Space::new().width(Length::Fill),
        button(
            container(vector_icon(IconName::Settings, 17.0, c.on_surface))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(Length::Fixed(30.0))
        .height(Length::Fixed(30.0))
        .padding(0)
        .style(move |_, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => c.surface_container_highest,
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: c.on_surface,
                border: Border {
                    radius: 15.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(KeyboardShadeMessage::OpenConfig),
    ]
    .align_y(Alignment::Center);

    let layouts = &compositor.keyboard_layouts;
    let active_idx = compositor.current_keyboard_layout_index;
    let count = layouts.len();

    let mut list_col = column![].spacing(3).width(Length::Fill);

    if layouts.is_empty() {
        list_col = list_col.push(
            container(
                text("No keyboard layouts reported")
                    .size(12.0)
                    .font(theme.font_sans)
                    .color(c.on_surface_variant),
            )
            .padding([16.0, 12.0]),
        );
    } else {
        for (idx, name) in layouts.iter().enumerate() {
            let is_active = idx == active_idx;
            let is_first = idx == 0;
            let is_last = idx + 1 == count;
            let top_r = if is_active {
                27.0
            } else if is_first {
                22.0
            } else {
                6.0
            };
            let bot_r = if is_active {
                27.0
            } else if is_last {
                22.0
            } else {
                6.0
            };
            let radius = Radius {
                top_left: top_r,
                top_right: top_r,
                bottom_left: bot_r,
                bottom_right: bot_r,
            };
            let fg = if is_active { c.on_primary } else { c.on_surface };
            let bg = if is_active {
                c.primary
            } else {
                c.surface_container_high
            };
            let bg_hover = if is_active {
                c.primary
            } else {
                c.surface_container_highest
            };

            let code = short_code_for(name);
            let row_btn = button(
                container(
                    row![
                        container(
                            text(code)
                                .size(12.0)
                                .font(theme.font_sans_semibold)
                                .color(fg)
                        )
                        .width(Length::Fixed(26.0))
                        .center_x(Length::Fixed(26.0)),
                        text(name.as_str())
                            .size(14.0)
                            .font(if is_active {
                                theme.font_sans_medium
                            } else {
                                theme.font_sans_semibold
                            })
                            .color(fg)
                            .wrapping(text::Wrapping::Glyph)
                            .ellipsize(iced::advanced::text::Ellipsize::End(
                                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                            ))
                            .width(Length::Fill),
                    ]
                    .spacing(14)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_y(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fixed(54.0))
            .padding([0.0, 18.0])
            .style(move |_, status| {
                let fill = match status {
                    button::Status::Hovered | button::Status::Pressed => bg_hover,
                    _ => bg,
                };
                button::Style {
                    background: Some(Background::Color(fill)),
                    text_color: fg,
                    border: Border {
                        radius,
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(KeyboardShadeMessage::SwitchLayout(idx));

            list_col = list_col.push(row_btn);
        }
    }

    column![header, list_col]
        .spacing(12)
        .width(Length::Fill)
        .into()
}
