use crate::config::ShellConfig;
use anyhow::{Context, Result};
use material_colors::blend::harmonize;
use material_colors::color::Rgb;
use material_colors::dynamic_color::DynamicScheme;
use material_colors::hct::Hct;
use material_colors::quantize::{Quantizer, QuantizerCelebi};
use material_colors::scheme::Scheme;
use material_colors::scheme::variant::{
    SchemeContent, SchemeExpressive, SchemeFidelity, SchemeFruitSalad, SchemeMonochrome,
    SchemeNeutral, SchemeRainbow, SchemeTonalSpot, SchemeVibrant,
};
use material_colors::score::Score;
use serde_json::{Map, Value, json};
use std::path::Path;

const FALLBACK_SOURCE: Rgb = Rgb {
    red: 0x80,
    green: 0xd5,
    blue: 0xc4,
};

fn to_hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue)
}

fn from_hex(hex: &str) -> Rgb {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        )
    {
        return Rgb::new(r, g, b);
    }
    FALLBACK_SOURCE
}

/// Shift HCT tone while preserving hue and chroma (for crisp bright/normal ANSI variants).
fn shift_tone(color: Rgb, delta: f64) -> Rgb {
    let hct = Hct::new(color);
    let next_tone = (hct.get_tone() + delta).clamp(8.0, 96.0);
    Rgb::from(Hct::from(hct.get_hue(), hct.get_chroma(), next_tone))
}

/// Harmonize a base ANSI hue toward `primary` using HCT hue rotation (Google Material / Noctalia style).
fn harmonize_ansi(base_hex: &str, primary: Rgb, tone_delta: f64) -> String {
    let h = harmonize(from_hex(base_hex), primary);
    to_hex(shift_tone(h, tone_delta))
}

/// Extract the dominant Material 3 seed color from an image or video wallpaper.
pub fn extract_source_color(path: &Path) -> Result<Rgb> {
    let decode_path = if crate::wallpaper::is_video_path(path) {
        crate::wallpaper::ensure_video_poster(path).with_context(|| {
            format!(
                "Failed to extract video poster frame from {}",
                path.display()
            )
        })?
    } else {
        path.to_path_buf()
    };
    let img = image::open(&decode_path)
        .with_context(|| format!("Failed to decode wallpaper {}", decode_path.display()))?;
    let thumb = img.thumbnail(128, 128).to_rgba8();
    let mut pixels = Vec::with_capacity((thumb.width() * thumb.height()) as usize);
    for px in thumb.pixels() {
        if px[3] >= 200 {
            pixels.push(Rgb::new(px[0], px[1], px[2]));
        }
    }
    if pixels.is_empty() {
        return Ok(FALLBACK_SOURCE);
    }
    let quantized = QuantizerCelebi::quantize(&pixels, 128);
    let ranked = Score::score(
        &quantized.color_to_count,
        Some(4),
        Some(FALLBACK_SOURCE),
        Some(true),
    );
    Ok(ranked.first().copied().unwrap_or(FALLBACK_SOURCE))
}

fn build_dynamic_scheme(source: Rgb, is_dark: bool, scheme_name: &str) -> DynamicScheme {
    let hct = Hct::new(source);
    let normalized = scheme_name
        .trim()
        .to_ascii_lowercase()
        .trim_start_matches("scheme-")
        .to_string();
    match normalized.as_str() {
        "tonal-spot" | "tonal_spot" => SchemeTonalSpot::new(hct, is_dark, Some(0.0)).scheme,
        "expressive" => SchemeExpressive::new(hct, is_dark, Some(0.0)).scheme,
        "fidelity" => SchemeFidelity::new(hct, is_dark, Some(0.0)).scheme,
        "content" => SchemeContent::new(hct, is_dark, Some(0.0)).scheme,
        "fruit-salad" | "fruit_salad" => SchemeFruitSalad::new(hct, is_dark, Some(0.0)).scheme,
        "monochrome" => SchemeMonochrome::new(hct, is_dark, Some(0.0)).scheme,
        "neutral" => SchemeNeutral::new(hct, is_dark, Some(0.0)).scheme,
        "rainbow" => SchemeRainbow::new(hct, is_dark, Some(0.0)).scheme,
        _ => SchemeVibrant::new(hct, is_dark, Some(0.0)).scheme,
    }
}

/// Build a full Noctalia-compatible color map (Material 3 roles + UI extras + ANSI 16 terminal colors).
fn build_mode_map(scheme: &Scheme, source: Rgb, is_dark: bool) -> Map<String, Value> {
    let mut m = Map::new();
    let mut ins = |k: &str, v: String| {
        m.insert(k.to_string(), Value::String(v));
    };

    // Standard Material 3 roles
    ins("source_color", to_hex(source));
    ins("primary", to_hex(scheme.primary));
    ins("on_primary", to_hex(scheme.on_primary));
    ins("primary_container", to_hex(scheme.primary_container));
    ins("on_primary_container", to_hex(scheme.on_primary_container));
    ins("inverse_primary", to_hex(scheme.inverse_primary));
    ins("primary_fixed", to_hex(scheme.primary_fixed));
    ins("primary_fixed_dim", to_hex(scheme.primary_fixed_dim));
    ins("on_primary_fixed", to_hex(scheme.on_primary_fixed));
    ins(
        "on_primary_fixed_variant",
        to_hex(scheme.on_primary_fixed_variant),
    );

    ins("secondary", to_hex(scheme.secondary));
    ins("on_secondary", to_hex(scheme.on_secondary));
    ins("secondary_container", to_hex(scheme.secondary_container));
    ins(
        "on_secondary_container",
        to_hex(scheme.on_secondary_container),
    );
    ins("secondary_fixed", to_hex(scheme.secondary_fixed));
    ins("secondary_fixed_dim", to_hex(scheme.secondary_fixed_dim));
    ins("on_secondary_fixed", to_hex(scheme.on_secondary_fixed));
    ins(
        "on_secondary_fixed_variant",
        to_hex(scheme.on_secondary_fixed_variant),
    );

    ins("tertiary", to_hex(scheme.tertiary));
    ins("on_tertiary", to_hex(scheme.on_tertiary));
    ins("tertiary_container", to_hex(scheme.tertiary_container));
    ins(
        "on_tertiary_container",
        to_hex(scheme.on_tertiary_container),
    );
    ins("tertiary_fixed", to_hex(scheme.tertiary_fixed));
    ins("tertiary_fixed_dim", to_hex(scheme.tertiary_fixed_dim));
    ins("on_tertiary_fixed", to_hex(scheme.on_tertiary_fixed));
    ins(
        "on_tertiary_fixed_variant",
        to_hex(scheme.on_tertiary_fixed_variant),
    );

    ins("error", to_hex(scheme.error));
    ins("on_error", to_hex(scheme.on_error));
    ins("error_container", to_hex(scheme.error_container));
    ins("on_error_container", to_hex(scheme.on_error_container));

    ins("background", to_hex(scheme.background));
    ins("on_background", to_hex(scheme.on_background));
    ins("surface", to_hex(scheme.surface));
    ins("surface_dim", to_hex(scheme.surface_dim));
    ins("surface_bright", to_hex(scheme.surface_bright));
    ins("surface_tint", to_hex(scheme.surface_tint));
    ins("surface_variant", to_hex(scheme.surface_variant));
    ins(
        "surface_container_lowest",
        to_hex(scheme.surface_container_lowest),
    );
    ins("surface_container_low", to_hex(scheme.surface_container_low));
    ins("surface_container", to_hex(scheme.surface_container));
    ins(
        "surface_container_high",
        to_hex(scheme.surface_container_high),
    );
    ins(
        "surface_container_highest",
        to_hex(scheme.surface_container_highest),
    );
    ins("on_surface", to_hex(scheme.on_surface));
    ins("on_surface_variant", to_hex(scheme.on_surface_variant));
    ins("outline", to_hex(scheme.outline));
    ins("outline_variant", to_hex(scheme.outline_variant));
    ins("inverse_surface", to_hex(scheme.inverse_surface));
    ins("inverse_on_surface", to_hex(scheme.inverse_on_surface));
    ins("shadow", to_hex(scheme.shadow));
    ins("scrim", to_hex(scheme.scrim));

    // Noctalia UI aliases
    ins("hover", to_hex(scheme.tertiary));
    ins("on_hover", to_hex(scheme.on_tertiary));
    ins(
        "live_pill",
        if is_dark { "#4cd964" } else { "#5be078" }.to_string(),
    );
    ins("on_live_pill", "#002108".to_string());

    // Noctalia-compatible terminal colors
    ins(
        "terminal_background",
        to_hex(scheme.surface_container_lowest),
    );
    ins("terminal_foreground", to_hex(scheme.on_surface));
    ins("terminal_cursor", to_hex(scheme.primary));
    ins("terminal_cursor_text", to_hex(scheme.on_primary));
    ins(
        "terminal_selection_background",
        to_hex(scheme.primary_container),
    );
    ins(
        "terminal_selection_foreground",
        to_hex(scheme.on_primary_container),
    );
    ins("terminal_selection_bg", to_hex(scheme.primary_container));
    ins(
        "terminal_selection_fg",
        to_hex(scheme.on_primary_container),
    );

    // HCT-harmonized ANSI 16 palette (perceptually distinct hues rotated gently toward primary)
    let p = scheme.primary;
    if is_dark {
        ins(
            "terminal_normal_black",
            to_hex(scheme.surface_container_lowest),
        );
        ins("terminal_bright_black", to_hex(scheme.outline));
        ins("terminal_normal_red", harmonize_ansi("#e06c75", p, -2.0));
        ins("terminal_bright_red", harmonize_ansi("#f28b82", p, 8.0));
        ins("terminal_normal_green", harmonize_ansi("#8bd589", p, 0.0));
        ins("terminal_bright_green", harmonize_ansi("#a8e6a3", p, 7.0));
        ins("terminal_normal_yellow", harmonize_ansi("#e5c07b", p, 0.0));
        ins("terminal_bright_yellow", harmonize_ansi("#f2d699", p, 7.0));
        ins("terminal_normal_blue", harmonize_ansi("#7aa2f7", p, -2.0));
        ins("terminal_bright_blue", harmonize_ansi("#9ec0ff", p, 7.0));
        ins("terminal_normal_magenta", harmonize_ansi("#c792ea", p, 0.0));
        ins("terminal_bright_magenta", harmonize_ansi("#deb3f7", p, 7.0));
        ins("terminal_normal_cyan", harmonize_ansi("#7fd4c8", p, 0.0));
        ins("terminal_bright_cyan", harmonize_ansi("#a1e5db", p, 7.0));
        ins("terminal_normal_white", to_hex(scheme.on_surface_variant));
        ins("terminal_bright_white", to_hex(scheme.on_surface));
    } else {
        ins("terminal_normal_black", to_hex(scheme.on_surface));
        ins("terminal_bright_black", to_hex(scheme.outline));
        ins("terminal_normal_red", harmonize_ansi("#c0392b", p, -4.0));
        ins("terminal_bright_red", harmonize_ansi("#d94c3d", p, -8.0));
        ins("terminal_normal_green", harmonize_ansi("#2e7d32", p, -2.0));
        ins("terminal_bright_green", harmonize_ansi("#3d8f40", p, -6.0));
        ins("terminal_normal_yellow", harmonize_ansi("#9e6b00", p, -2.0));
        ins("terminal_bright_yellow", harmonize_ansi("#b57d0a", p, -6.0));
        ins("terminal_normal_blue", harmonize_ansi("#2563eb", p, -4.0));
        ins("terminal_bright_blue", harmonize_ansi("#3b82f6", p, -8.0));
        ins("terminal_normal_magenta", harmonize_ansi("#8e44ad", p, -2.0));
        ins("terminal_bright_magenta", harmonize_ansi("#a359c2", p, -6.0));
        ins("terminal_normal_cyan", harmonize_ansi("#0f766e", p, -2.0));
        ins("terminal_bright_cyan", harmonize_ansi("#1f8a82", p, -6.0));
        ins(
            "terminal_normal_white",
            to_hex(scheme.surface_container_high),
        );
        ins("terminal_bright_white", to_hex(scheme.surface));
    }

    m
}

/// Generate Material 3 Expressive + Noctalia-compatible terminal colors natively in Rust
/// and atomically write `~/.config/expd/colors.json` (zero `matugen` dependency).
pub fn generate_colors_from_wallpaper(
    wallpaper_path: &str,
    dark_mode: bool,
    scheme_name: &str,
) -> Result<()> {
    let source = extract_source_color(Path::new(wallpaper_path))?;
    let dark_scheme = Scheme::from(build_dynamic_scheme(source, true, scheme_name));
    let light_scheme = Scheme::from(build_dynamic_scheme(source, false, scheme_name));

    let normalized_scheme = if scheme_name.starts_with("scheme-") {
        scheme_name.to_string()
    } else {
        format!("scheme-{}", scheme_name)
    };

    let payload = json!({
        "wallpaper": wallpaper_path,
        "scheme": normalized_scheme,
        "mode": if dark_mode { "dark" } else { "light" },
        "dark": build_mode_map(&dark_scheme, source, true),
        "light": build_mode_map(&light_scheme, source, false),
    });

    let colors_path = ShellConfig::colors_path();
    if let Some(parent) = colors_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = colors_path.with_extension("json.tmp");
    let json_bytes = serde_json::to_vec_pretty(&payload)?;
    std::fs::write(&tmp, json_bytes)?;
    std::fs::rename(&tmp, &colors_path)?;
    tracing::info!(
        "palette_gen: generated native M3 + terminal colors for {} ({normalized_scheme})",
        wallpaper_path
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_complete_noctalia_compatible_map() {
        let src = Rgb::new(0x52, 0x94, 0xe2);
        let dark = Scheme::from(build_dynamic_scheme(src, true, "scheme-vibrant"));
        let map = build_mode_map(&dark, src, true);
        for required in [
            "source_color",
            "primary",
            "on_primary",
            "surface_container_lowest",
            "terminal_background",
            "terminal_foreground",
            "terminal_cursor",
            "terminal_cursor_text",
            "terminal_selection_background",
            "terminal_selection_foreground",
            "terminal_normal_black",
            "terminal_normal_red",
            "terminal_normal_green",
            "terminal_normal_yellow",
            "terminal_normal_blue",
            "terminal_normal_magenta",
            "terminal_normal_cyan",
            "terminal_normal_white",
            "terminal_bright_black",
            "terminal_bright_red",
            "terminal_bright_green",
            "terminal_bright_yellow",
            "terminal_bright_blue",
            "terminal_bright_magenta",
            "terminal_bright_cyan",
            "terminal_bright_white",
            "hover",
            "on_hover",
            "live_pill",
            "on_live_pill",
        ] {
            let val = map.get(required).and_then(|v| v.as_str()).unwrap_or("");
            assert!(val.starts_with('#') && val.len() == 7, "bad {required}: {val}");
        }
    }
}
