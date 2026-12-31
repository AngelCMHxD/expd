//! Material 3 Expressive containers: `pill`, `surface_card`, `badge`, and `section_header`.

use crate::theme::{ExpdTheme, with_alpha};
use iced::widget::{Container, container, text};
use iced::{Background, Border, Color, Element, Length, Padding};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceTone {
    Low,
    Default,
    High,
    Highest,
    Glass,
    PrimaryContainer,
    SecondaryContainer,
}

impl SurfaceTone {
    pub fn fill(self, theme: &ExpdTheme) -> Color {
        let c = theme.colors;
        match self {
            Self::Low => c.surface_container_low,
            Self::Default => c.surface_container,
            Self::High => c.surface_container_high,
            Self::Highest => c.surface_container_highest,
            Self::Glass => c.glass_surface(),
            Self::PrimaryContainer => c.primary_container,
            Self::SecondaryContainer => c.secondary_container,
        }
    }
}

pub fn surface_card<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    theme: &ExpdTheme,
    tone: SurfaceTone,
    radius: f32,
    padding: impl Into<Padding>,
) -> Container<'a, Message> {
    let bg = tone.fill(theme);
    let border_col = theme.colors.glass_border();
    container(content)
        .padding(padding)
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border_col,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        })
}

/// Top-bar / status pill with full rounding and subtle M3 surface border.
pub fn pill<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    theme: &ExpdTheme,
    bg_override: Option<Color>,
) -> Container<'a, Message> {
    let bg = bg_override.unwrap_or_else(|| theme.colors.glass_surface());
    let border_col = theme.colors.glass_border();
    let radius = theme.radii.full;
    container(content)
        .padding([4.0, 11.0])
        .center_y(Length::Shrink)
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border_col,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        })
}

pub fn badge<'a, Message: 'a>(
    label: impl Into<String>,
    theme: &ExpdTheme,
    accent: Option<Color>,
) -> Container<'a, Message> {
    let bg = accent
        .map(|c| with_alpha(c, 0.22))
        .unwrap_or(theme.colors.secondary_container);
    let fg = accent.unwrap_or(theme.colors.on_secondary_container);
    let r = theme.radii.full;
    container(text(label.into()).size(theme.typo.caption).color(fg))
        .padding([2.0, 8.0])
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                radius: r.into(),
                ..Default::default()
            },
            ..Default::default()
        })
}

pub fn section_header<'a, Message: 'a>(
    label: impl Into<String>,
    theme: &ExpdTheme,
) -> Element<'a, Message> {
    text(label.into())
        .size(theme.typo.label)
        .color(theme.colors.on_surface_variant)
        .into()
}
