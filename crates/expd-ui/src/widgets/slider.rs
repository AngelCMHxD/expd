//! Material 3 Expressive sliders (`a17_slider` for QuickSettings & `m3e_slider` for Settings).

use crate::icons::{IconName, vector_icon};
use crate::theme::{ExpdTheme, with_alpha};
use crate::{UiInteractionEvent, emit_ui_interaction};
use iced::widget::{Slider, container, row, slider, text};
use iced::{Alignment, Background, Border, Color, Element, Length};
use std::ops::RangeInclusive;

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

/// Android 17 / M3E pill-bar slider with leading icon and live percentage readout (`a17_slider`).
pub fn a17_slider<'a, Message: Clone + 'a>(
    icon: IconName,
    value: f32,
    range: RangeInclusive<f32>,
    theme: &ExpdTheme,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    let c = theme.colors;
    let pct = ((*range.end() - *range.start()).abs() > 1e-4)
        .then(|| ((value - *range.start()) / (*range.end() - *range.start()) * 100.0).round() as i32)
        .unwrap_or(0);
    let bg = with_alpha(c.surface_container_high, 0.72);

    container(
        row![
            vector_icon(icon, 18.0, c.primary),
            m3e_slider(range, value, theme, on_change).width(Length::Fill),
            text(format!("{pct}%"))
                .size(theme.typo.label)
                .color(c.on_surface_variant)
                .width(Length::Fixed(34.0)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([6.0, 12.0])
    .style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 18.0.into(),
        },
        ..Default::default()
    })
    .into()
}
