use crate::cairo_helpers;
use expressive_core::theme::Rgb;
use gtk4::cairo;
use std::f64::consts::PI;

/// Shared vector icon set rendered in a normalized `[-8, +8]` coordinate space
/// (optical ink span `~12px` inside `16px`) using the shell's rounded-stroke +
/// soft-inner-fill visual language.
#[derive(Debug, Clone, PartialEq)]
pub enum VectorIcon {
    Wifi {
        enabled: bool,
        connected: bool,
        strength: u8,
    },
    Ethernet,
    Bluetooth {
        powered: bool,
        connected: bool,
    },
    Volume {
        volume: f64,
        muted: bool,
    },
    Mic {
        muted: bool,
    },
    Bell {
        dnd: bool,
        unread: bool,
    },
    Brightness,
    Moon,
    ThemeSwitch {
        dark: bool,
    },
    PowerProfile {
        /// `"performance"`, `"power-saver"`, or `"balanced"`
        mode: String,
    },
    Visualizer,
    Settings,
    Wallpaper,
    Customize,
    SysMon,
    Lock,
    Power,
    ArrowLeft,
    Refresh,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    Close,
    Search,
    Bolt,
    Calculator,
    Terminal,
    Globe,
    Grid,
    List,
    Shuffle,
    Check,
    Apps,
    Play,
    Pause,
}

/// Draw a [`VectorIcon`] centered at `(cx, cy)` scaled to `size` logical pixels
/// (`size = 16.0` is 1:1 with the normalized `16×16` design grid).
pub fn draw_icon(
    cr: &cairo::Context,
    icon: &VectorIcon,
    cx: f64,
    cy: f64,
    size: f64,
    fg: Rgb,
    accent: Rgb,
    alpha: f64,
) {
    let _ = cr.save();
    cr.translate(cx, cy);
    let sc = size / 16.0;
    cr.scale(sc, sc);
    match icon {
        VectorIcon::Wifi {
            enabled,
            connected,
            strength,
        } => draw_wifi_centered(cr, fg, *enabled, *connected, *strength, alpha),
        VectorIcon::Ethernet => draw_ethernet_centered(cr, fg, accent, alpha),
        VectorIcon::Bluetooth { powered, connected } => {
            draw_bluetooth_centered(cr, fg, accent, *powered, if *connected { 1.0 } else { 0.0 }, alpha)
        }
        VectorIcon::Volume { volume, muted } => {
            draw_volume_centered(cr, fg, fg, *volume, *muted, alpha)
        }
        VectorIcon::Mic { muted } => draw_mic_centered(cr, fg, *muted, alpha),
        VectorIcon::Bell { dnd, unread } => draw_bell_centered(cr, fg, accent, *dnd, *unread, alpha),
        VectorIcon::Brightness => draw_brightness_centered(cr, fg, alpha),
        VectorIcon::Moon => draw_moon_centered(cr, fg, alpha),
        VectorIcon::ThemeSwitch { dark } => {
            if *dark {
                draw_moon_centered(cr, fg, alpha);
            } else {
                draw_brightness_centered(cr, fg, alpha);
            }
        }
        VectorIcon::PowerProfile { mode } => draw_power_profile_centered(cr, fg, mode, alpha),
        VectorIcon::Visualizer => draw_visualizer_centered(cr, fg, alpha),
        VectorIcon::Settings => draw_settings_centered(cr, fg, alpha),
        VectorIcon::Wallpaper => draw_wallpaper_centered(cr, fg, alpha),
        VectorIcon::Customize => draw_customize_centered(cr, fg, alpha),
        VectorIcon::SysMon => draw_sysmon_centered(cr, fg, alpha),
        VectorIcon::Lock => draw_lock_centered(cr, fg, alpha),
        VectorIcon::Power => draw_power_centered(cr, fg, alpha),
        VectorIcon::ArrowLeft => draw_arrow_left_centered(cr, fg, alpha),
        VectorIcon::Refresh => draw_refresh_centered(cr, fg, alpha),
        VectorIcon::ChevronRight => draw_chevron_right_centered(cr, fg, alpha),
        VectorIcon::ChevronDown => draw_chevron_down_centered(cr, fg, alpha),
        VectorIcon::ChevronUp => draw_chevron_up_centered(cr, fg, alpha),
        VectorIcon::Close => draw_close_centered(cr, fg, alpha),
        VectorIcon::Search => draw_search_centered(cr, fg, alpha),
        VectorIcon::Bolt => draw_bolt_centered(cr, fg, alpha),
        VectorIcon::Calculator => draw_calc_centered(cr, fg, alpha),
        VectorIcon::Terminal => draw_terminal_centered(cr, fg, alpha),
        VectorIcon::Globe => draw_globe_centered(cr, fg, alpha),
        VectorIcon::Grid => draw_grid_centered(cr, fg, alpha),
        VectorIcon::List => draw_list_centered(cr, fg, alpha),
        VectorIcon::Shuffle => draw_shuffle_centered(cr, fg, alpha),
        VectorIcon::Check => draw_check_centered(cr, fg, alpha),
        VectorIcon::Apps => draw_apps_centered(cr, fg, alpha),
        VectorIcon::Play => draw_play_centered(cr, fg, alpha),
        VectorIcon::Pause => draw_pause_centered(cr, fg, alpha),
    }
    let _ = cr.restore();
}

pub fn mix_rgb(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    Rgb {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
    }
}

/// Crisp concentric round-cap Wi-Fi icon centered at `(0, 0)`.
pub fn draw_wifi_centered(
    cr: &cairo::Context,
    fg: Rgb,
    enabled: bool,
    connected: bool,
    strength: u8,
    alpha: f64,
) {
    let dot_y = 4.35;
    let start_ang = -PI * 0.745;
    let end_ang = -PI * 0.255;

    let paint_arcs = |cr: &cairo::Context, a_mul: f64| {
        cr.set_line_cap(cairo::LineCap::Round);
        cr.set_line_width(1.48);

        let level = if !enabled || !connected {
            0u8
        } else if strength >= 70 {
            3
        } else if strength >= 35 {
            2
        } else {
            1
        };

        let radii = [3.75_f64, 6.55, 9.35];
        for (idx, r) in radii.iter().enumerate() {
            let lit = enabled && connected && level >= (idx as u8 + 1);
            let a = if lit { 0.92 } else { 0.28 } * a_mul * alpha;
            cr.set_source_rgba(fg.r, fg.g, fg.b, a);
            cr.new_sub_path();
            cr.arc(0.0, dot_y, *r, start_ang, end_ang);
            let _ = cr.stroke();
        }

        let dot_a = if enabled && connected { 0.96 } else { 0.34 } * a_mul * alpha;
        cr.set_source_rgba(fg.r, fg.g, fg.b, dot_a);
        cr.new_sub_path();
        cr.arc(0.0, dot_y, 1.25, 0.0, 2.0 * PI);
        let _ = cr.fill();
    };

    if enabled {
        paint_arcs(cr, 1.0);
    } else {
        cr.push_group();
        paint_arcs(cr, 0.92);

        cr.set_operator(cairo::Operator::Clear);
        cr.set_line_cap(cairo::LineCap::Round);
        cr.set_line_width(3.0);
        cr.move_to(-5.4, -4.7);
        cr.line_to(5.4, 4.9);
        let _ = cr.stroke();

        cr.set_operator(cairo::Operator::Over);
        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.88 * alpha);
        cr.set_line_width(1.42);
        cr.move_to(-5.4, -4.7);
        cr.line_to(5.4, 4.9);
        let _ = cr.stroke();

        let _ = cr.pop_group_to_source();
        let _ = cr.paint();
    }
}

/// Crisp rounded-rect Ethernet topology icon centered at `(0, 0)`.
pub fn draw_ethernet_centered(cr: &cairo::Context, fg: Rgb, accent: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.3);

    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.86 * alpha);
    cr.move_to(0.0, -1.5);
    cr.line_to(0.0, 0.6);
    cr.move_to(-3.6, 0.6);
    cr.line_to(3.6, 0.6);
    cr.move_to(-3.6, 0.6);
    cr.line_to(-3.6, 2.1);
    cr.move_to(3.6, 0.6);
    cr.line_to(3.6, 2.1);
    let _ = cr.stroke();

    let boxes = [
        (-2.4, -5.3, 4.8, 3.7),
        (-5.7, 2.0, 4.2, 3.4),
        (1.5, 2.0, 4.2, 3.4),
    ];
    for (bx, by, bw, bh) in boxes {
        cr.set_source_rgba(accent.r, accent.g, accent.b, 0.42 * alpha);
        cairo_helpers::rounded_rect(cr, bx + 0.5, by + 0.5, bw - 1.0, bh - 1.0, 0.9);
        let _ = cr.fill();

        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.90 * alpha);
        cairo_helpers::rounded_rect(cr, bx, by, bw, bh, 1.2);
        let _ = cr.stroke();
    }
}

/// Smooth rounded-stroke Bluetooth icon with subtle lobe fill, optional accent dots,
/// and cutout slash when powered off. Centered at `(0, 0)`.
pub fn draw_bluetooth_centered(
    cr: &cairo::Context,
    fg: Rgb,
    accent: Rgb,
    powered: bool,
    conn_t: f64,
    alpha: f64,
) {
    let top_y = -5.1;
    let bot_y = 5.1;
    let lobe_x = 3.5;
    let lobe_y = 2.45;
    let tail_x = -3.2;

    let paint_rune = |cr: &cairo::Context, a_mul: f64| {
        let fill_col = mix_rgb(fg, accent, conn_t);
        let fill_a = (0.14 + 0.34 * conn_t) * a_mul * alpha;
        cr.set_source_rgba(fill_col.r, fill_col.g, fill_col.b, fill_a);
        cr.move_to(0.0, top_y);
        cr.line_to(lobe_x, -lobe_y);
        cr.line_to(0.0, 0.0);
        cr.close_path();
        let _ = cr.fill();

        cr.move_to(0.0, 0.0);
        cr.line_to(lobe_x, lobe_y);
        cr.line_to(0.0, bot_y);
        cr.close_path();
        let _ = cr.fill();

        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.90 * a_mul * alpha);
        cr.set_line_width(1.38);
        cr.set_line_cap(cairo::LineCap::Round);
        cr.set_line_join(cairo::LineJoin::Round);
        cr.move_to(tail_x, -lobe_y);
        cr.line_to(lobe_x, lobe_y);
        cr.line_to(0.0, bot_y);
        cr.line_to(0.0, top_y);
        cr.line_to(lobe_x, -lobe_y);
        cr.line_to(tail_x, lobe_y);
        let _ = cr.stroke();

        if powered && conn_t > 0.02 {
            let dot_r = 1.1 * conn_t;
            cr.set_source_rgba(accent.r, accent.g, accent.b, 0.94 * conn_t * a_mul * alpha);
            cr.new_sub_path();
            cr.arc(-5.3, 0.0, dot_r, 0.0, 2.0 * PI);
            let _ = cr.fill();
            cr.new_sub_path();
            cr.arc(5.6, 0.0, dot_r, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    };

    if powered {
        paint_rune(cr, 1.0);
    } else {
        cr.push_group();
        paint_rune(cr, 0.55);

        cr.set_operator(cairo::Operator::Clear);
        cr.set_line_cap(cairo::LineCap::Round);
        cr.set_line_width(2.9);
        cr.move_to(-4.8, -4.7);
        cr.line_to(4.8, 4.7);
        let _ = cr.stroke();

        cr.set_operator(cairo::Operator::Over);
        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.88 * alpha);
        cr.set_line_width(1.38);
        cr.move_to(-4.8, -4.7);
        cr.line_to(4.8, 4.7);
        let _ = cr.stroke();

        let _ = cr.pop_group_to_source();
        let _ = cr.paint();
    }
}

/// Crisp rounded speaker + concentric sound arcs (or muted cross) centered at `(0, 0)`.
pub fn draw_volume_centered(
    cr: &cairo::Context,
    fg: Rgb,
    err: Rgb,
    volume: f64,
    muted: bool,
    alpha: f64,
) {
    let x0 = -7.0;
    let is_muted = muted || volume <= 0.005;
    let body_col = if is_muted { err } else { fg };

    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.35);

    let trace_speaker = |cr: &cairo::Context| {
        cr.move_to(x0 + 1.1, -2.1);
        cr.line_to(x0 + 3.4, -2.1);
        cr.line_to(x0 + 6.7, -4.75);
        cr.line_to(x0 + 6.7, 4.75);
        cr.line_to(x0 + 3.4, 2.1);
        cr.line_to(x0 + 1.1, 2.1);
        cr.close_path();
    };

    trace_speaker(cr);
    cr.set_source_rgba(body_col.r, body_col.g, body_col.b, 0.24 * alpha);
    let _ = cr.fill();

    trace_speaker(cr);
    cr.set_source_rgba(body_col.r, body_col.g, body_col.b, 0.92 * alpha);
    let _ = cr.stroke();

    if is_muted {
        cr.set_source_rgba(err.r, err.g, err.b, 0.94 * alpha);
        cr.set_line_width(1.42);
        cr.move_to(x0 + 9.4, -2.1);
        cr.line_to(x0 + 13.2, 2.1);
        cr.move_to(x0 + 13.2, -2.1);
        cr.line_to(x0 + 9.4, 2.1);
        let _ = cr.stroke();
    } else {
        let origin_x = x0 + 7.2;
        cr.set_line_width(1.42);

        let arc1_a = if volume > 0.005 { 0.92 } else { 0.25 } * alpha;
        cr.set_source_rgba(fg.r, fg.g, fg.b, arc1_a);
        cr.new_sub_path();
        cr.arc(origin_x, 0.0, 2.85, -0.72, 0.72);
        let _ = cr.stroke();

        let arc2_a = if volume >= 0.45 { 0.92 } else { 0.25 } * alpha;
        cr.set_source_rgba(fg.r, fg.g, fg.b, arc2_a);
        cr.new_sub_path();
        cr.arc(origin_x, 0.0, 5.45, -0.78, 0.78);
        let _ = cr.stroke();
    }
}

/// Crisp rounded microphone icon (with cutout diagonal slash when muted) centered at `(0, 0)`.
pub fn draw_mic_centered(cr: &cairo::Context, fg: Rgb, muted: bool, alpha: f64) {
    let paint_mic = |cr: &cairo::Context, a_mul: f64| {
        cr.set_line_cap(cairo::LineCap::Round);
        cr.set_line_join(cairo::LineJoin::Round);
        cr.set_line_width(1.32);

        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.24 * a_mul * alpha);
        cairo_helpers::rounded_rect(cr, -1.9, -5.2, 3.8, 6.1, 1.9);
        let _ = cr.fill();

        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * a_mul * alpha);
        cairo_helpers::rounded_rect(cr, -1.9, -5.2, 3.8, 6.1, 1.9);
        let _ = cr.stroke();

        cr.new_sub_path();
        cr.arc(0.0, -1.0, 3.7, 0.0, PI);
        let _ = cr.stroke();
        cr.move_to(0.0, 2.7);
        cr.line_to(0.0, 4.9);
        cr.move_to(-2.1, 4.9);
        cr.line_to(2.1, 4.9);
        let _ = cr.stroke();
    };

    if !muted {
        paint_mic(cr, 1.0);
    } else {
        cr.push_group();
        paint_mic(cr, 0.72);

        cr.set_operator(cairo::Operator::Clear);
        cr.set_line_cap(cairo::LineCap::Round);
        cr.set_line_width(2.8);
        cr.move_to(-4.6, -4.5);
        cr.line_to(4.6, 4.5);
        let _ = cr.stroke();

        cr.set_operator(cairo::Operator::Over);
        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.95 * alpha);
        cr.set_line_width(1.38);
        cr.move_to(-4.6, -4.5);
        cr.line_to(4.6, 4.5);
        let _ = cr.stroke();

        let _ = cr.pop_group_to_source();
        let _ = cr.paint();
    }
}

/// Crisp rounded notification bell (matching TopBar bell pill) centered at `(0, 0)`.
pub fn draw_bell_centered(
    cr: &cairo::Context,
    fg: Rgb,
    accent: Rgb,
    dnd: bool,
    unread: bool,
    alpha: f64,
) {
    let bell_alpha = if dnd { 0.56 } else { 0.92 } * alpha;

    cr.push_group();
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);

    let trace_bell = |cr: &cairo::Context| {
        cr.new_sub_path();
        cr.arc(0.0, -1.35, 3.65, PI, 0.0);
        cr.curve_to(3.65, 1.0, 4.35, 2.05, 5.15, 2.95);
        cr.line_to(-5.15, 2.95);
        cr.curve_to(-4.35, 2.05, -3.65, 1.0, -3.65, -1.35);
        cr.close_path();
    };

    trace_bell(cr);
    cr.set_source_rgba(fg.r, fg.g, fg.b, (if dnd { 0.14 } else { 0.24 }) * alpha);
    let _ = cr.fill();

    trace_bell(cr);
    cr.set_source_rgba(fg.r, fg.g, fg.b, bell_alpha);
    cr.set_line_width(1.32);
    let _ = cr.stroke();

    cr.set_source_rgba(fg.r, fg.g, fg.b, bell_alpha);
    cr.new_sub_path();
    cr.arc(0.0, -5.35, 0.85, 0.0, 2.0 * PI);
    let _ = cr.fill();

    cr.set_line_width(1.32);
    cr.new_sub_path();
    cr.arc(0.0, 3.35, 1.45, 0.15, PI - 0.15);
    let _ = cr.stroke();

    if dnd {
        cr.set_operator(cairo::Operator::Clear);
        cr.set_line_width(2.8);
        cr.move_to(-5.2, -4.9);
        cr.line_to(5.2, 4.9);
        let _ = cr.stroke();

        cr.set_operator(cairo::Operator::Over);
        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.90 * alpha);
        cr.set_line_width(1.38);
        cr.move_to(-5.2, -4.9);
        cr.line_to(5.2, 4.9);
        let _ = cr.stroke();
    } else if unread {
        let dx = 4.3;
        let dy = -4.3;
        cr.set_operator(cairo::Operator::Clear);
        cr.new_sub_path();
        cr.arc(dx, dy, 3.1, 0.0, 2.0 * PI);
        let _ = cr.fill();

        cr.set_operator(cairo::Operator::Over);
        cr.set_source_rgba(accent.r, accent.g, accent.b, 0.98 * alpha);
        cr.new_sub_path();
        cr.arc(dx, dy, 2.2, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }

    let _ = cr.pop_group_to_source();
    let _ = cr.paint();
}

/// Crisp rounded sun icon for Brightness / Light theme.
fn draw_brightness_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(1.35);

    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.24 * alpha);
    cr.new_sub_path();
    cr.arc(0.0, 0.0, 2.85, 0.0, 2.0 * PI);
    let _ = cr.fill();

    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
    cr.new_sub_path();
    cr.arc(0.0, 0.0, 2.85, 0.0, 2.0 * PI);
    let _ = cr.stroke();

    for i in 0..8 {
        let ang = (i as f64) * (PI / 4.0);
        let (s, c) = ang.sin_cos();
        cr.move_to(c * 4.75, s * 4.75);
        cr.line_to(c * 5.75, s * 5.75);
    }
    let _ = cr.stroke();
}

/// Crisp rounded crescent moon icon for Dark theme.
fn draw_moon_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.35);

    // Exact circle-circle intersection for a symmetrical crescent cupped toward upper-right:
    let (c1x, c1y, r1) = (-0.25_f64, 0.25_f64, 5.15_f64);
    let (c2x, c2y, r2) = (2.25_f64, -1.50_f64, 4.65_f64);

    let dx = c2x - c1x;
    let dy = c2y - c1y;
    let d = dx.hypot(dy);
    let phi = dy.atan2(dx);
    let a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
    let h = (r1 * r1 - a * a).max(0.0).sqrt();
    let alpha1 = h.atan2(a);

    // Exact horn intersections on C1: lower-right (theta1) and upper (theta2)
    let theta1 = phi + alpha1;
    let theta2 = phi - alpha1;
    let (h1x, h1y) = (c1x + r1 * theta1.cos(), c1y + r1 * theta1.sin());
    let (h2x, h2y) = (c1x + r1 * theta2.cos(), c1y + r1 * theta2.sin());

    // Exact same horn angles as seen from cutout circle C2
    let psi1 = (h1y - c2y).atan2(h1x - c2x);
    let psi2 = (h2y - c2y).atan2(h2x - c2x);

    let trace_moon = |cr: &cairo::Context| {
        cr.new_sub_path();
        // Outer belly: CW from lower-right horn through South/West to upper horn
        cr.arc(c1x, c1y, r1, theta1, theta2 + 2.0 * PI);
        // Inner cutout: CCW from upper horn inward back to lower-right horn
        cr.arc_negative(c2x, c2y, r2, psi2, psi1);
        cr.close_path();
    };

    trace_moon(cr);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.24 * alpha);
    let _ = cr.fill();

    trace_moon(cr);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
    let _ = cr.stroke();

    // Small 4-point sparkle tucked cleanly inside the upper-right hollow
    let (sx, sy) = (2.75, -2.35);
    let outer = 1.55;
    let inner = 0.42;
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.90 * alpha);
    cr.new_sub_path();
    cr.move_to(sx, sy - outer);
    cr.line_to(sx + inner, sy - inner);
    cr.line_to(sx + outer, sy);
    cr.line_to(sx + inner, sy + inner);
    cr.line_to(sx, sy + outer);
    cr.line_to(sx - inner, sy + inner);
    cr.line_to(sx - outer, sy);
    cr.line_to(sx - inner, sy - inner);
    cr.close_path();
    let _ = cr.fill();
}

/// Power profile icon: gauge (balanced), bolt (performance), leaf (power-saver).
fn draw_power_profile_centered(cr: &cairo::Context, fg: Rgb, mode: &str, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.35);

    match mode {
        "performance" => {
            let trace_bolt = |cr: &cairo::Context| {
                cr.move_to(1.2, -5.5);
                cr.line_to(-4.0, 0.8);
                cr.line_to(-0.2, 0.8);
                cr.line_to(-1.2, 5.5);
                cr.line_to(4.0, -0.8);
                cr.line_to(0.2, -0.8);
                cr.close_path();
            };
            trace_bolt(cr);
            cr.set_source_rgba(fg.r, fg.g, fg.b, 0.26 * alpha);
            let _ = cr.fill();
            trace_bolt(cr);
            cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
            let _ = cr.stroke();
        }
        "power-saver" => {
            let trace_leaf = |cr: &cairo::Context| {
                cr.move_to(-4.2, 4.4);
                cr.curve_to(-5.2, -1.5, -1.0, -5.2, 4.8, -4.8);
                cr.curve_to(5.0, 1.0, 1.2, 5.0, -4.2, 4.4);
                cr.close_path();
            };
            trace_leaf(cr);
            cr.set_source_rgba(fg.r, fg.g, fg.b, 0.24 * alpha);
            let _ = cr.fill();
            trace_leaf(cr);
            cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
            let _ = cr.stroke();
            cr.move_to(-4.6, 4.8);
            cr.line_to(1.6, -1.4);
            let _ = cr.stroke();
        }
        _ => {
            // Balanced speedometer gauge
            cr.set_source_rgba(fg.r, fg.g, fg.b, 0.90 * alpha);
            cr.new_sub_path();
            cr.arc(0.0, 1.6, 5.2, PI * 0.88, PI * 2.12);
            let _ = cr.stroke();

            cr.move_to(0.0, 1.6);
            cr.line_to(2.3, -2.0);
            let _ = cr.stroke();

            cr.new_sub_path();
            cr.arc(0.0, 1.6, 1.15, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    }
}

/// 4 crisp rounded equalizer bars matching the TopBar FFT visualizer.
fn draw_visualizer_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(1.75);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);

    let bars = [(-4.2, 2.2), (-1.4, 5.0), (1.4, 3.6), (4.2, 2.8)];
    for (bx, half_h) in bars {
        cr.move_to(bx, -half_h);
        cr.line_to(bx, half_h);
    }
    let _ = cr.stroke();
}

/// Rounded 6-tooth settings gear with soft inner ring.
fn draw_settings_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.35);

    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.22 * alpha);
    cr.new_sub_path();
    cr.arc(0.0, 0.0, 4.1, 0.0, 2.0 * PI);
    let _ = cr.fill();

    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
    cr.new_sub_path();
    cr.arc(0.0, 0.0, 3.9, 0.0, 2.0 * PI);
    let _ = cr.stroke();

    cr.new_sub_path();
    cr.arc(0.0, 0.0, 1.6, 0.0, 2.0 * PI);
    let _ = cr.stroke();

    for i in 0..6 {
        let ang = (i as f64) * (PI / 3.0);
        let (s, c) = ang.sin_cos();
        cr.move_to(c * 4.3, s * 4.3);
        cr.line_to(c * 5.5, s * 5.5);
    }
    let _ = cr.stroke();
}

/// Rounded frame with mountain + sun for Wallpapers.
fn draw_wallpaper_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.32);

    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.16 * alpha);
    cairo_helpers::rounded_rect(cr, -5.5, -4.7, 11.0, 9.4, 2.2);
    let _ = cr.fill();

    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.90 * alpha);
    cairo_helpers::rounded_rect(cr, -5.5, -4.7, 11.0, 9.4, 2.2);
    let _ = cr.stroke();

    cr.move_to(-4.3, 3.4);
    cr.line_to(-1.4, -0.3);
    cr.line_to(1.0, 2.2);
    cr.line_to(2.8, 0.6);
    cr.line_to(4.6, 3.4);
    let _ = cr.stroke();

    cr.new_sub_path();
    cr.arc(2.5, -2.0, 0.95, 0.0, 2.0 * PI);
    let _ = cr.fill();
}

/// Expressive 2x2 rounded tile grid for Customize.
fn draw_customize_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_width(1.28);
    let rects = [
        (-5.2, -5.0, 4.3, 5.2, 1.3),
        (0.9, -5.0, 4.3, 3.4, 1.3),
        (-5.2, 1.6, 4.3, 3.4, 1.3),
        (0.9, -0.2, 4.3, 5.2, 1.3),
    ];
    for (x, y, w, h, r) in rects {
        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.22 * alpha);
        cairo_helpers::rounded_rect(cr, x, y, w, h, r);
        let _ = cr.fill();
        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.90 * alpha);
        cairo_helpers::rounded_rect(cr, x, y, w, h, r);
        let _ = cr.stroke();
    }
}

/// Rounded CPU chip with pins for System Monitor.
fn draw_sysmon_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(1.28);

    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.22 * alpha);
    cairo_helpers::rounded_rect(cr, -3.5, -3.5, 7.0, 7.0, 1.6);
    let _ = cr.fill();

    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.90 * alpha);
    cairo_helpers::rounded_rect(cr, -3.5, -3.5, 7.0, 7.0, 1.6);
    let _ = cr.stroke();

    // Inner core square
    cairo_helpers::rounded_rect(cr, -1.3, -1.3, 2.6, 2.6, 0.6);
    let _ = cr.fill();

    // Pins on all 4 sides
    for offset in [-1.5_f64, 1.5] {
        cr.move_to(offset, -5.4);
        cr.line_to(offset, -3.9);
        cr.move_to(offset, 3.9);
        cr.line_to(offset, 5.4);
        cr.move_to(-5.4, offset);
        cr.line_to(-3.9, offset);
        cr.move_to(3.9, offset);
        cr.line_to(5.4, offset);
    }
    let _ = cr.stroke();
}

/// Rounded padlock for Lock screen.
fn draw_lock_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.32);

    // Shackle
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.90 * alpha);
    cr.new_sub_path();
    cr.arc(0.0, -2.5, 2.6, PI, 0.0);
    cr.move_to(-2.6, -2.5);
    cr.line_to(-2.6, -0.7);
    cr.move_to(2.6, -2.5);
    cr.line_to(2.6, -0.7);
    let _ = cr.stroke();

    // Body
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.24 * alpha);
    cairo_helpers::rounded_rect(cr, -4.3, -0.7, 8.6, 6.1, 2.0);
    let _ = cr.fill();
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
    cairo_helpers::rounded_rect(cr, -4.3, -0.7, 8.6, 6.1, 2.0);
    let _ = cr.stroke();

    // Keyhole dot
    cr.new_sub_path();
    cr.arc(0.0, 2.3, 0.95, 0.0, 2.0 * PI);
    let _ = cr.fill();
}

/// Open power ring + vertical top stem.
fn draw_power_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(1.42);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);

    cr.new_sub_path();
    cr.arc(0.0, 0.5, 4.7, -PI * 0.26, PI * 1.26);
    let _ = cr.stroke();

    cr.move_to(0.0, -5.3);
    cr.line_to(0.0, -0.4);
    let _ = cr.stroke();
}

/// Clean round-cap left arrow.
fn draw_arrow_left_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.5);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);

    cr.move_to(4.6, 0.0);
    cr.line_to(-4.4, 0.0);
    cr.move_to(-0.6, -3.9);
    cr.line_to(-4.5, 0.0);
    cr.line_to(-0.6, 3.9);
    let _ = cr.stroke();
}

/// Clean circular refresh arrow.
fn draw_refresh_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.42);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);

    let r = 4.6;
    let end_ang = -PI * 0.22;
    cr.new_sub_path();
    cr.arc(0.0, 0.0, r, PI * 0.22, end_ang + 2.0 * PI);
    let _ = cr.stroke();

    let (tx, ty) = (r * end_ang.cos(), r * end_ang.sin());
    cr.move_to(tx + 0.1, ty - 2.6);
    cr.line_to(tx, ty);
    cr.line_to(tx - 2.6, ty + 0.1);
    let _ = cr.stroke();
}

/// Subtle rounded right chevron.
fn draw_chevron_right_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.55);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.85 * alpha);

    cr.move_to(-2.0, -4.0);
    cr.line_to(2.2, 0.0);
    cr.line_to(-2.0, 4.0);
    let _ = cr.stroke();
}

/// Subtle rounded down chevron.
fn draw_chevron_down_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.55);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.85 * alpha);

    cr.move_to(-3.6, -1.6);
    cr.line_to(0.0, 2.2);
    cr.line_to(3.6, -1.6);
    let _ = cr.stroke();
}

/// Subtle rounded up chevron.
fn draw_chevron_up_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.55);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.85 * alpha);

    cr.move_to(-3.6, 1.8);
    cr.line_to(0.0, -2.0);
    cr.line_to(3.6, 1.8);
    let _ = cr.stroke();
}

/// Crisp rounded close × centered at `(0, 0)`.
fn draw_close_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(1.55);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.88 * alpha);

    cr.move_to(-3.5, -3.5);
    cr.line_to(3.5, 3.5);
    cr.move_to(3.5, -3.5);
    cr.line_to(-3.5, 3.5);
    let _ = cr.stroke();
}

/// Magnifying glass for Launcher search bar.
fn draw_search_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(1.42);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.20 * alpha);
    cr.new_sub_path();
    cr.arc(-1.1, -1.1, 3.8, 0.0, 2.0 * PI);
    let _ = cr.fill();
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
    cr.new_sub_path();
    cr.arc(-1.1, -1.1, 3.8, 0.0, 2.0 * PI);
    let _ = cr.stroke();
    cr.move_to(1.8, 1.8);
    cr.line_to(5.1, 5.1);
    let _ = cr.stroke();
}

/// Lightning bolt for `!bang` mode.
fn draw_bolt_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    draw_power_profile_centered(cr, fg, "performance", alpha);
}

/// Rounded calculator icon for inline math mode.
fn draw_calc_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(1.32);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.18 * alpha);
    cairo_helpers::rounded_rect(cr, -4.6, -5.4, 9.2, 10.8, 2.0);
    let _ = cr.fill();
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
    cairo_helpers::rounded_rect(cr, -4.6, -5.4, 9.2, 10.8, 2.0);
    let _ = cr.stroke();
    // Display bar
    cairo_helpers::rounded_rect(cr, -2.8, -3.5, 5.6, 2.1, 0.6);
    let _ = cr.fill();
    // 2x2 keypad dots
    for &(dx, dy) in &[(-1.6, 1.0), (1.6, 1.0), (-1.6, 3.3), (1.6, 3.3)] {
        cr.new_sub_path();
        cr.arc(dx, dy, 0.72, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }
}

/// Rounded terminal prompt `>_` for run mode.
fn draw_terminal_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.35);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.16 * alpha);
    cairo_helpers::rounded_rect(cr, -5.5, -4.6, 11.0, 9.2, 2.2);
    let _ = cr.fill();
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
    cairo_helpers::rounded_rect(cr, -5.5, -4.6, 11.0, 9.2, 2.2);
    let _ = cr.stroke();
    cr.move_to(-3.1, -1.7);
    cr.line_to(-0.9, 0.2);
    cr.line_to(-3.1, 2.1);
    cr.move_to(0.4, 2.1);
    cr.line_to(3.2, 2.1);
    let _ = cr.stroke();
}

/// Globe icon for web search mode.
fn draw_globe_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(1.28);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.16 * alpha);
    cr.new_sub_path();
    cr.arc(0.0, 0.0, 5.2, 0.0, 2.0 * PI);
    let _ = cr.fill();
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
    cr.new_sub_path();
    cr.arc(0.0, 0.0, 5.2, 0.0, 2.0 * PI);
    let _ = cr.stroke();
    cr.move_to(-5.0, 0.0);
    cr.line_to(5.0, 0.0);
    let _ = cr.stroke();
    let _ = cr.save();
    cr.scale(0.5, 1.0);
    cr.new_sub_path();
    cr.arc(0.0, 0.0, 5.2, 0.0, 2.0 * PI);
    let _ = cr.restore();
    let _ = cr.stroke();
}

/// 2x2 uniform grid icon for Launcher browse grid toggle.
fn draw_grid_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_width(1.25);
    for &(x, y) in &[(-4.8, -4.8), (0.8, -4.8), (-4.8, 0.8), (0.8, 0.8)] {
        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.24 * alpha);
        cairo_helpers::rounded_rect(cr, x, y, 4.0, 4.0, 1.2);
        let _ = cr.fill();
        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
        cairo_helpers::rounded_rect(cr, x, y, 4.0, 4.0, 1.2);
        let _ = cr.stroke();
    }
}

/// 3-row list icon for Launcher browse list toggle.
fn draw_list_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(1.45);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);
    for &y in &[-3.6, 0.0, 3.6] {
        cr.new_sub_path();
        cr.arc(-4.2, y, 0.85, 0.0, 2.0 * PI);
        let _ = cr.fill();
        cr.move_to(-1.8, y);
        cr.line_to(4.8, y);
        let _ = cr.stroke();
    }
}

/// Crossing shuffle arrows for Wallpaper Picker.
fn draw_shuffle_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.38);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.92 * alpha);

    cr.move_to(-5.0, -3.2);
    cr.line_to(-2.2, -3.2);
    cr.line_to(2.0, 3.2);
    cr.line_to(4.8, 3.2);
    cr.move_to(-5.0, 3.2);
    cr.line_to(-2.2, 3.2);
    cr.line_to(2.0, -3.2);
    cr.line_to(4.8, -3.2);
    // Arrowheads
    cr.move_to(3.1, -4.9);
    cr.line_to(4.9, -3.2);
    cr.line_to(3.1, -1.5);
    cr.move_to(3.1, 1.5);
    cr.line_to(4.9, 3.2);
    cr.line_to(3.1, 4.9);
    let _ = cr.stroke();
}

/// Crisp rounded checkmark.
fn draw_check_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.7);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.95 * alpha);
    cr.move_to(-3.8, 0.3);
    cr.line_to(-1.1, 3.1);
    cr.line_to(4.1, -2.9);
    let _ = cr.stroke();
}

/// 3x3 expressive dots grid for Dock Launcher button.
fn draw_apps_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.95 * alpha);
    for &dy in &[-3.8, 0.0, 3.8] {
        for &dx in &[-3.8, 0.0, 3.8] {
            cr.new_sub_path();
            cr.arc(dx, dy, 1.15, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    }
}

/// Rounded play triangle.
fn draw_play_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.35);
    cr.move_to(-3.0, -4.4);
    cr.line_to(4.2, 0.0);
    cr.line_to(-3.0, 4.4);
    cr.close_path();
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.30 * alpha);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.94 * alpha);
    let _ = cr.stroke();
}

/// Rounded pause bars.
fn draw_pause_centered(cr: &cairo::Context, fg: Rgb, alpha: f64) {
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_width(2.0);
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.94 * alpha);
    cr.move_to(-2.2, -4.0);
    cr.line_to(-2.2, 4.0);
    cr.move_to(2.2, -4.0);
    cr.line_to(2.2, 4.0);
    let _ = cr.stroke();
}
