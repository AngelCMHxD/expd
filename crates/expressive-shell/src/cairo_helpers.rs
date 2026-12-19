use gtk4::cairo;
use std::f64::consts::FRAC_PI_2;

/// Draw a standard rounded rectangle path on a Cairo context.
pub fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    if w <= 0.5 || h <= 0.5 {
        return;
    }
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

/// Draw an asymmetric rounded rectangle (different left vs. right corner radii),
/// matching `components/quicksettings/A17Slider.qml`.
pub fn asym_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r_left: f64, r_right: f64) {
    if w <= 1.0 || h <= 1.0 {
        return;
    }
    let rl = r_left.min(w * 0.5).min(h * 0.5).max(0.0);
    let rr = r_right.min(w * 0.5).min(h * 0.5).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - rr, y + rr, rr, -FRAC_PI_2, 0.0);
    cr.arc(x + w - rr, y + h - rr, rr, 0.0, FRAC_PI_2);
    cr.arc(x + rl, y + h - rl, rl, FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + rl, y + rl, rl, std::f64::consts::PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

/// Quantize a GPU `gsk::Transform::scale` factor onto a finite `0.025` grid (snapping to `1.0`
/// near rest).
///
/// GTK4's `GskGpuRenderer` (Vulkan/GL) caches rasterized glyph atlases & `cairo_scaled_font_t`
/// entries keyed by exact floating-point transform scale. Continuous spring floats create
/// thousands of unique keys over time, causing unbounded `[heap]` PSS growth (~100 KB per
/// animated popup/toast). Quantizing to a finite ~12-bucket grid keeps springs visually smooth
/// while capping glyph-cache memory permanently at ~2-3 MiB for the entire process lifetime.
#[inline]
pub fn quantize_gpu_scale(scale: f64, min: f64, max: f64) -> f32 {
    let clamped = scale.clamp(min, max);
    if (clamped - 1.0).abs() < 0.012 {
        1.0_f32
    } else {
        ((clamped * 40.0).round() / 40.0) as f32
    }
}
