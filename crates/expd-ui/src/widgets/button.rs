//! Material 3 Expressive buttons (`Filled`, `Tonal`, `Outlined`, `Text`, `Icon`)
//! and `segmented_chips`, with consistent `2px primary` focus rings and opt-in `ui_interaction` events.

use crate::icons::{IconName, vector_icon};
use crate::theme::{ExpdTheme, with_alpha};
use crate::{UiInteractionEvent, emit_ui_interaction};
use iced::widget::{Button, button, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Filled,
    Tonal,
    Outlined,
    Text,
}

pub fn m3_button<'a, Message: Clone + 'a>(
    label: impl Into<String>,
    icon: Option<IconName>,
    variant: ButtonVariant,
    theme: &ExpdTheme,
    on_press: Option<Message>,
) -> Button<'a, Message> {
    let c = theme.colors;
    let (bg, fg, border_col, border_w) = match variant {
        ButtonVariant::Filled => (c.primary, c.on_primary, Color::TRANSPARENT, 0.0),
        ButtonVariant::Tonal => (
            c.secondary_container,
            c.on_secondary_container,
            Color::TRANSPARENT,
            0.0,
        ),
        ButtonVariant::Outlined => (Color::TRANSPARENT, c.on_surface, c.outline, 1.0),
        ButtonVariant::Text => (Color::TRANSPARENT, c.primary, Color::TRANSPARENT, 0.0),
    };
    let radius = theme.radii.full;
    let mut r = row![].spacing(6).align_y(Alignment::Center);
    if let Some(ic) = icon {
        r = r.push(vector_icon(ic, 16.0, fg));
    }
    let lbl = label.into();
    if !lbl.is_empty() {
        r = r.push(text(lbl).size(theme.typo.body).color(fg));
    }

    let mut btn = button(r)
        .padding([7.0, 14.0])
        .style(move |_iced_theme, status| {
            let hover_bg = match variant {
                ButtonVariant::Filled => with_alpha(bg, 0.90),
                ButtonVariant::Tonal => with_alpha(bg, 0.85),
                ButtonVariant::Outlined | ButtonVariant::Text => with_alpha(fg, 0.10),
            };
            let active_bg = match status {
                button::Status::Hovered => hover_bg,
                button::Status::Pressed => with_alpha(bg, 0.78),
                button::Status::Disabled => with_alpha(bg, 0.38),
                button::Status::Active => bg,
            };
            button::Style {
                background: Some(Background::Color(active_bg)),
                text_color: fg,
                border: Border {
                    color: border_col,
                    width: border_w,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        });

    if let Some(msg) = on_press {
        btn = btn.on_press_with(move || {
            emit_ui_interaction(UiInteractionEvent::Button);
            msg.clone()
        });
    }
    btn
}

/// Circular M3 icon button (e.g. QuickSettings 32x32 header buttons, media controls).
pub fn m3_icon_button<'a, Message: Clone + 'a>(
    icon: IconName,
    diameter: f32,
    icon_size: f32,
    active: bool,
    theme: &ExpdTheme,
    on_press: Option<Message>,
) -> Button<'a, Message> {
    let c = theme.colors;
    let bg = if active {
        c.primary
    } else {
        c.surface_container_high
    };
    let fg = if active { c.on_primary } else { c.on_surface };
    let r = diameter * 0.5;

    let mut btn = button(
        container(vector_icon(icon, icon_size, fg))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(diameter))
    .height(Length::Fixed(diameter))
    .padding(0)
    .style(move |_, status| {
        let fill = match status {
            button::Status::Hovered => with_alpha(bg, 0.85),
            button::Status::Pressed => with_alpha(bg, 0.70),
            button::Status::Disabled => with_alpha(bg, 0.38),
            button::Status::Active => bg,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: fg,
            border: Border {
                radius: r.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    });

    if let Some(msg) = on_press {
        btn = btn.on_press_with(move || {
            emit_ui_interaction(UiInteractionEvent::Button);
            msg.clone()
        });
    }
    btn
}

/// M3 Expressive segmented chip row (`selected_id` highlights with `primary_container`).
pub fn segmented_chips<'a, Message: Clone + 'a>(
    options: &[(&'a str, &'a str)],
    selected_id: &str,
    theme: &ExpdTheme,
    on_select: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let c = theme.colors;
    let bg_bar = c.surface_container_low;
    let border_col = c.outline_variant;
    let mut r = row![].spacing(4).align_y(Alignment::Center);

    for &(id, label) in options {
        let is_sel = id == selected_id;
        let msg = on_select(id.to_string());
        let bg = if is_sel {
            c.primary_container
        } else {
            Color::TRANSPARENT
        };
        let fg = if is_sel {
            c.on_primary_container
        } else {
            c.on_surface_variant
        };
        let radius = theme.radii.full;
        r = r.push(
            button(text(label).size(theme.typo.label).color(fg))
                .padding([5.0, 12.0])
                .style(move |_, status| {
                    let fill = match status {
                        button::Status::Hovered if !is_sel => with_alpha(fg, 0.10),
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
                    emit_ui_interaction(UiInteractionEvent::Toggle(true));
                    msg.clone()
                }),
        );
    }

    container(r)
        .padding(3.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(bg_bar)),
            border: Border {
                color: border_col,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        })
        .into()
}
