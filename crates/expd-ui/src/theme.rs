//! Material 3 Expressive theme system (`ExpdTheme`) with smooth 320ms palette morphing,
//! glass tokens, corner radii, typography scale, and consistent `2px primary` focus rings.

use expd_core::theme::Palette;
use iced::Color;
use std::time::{Duration, Instant};

pub const THEME_TRANSITION_MS: f32 = 320.0;

/// M3 Expressive corner radii tokens.
#[derive(Debug, Clone, Copy)]
pub struct Radii {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub full: f32,
}

impl Default for Radii {
    fn default() -> Self {
        Self {
            xs: 6.0,
            sm: 10.0,
            md: 14.0,
            lg: 20.0,
            xl: 28.0,
            full: 999.0,
        }
    }
}

/// M3 typography size tokens (in logical pixels).
#[derive(Debug, Clone, Copy)]
pub struct Typography {
    pub display: f32,
    pub headline: f32,
    pub title: f32,
    pub body: f32,
    pub label: f32,
    pub caption: f32,
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            display: 34.0,
            headline: 22.0,
            title: 16.0,
            body: 13.5,
            label: 12.0,
            caption: 11.0,
        }
    }
}

/// Parsed Material 3 Expressive RGBA color palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpdColors {
    pub dark_mode: bool,
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,
    pub tertiary: Color,
    pub surface: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub outline_variant: Color,
    pub error: Color,
}

impl Default for ExpdColors {
    fn default() -> Self {
        Self::from_palette(&Palette::load(true))
    }
}

impl ExpdColors {
    pub fn from_palette(p: &Palette) -> Self {
        Self {
            dark_mode: p.dark_mode,
            primary: parse_hex(&p.primary, (128, 213, 196)),
            on_primary: parse_hex(&p.on_primary, (0, 55, 47)),
            primary_container: parse_hex(&p.primary_container, (0, 80, 69)),
            on_primary_container: parse_hex(&p.on_primary_container, (156, 242, 224)),
            secondary: parse_hex(&p.secondary, (177, 204, 196)),
            secondary_container: parse_hex(&p.secondary_container, (51, 75, 69)),
            on_secondary_container: parse_hex(&p.on_secondary_container, (205, 232, 224)),
            tertiary: parse_hex(&p.tertiary, (169, 203, 227)),
            surface: parse_hex(&p.surface, (14, 21, 19)),
            surface_container_low: parse_hex(&p.surface_container_low, (22, 29, 27)),
            surface_container: parse_hex(&p.surface_container, (26, 33, 31)),
            surface_container_high: parse_hex(&p.surface_container_high, (37, 43, 42)),
            surface_container_highest: parse_hex(&p.surface_container_highest, (48, 54, 52)),
            on_surface: parse_hex(&p.on_surface, (222, 228, 225)),
            on_surface_variant: parse_hex(&p.on_surface_variant, (190, 201, 197)),
            outline: parse_hex(&p.outline, (137, 147, 143)),
            outline_variant: parse_hex(&p.outline_variant, (63, 73, 70)),
            error: parse_hex(&p.error, (255, 180, 171)),
        }
    }

    pub fn lerp(a: Self, b: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            dark_mode: if t >= 0.5 { b.dark_mode } else { a.dark_mode },
            primary: lerp_color(a.primary, b.primary, t),
            on_primary: lerp_color(a.on_primary, b.on_primary, t),
            primary_container: lerp_color(a.primary_container, b.primary_container, t),
            on_primary_container: lerp_color(a.on_primary_container, b.on_primary_container, t),
            secondary: lerp_color(a.secondary, b.secondary, t),
            secondary_container: lerp_color(a.secondary_container, b.secondary_container, t),
            on_secondary_container: lerp_color(
                a.on_secondary_container,
                b.on_secondary_container,
                t,
            ),
            tertiary: lerp_color(a.tertiary, b.tertiary, t),
            surface: lerp_color(a.surface, b.surface, t),
            surface_container_low: lerp_color(a.surface_container_low, b.surface_container_low, t),
            surface_container: lerp_color(a.surface_container, b.surface_container, t),
            surface_container_high: lerp_color(
                a.surface_container_high,
                b.surface_container_high,
                t,
            ),
            surface_container_highest: lerp_color(
                a.surface_container_highest,
                b.surface_container_highest,
                t,
            ),
            on_surface: lerp_color(a.on_surface, b.on_surface, t),
            on_surface_variant: lerp_color(a.on_surface_variant, b.on_surface_variant, t),
            outline: lerp_color(a.outline, b.outline, t),
            outline_variant: lerp_color(a.outline_variant, b.outline_variant, t),
            error: lerp_color(a.error, b.error, t),
        }
    }

    pub fn glass_surface(&self) -> Color {
        with_alpha(
            self.surface_container,
            if self.dark_mode { 0.84 } else { 0.88 },
        )
    }

    pub fn glass_surface_soft(&self) -> Color {
        with_alpha(
            self.surface_container_high,
            if self.dark_mode { 0.56 } else { 0.68 },
        )
    }

    pub fn glass_surface_high(&self) -> Color {
        with_alpha(
            self.surface_container_high,
            if self.dark_mode { 0.88 } else { 0.92 },
        )
    }

    pub fn glass_border(&self) -> Color {
        with_alpha(
            self.outline_variant,
            if self.dark_mode { 0.55 } else { 0.45 },
        )
    }

    pub fn focus_ring(&self) -> Color {
        self.primary
    }
}

/// Complete theme object passed into `expd-ui` widgets and `iced` style closures.
#[derive(Debug, Clone)]
pub struct ExpdTheme {
    pub colors: ExpdColors,
    pub radii: Radii,
    pub typo: Typography,
}

impl Default for ExpdTheme {
    fn default() -> Self {
        Self {
            colors: ExpdColors::default(),
            radii: Radii::default(),
            typo: Typography::default(),
        }
    }
}

impl ExpdTheme {
    pub fn from_palette(p: &Palette) -> Self {
        Self {
            colors: ExpdColors::from_palette(p),
            radii: Radii::default(),
            typo: Typography::default(),
        }
    }

    /// Convert to a matching `iced::Theme` for built-in widgets that accept `&iced::Theme`.
    pub fn to_iced_theme(&self) -> iced::Theme {
        let c = self.colors;
        iced::Theme::custom(
            if c.dark_mode { "expd-dark" } else { "expd-light" }.to_string(),
            iced::theme::Palette {
                background: c.surface,
                text: c.on_surface,
                primary: c.primary,
                success: c.tertiary,
                warning: c.secondary,
                danger: c.error,
            },
        )
    }
}

/// Smoothly interpolates `ExpdTheme` across wallpaper/dark-mode changes over `320ms`.
#[derive(Debug, Clone)]
pub struct ThemeAnimator {
    from: ExpdColors,
    target: ExpdColors,
    current: ExpdColors,
    started_at: Option<Instant>,
    duration: Duration,
}

impl ThemeAnimator {
    pub fn new(initial: &Palette) -> Self {
        let c = ExpdColors::from_palette(initial);
        Self {
            from: c,
            target: c,
            current: c,
            started_at: None,
            duration: Duration::from_millis(THEME_TRANSITION_MS as u64),
        }
    }

    pub fn set_target(&mut self, palette: &Palette, reduce_motion: bool) {
        let next = ExpdColors::from_palette(palette);
        if next == self.target {
            return;
        }
        if reduce_motion {
            self.from = next;
            self.target = next;
            self.current = next;
            self.started_at = None;
        } else {
            self.from = self.current;
            self.target = next;
            self.started_at = Some(Instant::now());
        }
    }

    pub fn is_animating(&self) -> bool {
        self.started_at.is_some()
    }

    /// Advances interpolation; returns `true` if still animating.
    pub fn tick(&mut self, now: Instant) -> bool {
        let Some(t0) = self.started_at else {
            return false;
        };
        let elapsed = now.saturating_duration_since(t0).as_secs_f32();
        let dur = self.duration.as_secs_f32().max(0.001);
        let p = (elapsed / dur).clamp(0.0, 1.0);
        // Cubic ease-out
        let eased = 1.0 - (1.0 - p).powi(3);
        self.current = ExpdColors::lerp(self.from, self.target, eased);
        if p >= 1.0 {
            self.current = self.target;
            self.started_at = None;
            false
        } else {
            true
        }
    }

    pub fn theme(&self) -> ExpdTheme {
        ExpdTheme {
            colors: self.current,
            radii: Radii::default(),
            typo: Typography::default(),
        }
    }
}

pub fn with_alpha(mut c: Color, a: f32) -> Color {
    c.a = a.clamp(0.0, 1.0);
    c
}

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn parse_hex(hex: &str, fallback: (u8, u8, u8)) -> Color {
    let (r, g, b) = expd_core::util::parse_hex_rgb(hex).unwrap_or(fallback);
    Color::from_rgb8(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_animator_interpolates_and_settles() {
        let dark = Palette::load(true);
        let mut light = dark.clone();
        light.dark_mode = false;
        light.surface = "#f5faf8".into();

        let mut anim = ThemeAnimator::new(&dark);
        assert!(!anim.is_animating());
        anim.set_target(&light, false);
        assert!(anim.is_animating());

        let later = Instant::now() + Duration::from_millis(400);
        assert!(!anim.tick(later));
        assert!(!anim.is_animating());
        assert!(!anim.theme().colors.dark_mode);
    }
}
