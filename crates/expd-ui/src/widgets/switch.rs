//! Material 3 Expressive toggle switch (`m3_switch`).

use crate::theme::ExpdTheme;
use crate::{UiInteractionEvent, emit_ui_interaction};
use iced::widget::{Toggler, toggler};
use iced::{Background, Color};

pub fn m3_switch<'a, Message: 'a>(
    label: Option<String>,
    checked: bool,
    theme: &ExpdTheme,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> Toggler<'a, Message> {
    let c = theme.colors;
    let mut t = toggler(checked)
        .size(22.0)
        .on_toggle(move |next| {
            emit_ui_interaction(UiInteractionEvent::Toggle(next));
            on_toggle(next)
        })
        .style(move |_iced_theme, status| {
            let is_on = matches!(
                status,
                toggler::Status::Active { is_toggled: true }
                    | toggler::Status::Hovered { is_toggled: true }
                    | toggler::Status::Disabled { is_toggled: true }
            );
            toggler::Style {
                background: Background::Color(if is_on {
                    c.primary
                } else {
                    c.surface_container_highest
                }),
                background_border_width: if is_on { 0.0 } else { 1.5 },
                background_border_color: if is_on { Color::TRANSPARENT } else { c.outline },
                foreground: Background::Color(if is_on {
                    c.on_primary
                } else {
                    c.on_surface_variant
                }),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: Some(c.on_surface),
                border_radius: 999.0.into(),
                handle_radius: 999.0.into(),
                handle_margin: 3.0,
                padding_ratio: 0.16,
            }
        });
    if let Some(lbl) = label {
        t = t.label(lbl);
    }
    t
}
