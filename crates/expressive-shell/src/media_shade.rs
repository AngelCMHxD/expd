use crate::cairo_helpers;
use expressive_core::config::MotionConfig;
use expressive_core::desktop::AppCatalog;
use expressive_core::mpris::{MediaCommand, MediaState, PlayerInfo};
use expressive_core::theme::{Palette, Rgb};
use expressive_core::umbriel::{self, UmbrielState};
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tokio::sync::mpsc;

/// Resolve a player's icon name or absolute file path for GTK `Image` rendering
/// (matches `Media.iconForPlayer` in `services/Media.qml`).
pub fn resolve_player_icon_name(
    desktop_entry: &str,
    player_name: &str,
    catalog: &AppCatalog,
) -> Option<String> {
    let theme = gtk4::gdk::Display::default().map(|d| gtk4::IconTheme::for_display(&d));
    let has_icon = |name: &str| -> bool {
        if name.is_empty() {
            return false;
        }
        if name.starts_with('/') {
            return std::path::Path::new(name).exists();
        }
        theme.as_ref().is_some_and(|t| t.has_icon(name))
    };

    for raw in [desktop_entry, player_name] {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let low = trimmed.to_lowercase();
        if low.contains("helium") || low.contains("chromium") {
            for cand in ["helium-browser", "helium", "chromium"] {
                if has_icon(cand) {
                    return Some(cand.to_string());
                }
            }
        }
        if low.contains("spotify") {
            for cand in ["spotify-launcher", "spotify-client", "spotify"] {
                if has_icon(cand) {
                    return Some(cand.to_string());
                }
            }
        }
        if let Some(app) = catalog.lookup(trimmed)
            && !app.icon.is_empty()
            && has_icon(&app.icon)
        {
            return Some(app.icon.clone());
        }
        if has_icon(trimmed) {
            return Some(trimmed.to_string());
        }
        if has_icon(&low) {
            return Some(low);
        }
    }
    None
}

pub fn apply_player_icon(img: &gtk4::Image, icon: Option<&str>) -> bool {
    let Some(name) = icon else {
        img.set_visible(false);
        return false;
    };
    if name.starts_with('/') {
        img.set_from_file(Some(name));
    } else {
        img.set_icon_name(Some(name));
    }
    img.set_visible(true);
    true
}

#[derive(Debug, Clone, Copy)]
struct Spring {
    val: f64,
    vel: f64,
    target: f64,
}

impl Spring {
    fn new(v: f64) -> Self {
        Self {
            val: v,
            vel: 0.0,
            target: v,
        }
    }

    fn step(&mut self, dt: f64, stiffness: f64, damping_ratio: f64, eps: f64) -> bool {
        let diff = self.target - self.val;
        if diff.abs() < eps && self.vel.abs() < eps * 3.0 {
            self.val = self.target;
            self.vel = 0.0;
            return false;
        }
        let damping = 2.0 * damping_ratio * stiffness.sqrt();
        let steps = ((dt / 0.004).ceil() as usize).clamp(1, 8);
        let h = dt / steps as f64;
        for _ in 0..steps {
            let acc = stiffness * (self.target - self.val) - damping * self.vel;
            self.vel += acc * h;
            self.val += self.vel * h;
        }
        true
    }
}

struct Sparkle {
    angle: f64,
    dist_frac: f64,
    size: f64,
    phase: f64,
}

struct RippleWave {
    start_us: i64,
    origin_x: f64,
    origin_y: f64,
    sparkles: Vec<Sparkle>,
}

struct RippleState {
    waves: Vec<RippleWave>,
    primary: Rgb,
    seed_counter: u64,
}

struct ScrimColors {
    has_art: bool,
    primary_container: Rgb,
    surface_high: Rgb,
    surface_container: Rgb,
}

struct PlayBtnState {
    is_playing: bool,
    radius: Spring,
    scale: Spring,
    hovered: bool,
    pressed: bool,
    motion: MotionConfig,
    last_us: Option<i64>,
    tick_running: bool,
}

struct SquiggleState {
    is_playing: bool,
    progress: f64,
    target_progress: f64,
    dragging: bool,
    amp: f64,
    phase: f64,
    last_us: i64,
}

struct DropdownAnim {
    open: bool,
    scale: Spring,
    ty: Spring,
    opacity: Spring,
    motion: MotionConfig,
    last_us: Option<i64>,
    tick_running: bool,
}

pub struct MediaShadeView {
    pub root: gtk4::Overlay,
    art_picture: gtk4::Picture,
    scrim_area: gtk4::DrawingArea,
    scrim_colors: Rc<RefCell<ScrimColors>>,
    player_btn: gtk4::Box,
    player_icon_img: gtk4::Image,
    player_icon_fallback: gtk4::Label,
    player_chevron: gtk4::Label,
    title_label: gtk4::Label,
    jump_icon: gtk4::Label,
    artist_label: gtk4::Label,
    play_area: gtk4::DrawingArea,
    play_st: Rc<RefCell<PlayBtnState>>,
    dropdown_clip: gtk4::ScrolledWindow,
    dropdown_host: gtk4::Fixed,
    dropdown_card: gtk4::Box,
    dropdown_scroll: gtk4::ScrolledWindow,
    dropdown_list: gtk4::Box,
    dropdown_anim: Rc<RefCell<DropdownAnim>>,
    menu_open: Cell<bool>,
    last_art_path: RefCell<String>,
    last_players: RefCell<(String, Vec<PlayerInfo>)>,
    last_player_entry: RefCell<(String, String)>,
    umbriel_state: Rc<RefCell<UmbrielState>>,
    ripple: Rc<RefCell<RippleState>>,
    ripple_area: gtk4::DrawingArea,
    squiggle: Rc<RefCell<SquiggleState>>,
    squiggle_area: gtk4::DrawingArea,
    catalog: Rc<AppCatalog>,
    media_cmd_tx: mpsc::UnboundedSender<MediaCommand>,
    rt: tokio::runtime::Handle,
}

impl MediaShadeView {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        palette: &Palette,
        motion: MotionConfig,
        catalog: Rc<AppCatalog>,
        media_cmd_tx: mpsc::UnboundedSender<MediaCommand>,
        rt: tokio::runtime::Handle,
        on_open_audio: impl Fn() + 'static,
        on_close_shade: impl Fn() + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Overlay::new();
        root.set_hexpand(true);
        root.set_vexpand(true);
        root.set_overflow(gtk4::Overflow::Hidden);

        // Layer 1: Full-bleed album art backdrop (396x194)
        let art_picture = gtk4::Picture::builder()
            .content_fit(gtk4::ContentFit::Cover)
            .hexpand(true)
            .vexpand(true)
            .can_shrink(true)
            .visible(false)
            .build();

        // Layer 2: Rich tonal gradient scrim for crisp legibility over any cover art
        let scrim_colors = Rc::new(RefCell::new(ScrimColors {
            has_art: false,
            primary_container: Rgb::from_hex(&palette.primary_container, (0, 80, 69)),
            surface_high: palette.surface_high_rgb,
            surface_container: Rgb::from_hex(&palette.surface_container, (26, 33, 31)),
        }));
        let scrim_area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .can_target(false)
            .build();
        {
            let sc = Rc::clone(&scrim_colors);
            scrim_area.set_draw_func(move |_, cr, w, h| {
                let s = sc.borrow();
                let wf = w as f64;
                let hf = h as f64;
                let grad = gtk4::cairo::LinearGradient::new(0.0, 0.0, 0.0, hf);
                if s.has_art {
                    grad.add_color_stop_rgba(0.0, 0.06, 0.05, 0.12, 0.42);
                    grad.add_color_stop_rgba(0.55, 0.05, 0.04, 0.10, 0.62);
                    grad.add_color_stop_rgba(1.0, 0.04, 0.03, 0.08, 0.82);
                } else {
                    grad.add_color_stop_rgba(
                        0.0,
                        s.primary_container.r,
                        s.primary_container.g,
                        s.primary_container.b,
                        0.55,
                    );
                    grad.add_color_stop_rgba(
                        0.55,
                        s.surface_high.r,
                        s.surface_high.g,
                        s.surface_high.b,
                        0.85,
                    );
                    grad.add_color_stop_rgba(
                        1.0,
                        s.surface_container.r,
                        s.surface_container.g,
                        s.surface_container.b,
                        0.96,
                    );
                }
                let _ = cr.set_source(&grad);
                cr.rectangle(0.0, 0.0, wf, hf);
                let _ = cr.fill();
            });
        }

        // Layer 3: Play/Pause Sparkle Ripple Waves across the entire media card
        // Supports multiple concurrent overlapping waves on rapid presses.
        let ripple = Rc::new(RefCell::new(RippleState {
            waves: Vec::new(),
            primary: palette.primary_rgb,
            seed_counter: 1,
        }));
        let ripple_area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .can_target(false)
            .build();
        {
            let rip = Rc::clone(&ripple);
            ripple_area.set_draw_func(move |area, cr, width, height| {
                let st = rip.borrow();
                if st.waves.is_empty() {
                    return;
                }
                let Some(clock) = area.frame_clock() else {
                    return;
                };
                let now_us = clock.frame_time();
                let w = width as f64;
                let h = height as f64;
                let max_r = w.hypot(h) * 1.22;
                let c = st.primary;
                let lr = (c.r * 0.45 + 0.55).min(1.0);
                let lg = (c.g * 0.45 + 0.55).min(1.0);
                let lb = (c.b * 0.45 + 0.55).min(1.0);

                for wave in &st.waves {
                    let elapsed_s = (now_us - wave.start_us) as f64 / 1_000_000.0;
                    let raw_t = (elapsed_s / 1.45).clamp(0.0, 1.0);
                    let progress = 1.0 - (1.0 - raw_t) * (1.0 - raw_t);
                    if progress <= 0.0 || progress >= 1.0 {
                        continue;
                    }

                    let r = (max_r * progress).max(24.0);
                    let fade_in = (progress / 0.14).min(1.0);
                    let fade_out = (1.0 - progress).powf(1.15);
                    let alpha = fade_in * fade_out;

                    let grad = gtk4::cairo::RadialGradient::new(
                        wave.origin_x,
                        wave.origin_y,
                        0.0,
                        wave.origin_x,
                        wave.origin_y,
                        r,
                    );
                    grad.add_color_stop_rgba(0.0, lr, lg, lb, 0.12 * alpha);
                    grad.add_color_stop_rgba(0.32, lr, lg, lb, 0.24 * alpha);
                    grad.add_color_stop_rgba(0.62, lr, lg, lb, 0.34 * alpha);
                    grad.add_color_stop_rgba(0.82, 1.0, 1.0, 1.0, 0.22 * alpha);
                    grad.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);

                    let _ = cr.set_source(&grad);
                    cr.arc(wave.origin_x, wave.origin_y, r, 0.0, std::f64::consts::TAU);
                    let _ = cr.fill();

                    let band_half = (max_r * 0.34).max(55.0);
                    let wave_center = r * 0.68;
                    for sp in &wave.sparkles {
                        let d = sp.dist_frac * max_r;
                        let delta = (d - wave_center).abs();
                        if delta > band_half {
                            continue;
                        }
                        let env = (1.0 - delta / band_half) * alpha;
                        let twinkle = 0.5 + 0.5 * (progress * 14.0 + sp.phase).sin();
                        let a = (env * twinkle * 0.48).min(0.45);
                        if a <= 0.015 {
                            continue;
                        }
                        let px = wave.origin_x + sp.angle.cos() * d;
                        let py = wave.origin_y + sp.angle.sin() * d;
                        cr.set_source_rgba(1.0, 1.0, 1.0, a);
                        cr.arc(px, py, sp.size, 0.0, std::f64::consts::TAU);
                        let _ = cr.fill();
                    }
                }
            });
        }
        {
            let rip = Rc::clone(&ripple);
            ripple_area.add_tick_callback(move |area, clock| {
                let mut st = rip.borrow_mut();
                if st.waves.is_empty() {
                    return glib::ControlFlow::Continue;
                }
                let now_us = clock.frame_time();
                st.waves
                    .retain(|w| ((now_us - w.start_us) as f64 / 1_000_000.0) < 1.45);
                area.queue_draw();
                glib::ControlFlow::Continue
            });
        }

        // Layer 4: Foreground layout (18px sides, 16px top, 14px bottom)
        let content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(0)
            .margin_top(16)
            .margin_bottom(14)
            .margin_start(18)
            .margin_end(18)
            .hexpand(true)
            .vexpand(true)
            .build();

        // Top row: Player icon + chevron pill (left) + Output speaker pill (right)
        let top_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .valign(gtk4::Align::Start)
            .hexpand(true)
            .build();

        let player_btn = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(4)
            .css_classes(["media-player-pill"])
            .height_request(30)
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Center)
            .build();
        player_btn.set_cursor_from_name(Some("pointer"));

        let player_icon_img = gtk4::Image::builder()
            .pixel_size(20)
            .width_request(20)
            .height_request(20)
            .visible(false)
            .build();
        let player_icon_fallback = gtk4::Label::builder()
            .label("󰎆")
            .css_classes(["mono", "media-player-glyph"])
            .width_request(20)
            .height_request(20)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        let player_chevron = gtk4::Label::builder()
            .label("󰅀")
            .css_classes(["mono", "media-player-chevron"])
            .valign(gtk4::Align::Center)
            .build();
        player_btn.append(&player_icon_img);
        player_btn.append(&player_icon_fallback);
        player_btn.append(&player_chevron);

        let top_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        top_spacer.set_hexpand(true);

        // Right outlined output speaker pill (42x30, ink-centered icon)
        let out_icon = gtk4::DrawingArea::builder()
            .content_width(42)
            .content_height(30)
            .can_target(false)
            .build();
        out_icon.set_draw_func(|_, cr, w, h| {
            cr.select_font_face(
                "JetBrainsMono Nerd Font",
                gtk4::cairo::FontSlant::Normal,
                gtk4::cairo::FontWeight::Normal,
            );
            cr.set_font_size(15.0);
            if let Ok(ext) = cr.text_extents("󰕾") {
                let tx = w as f64 * 0.5 - ext.x_bearing() - ext.width() * 0.5;
                let ty = h as f64 * 0.5 - ext.y_bearing() - ext.height() * 0.5;
                cr.set_source_rgb(1.0, 1.0, 1.0);
                cr.move_to(tx, ty);
                let _ = cr.show_text("󰕾");
            }
        });
        let out_btn = gtk4::Button::builder()
            .child(&out_icon)
            .css_classes(["media-output-pill"])
            .width_request(42)
            .height_request(30)
            .tooltip_text("Audio output & mixer")
            .build();
        out_btn.set_cursor_from_name(Some("pointer"));
        out_btn.connect_clicked(move |_| on_open_audio());

        top_row.append(&player_btn);
        top_row.append(&top_spacer);
        top_row.append(&out_btn);

        let mid_spacer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        mid_spacer.set_vexpand(true);

        // Middle row: Bold white track title + artist (clickable to focus window) + big white Play/Pause button
        let mid_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(14)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();

        let meta_col = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(3)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();

        let title_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .hexpand(true)
            .build();
        title_row.set_cursor_from_name(Some("pointer"));

        let title_label = gtk4::Label::builder()
            .label("Nothing Playing")
            .css_classes(["media-title"])
            .halign(gtk4::Align::Start)
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .hexpand(true)
            .build();
        let jump_icon = gtk4::Label::builder()
            .label("󰏌")
            .css_classes(["mono", "media-jump-icon"])
            .visible(false)
            .build();
        title_row.append(&title_label);
        title_row.append(&jump_icon);

        let artist_label = gtk4::Label::builder()
            .label("")
            .css_classes(["media-artist"])
            .halign(gtk4::Align::Start)
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .visible(false)
            .build();
        meta_col.append(&title_row);
        meta_col.append(&artist_label);

        // Large 64x50 white M3E Play/Pause button (Cairo spring radius 18<->25 + spring scale)
        let play_st = Rc::new(RefCell::new(PlayBtnState {
            is_playing: false,
            radius: Spring::new(25.0),
            scale: Spring::new(1.0),
            hovered: false,
            pressed: false,
            motion: motion.clone(),
            last_us: None,
            tick_running: false,
        }));
        let play_area = gtk4::DrawingArea::builder()
            .content_width(72) // +4px headroom each side for 1.05 hover spring
            .content_height(58)
            .valign(gtk4::Align::Center)
            .build();
        play_area.set_cursor_from_name(Some("pointer"));
        {
            let ps = Rc::clone(&play_st);
            play_area.set_draw_func(move |_, cr, w, h| {
                let s = ps.borrow();
                let cx = w as f64 * 0.5;
                let cy = h as f64 * 0.5;
                let bw = 64.0;
                let bh = 50.0;
                let sc = s.scale.val.clamp(0.82, 1.12);

                let _ = cr.save();
                cr.translate(cx, cy);
                cr.scale(sc, sc);

                cr.set_source_rgb(1.0, 1.0, 1.0);
                cairo_helpers::rounded_rect(
                    cr,
                    -bw * 0.5,
                    -bh * 0.5,
                    bw,
                    bh,
                    s.radius.val.clamp(12.0, 25.0),
                );
                let _ = cr.fill();

                let glyph = if s.is_playing { "󰏤" } else { "󰐊" };
                cr.select_font_face(
                    "JetBrainsMono Nerd Font",
                    gtk4::cairo::FontSlant::Normal,
                    gtk4::cairo::FontWeight::Normal,
                );
                cr.set_font_size(22.0);
                if let Ok(ext) = cr.text_extents(glyph) {
                    let tx = -ext.x_bearing() - ext.width() * 0.5;
                    let ty = -ext.y_bearing() - ext.height() * 0.5;
                    cr.set_source_rgb(0.106, 0.086, 0.188); // #1B1630
                    cr.move_to(tx, ty);
                    let _ = cr.show_text(glyph);
                }

                let _ = cr.restore();
            });
        }

        mid_row.append(&meta_col);
        mid_row.append(&play_area);

        let bot_gap = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .height_request(10)
            .build();

        // Bottom row: Prev (30x30) + Full-Width Squiggly Seek Bar + Next (30x30)
        let bot_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();

        let prev_btn = make_transport_btn("󰒮");
        let next_btn = make_transport_btn("󰒭");

        let squiggle = Rc::new(RefCell::new(SquiggleState {
            is_playing: false,
            progress: 0.0,
            target_progress: 0.0,
            dragging: false,
            amp: 0.0,
            phase: 0.0,
            last_us: 0,
        }));
        let squiggle_area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .content_height(24)
            .build();
        squiggle_area.set_cursor_from_name(Some("pointer"));
        {
            let sq = Rc::clone(&squiggle);
            squiggle_area.set_draw_func(move |_area, cr, width, height| {
                let st = sq.borrow();
                let w = width as f64;
                let h = height as f64;
                let cy = h * 0.5;
                let pad = 4.0;
                let usable = (w - pad * 2.0).max(1.0);
                let split_x = pad + usable * st.progress.clamp(0.0, 1.0);

                cr.set_line_cap(gtk4::cairo::LineCap::Round);
                cr.set_line_width(3.0);

                // Remaining straight track
                if split_x + 6.0 < w - pad {
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.34);
                    cr.move_to(split_x + 6.0, cy);
                    cr.line_to(w - pad, cy);
                    let _ = cr.stroke();
                }

                // Played animated sine wave
                if split_x > pad + 2.0 {
                    cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
                    let freq = 0.28;
                    let end_x = (split_x - 5.0).max(pad);
                    let mut x = pad;
                    let mut first = true;
                    while x <= end_x {
                        let y = cy + st.amp * (x * freq - st.phase).sin();
                        if first {
                            cr.move_to(x, y);
                            first = false;
                        } else {
                            cr.line_to(x, y);
                        }
                        x += 1.5;
                    }
                    let _ = cr.stroke();
                }

                // Vertical rounded white thumb bar (4x16)
                cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
                cairo_helpers::rounded_rect(cr, split_x - 2.0, cy - 8.0, 4.0, 16.0, 2.0);
                let _ = cr.fill();
            });
        }

        // Click & drag seeking
        let drag_gesture = gtk4::GestureDrag::new();
        let drag_start_x = Rc::new(Cell::new(0.0f64));
        {
            let sq = Rc::clone(&squiggle);
            let area = squiggle_area.clone();
            let tx = media_cmd_tx.clone();
            let start_x = Rc::clone(&drag_start_x);
            drag_gesture.connect_drag_begin(move |_, x, _| {
                start_x.set(x);
                let w = area.width().max(1) as f64;
                let frac = ((x - 4.0) / (w - 8.0).max(1.0)).clamp(0.0, 1.0);
                {
                    let mut s = sq.borrow_mut();
                    s.dragging = true;
                    s.progress = frac;
                    s.target_progress = frac;
                }
                area.queue_draw();
                let _ = tx.send(MediaCommand::SeekFraction(frac));
            });
        }
        {
            let sq = Rc::clone(&squiggle);
            let area = squiggle_area.clone();
            let tx = media_cmd_tx.clone();
            let start_x = Rc::clone(&drag_start_x);
            drag_gesture.connect_drag_update(move |_, dx, _| {
                let x = start_x.get() + dx;
                let w = area.width().max(1) as f64;
                let frac = ((x - 4.0) / (w - 8.0).max(1.0)).clamp(0.0, 1.0);
                {
                    let mut s = sq.borrow_mut();
                    s.progress = frac;
                    s.target_progress = frac;
                }
                area.queue_draw();
                let _ = tx.send(MediaCommand::SeekFraction(frac));
            });
        }
        {
            let sq = Rc::clone(&squiggle);
            drag_gesture.connect_drag_end(move |_, _, _| {
                sq.borrow_mut().dragging = false;
            });
        }
        squiggle_area.add_controller(drag_gesture);

        // Full-refresh-rate frame-clock tick for squiggle phase, amplitude & smooth progress lerp
        {
            let sq = Rc::clone(&squiggle);
            squiggle_area.add_tick_callback(move |area, clock| {
                let now_us = clock.frame_time();
                let mut st = sq.borrow_mut();
                let dt = if st.last_us > 0 {
                    ((now_us - st.last_us) as f64 / 1_000_000.0).clamp(0.0, 0.05)
                } else {
                    0.016
                };
                st.last_us = now_us;

                let mut dirty = false;

                let target_amp = if st.is_playing { 2.4 } else { 0.0 };
                let amp_diff = target_amp - st.amp;
                if amp_diff.abs() > 0.01 {
                    st.amp += amp_diff * (dt * 10.0).min(1.0);
                    dirty = true;
                } else {
                    st.amp = target_amp;
                }

                if !st.dragging {
                    let p_diff = st.target_progress - st.progress;
                    if p_diff.abs() > 0.0005 {
                        st.progress += p_diff * (dt * 11.0).min(1.0);
                        dirty = true;
                    } else {
                        st.progress = st.target_progress;
                    }
                }

                if st.is_playing || st.amp > 0.02 {
                    st.phase =
                        (st.phase + dt * (std::f64::consts::TAU / 1.4)) % std::f64::consts::TAU;
                    dirty = true;
                }

                if dirty && area.is_mapped() {
                    area.queue_draw();
                }
                glib::ControlFlow::Continue
            });
        }

        bot_row.append(&prev_btn);
        bot_row.append(&squiggle_area);
        bot_row.append(&next_btn);

        content.append(&top_row);
        content.append(&mid_spacer);
        content.append(&mid_row);
        content.append(&bot_gap);
        content.append(&bot_row);

        // Layer 5: Floating Player Selector Dropdown (248px wide, anchored at top-left (18, 50))
        // Uses an isolating GtkFixed overlay so TopLeft spring scale + fade never jitter layout.
        let dropdown_list = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .valign(gtk4::Align::Start)
            .build();
        let dropdown_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .min_content_height(0)
            .max_content_height(122)
            .child(&dropdown_list)
            .build();
        let dropdown_card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .css_classes(["media-dropdown"])
            .width_request(248)
            .valign(gtk4::Align::Start)
            .opacity(0.0)
            .visible(false)
            .build();
        dropdown_card.append(&dropdown_scroll);

        let dropdown_host = gtk4::Fixed::new();
        dropdown_host.put(&dropdown_card, 0.0, 6.0);

        // Isolate GtkFixed's transformed bounds so spring overshoot never causes a 1px
        // allocation twitch at the end of the animation.
        let dropdown_clip = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .width_request(272)
            .height_request(148)
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Start)
            .margin_start(18)
            .margin_top(44) // 50px - 6px top overshoot headroom
            .can_target(false)
            .child(&dropdown_host)
            .build();

        let dropdown_anim = Rc::new(RefCell::new(DropdownAnim {
            open: false,
            scale: Spring::new(0.90),
            ty: Spring::new(-6.0),
            opacity: Spring::new(0.0),
            motion,
            last_us: None,
            tick_running: false,
        }));

        // Assemble overlay layers bottom-to-top
        let bg_box = gtk4::Box::builder().hexpand(true).vexpand(true).build();
        bg_box.append(&art_picture);
        root.set_child(Some(&bg_box));
        root.add_overlay(&scrim_area);
        root.add_overlay(&ripple_area);
        root.add_overlay(&content);
        root.add_overlay(&dropdown_clip);

        let view = Rc::new(Self {
            root,
            art_picture,
            scrim_area,
            scrim_colors,
            player_btn,
            player_icon_img,
            player_icon_fallback,
            player_chevron,
            title_label,
            jump_icon,
            artist_label,
            play_area,
            play_st,
            dropdown_clip,
            dropdown_host,
            dropdown_card,
            dropdown_scroll,
            dropdown_list,
            dropdown_anim,
            menu_open: Cell::new(false),
            last_art_path: RefCell::new(String::new()),
            last_players: RefCell::new((String::new(), Vec::new())),
            last_player_entry: RefCell::new((String::new(), String::new())),
            umbriel_state: Rc::new(RefCell::new(UmbrielState::default())),
            ripple,
            ripple_area,
            squiggle,
            squiggle_area,
            catalog,
            media_cmd_tx: media_cmd_tx.clone(),
            rt,
        });

        // Dismiss dropdown when clicking elsewhere on the card body or transparent dropdown headroom
        {
            let v = Rc::clone(&view);
            let bg_click = gtk4::GestureClick::new();
            bg_click.connect_released(move |_, _, _, _| {
                if v.menu_open.get() {
                    v.set_menu_open(false);
                }
            });
            content.add_controller(bg_click);
        }
        {
            let v = Rc::clone(&view);
            let host_click = gtk4::GestureClick::new();
            host_click.connect_released(move |_, _, x, y| {
                if v.menu_open.get() {
                    let cw = v.dropdown_card.width() as f64;
                    let ch = v.dropdown_card.height() as f64;
                    if x < 0.0 || x > cw || y < 6.0 || y > 6.0 + ch {
                        v.set_menu_open(false);
                    }
                }
            });
            view.dropdown_host.add_controller(host_click);
        }

        // Toggle player dropdown when clicking top-left player pill
        {
            let v = Rc::clone(&view);
            let click = gtk4::GestureClick::new();
            click.connect_released(move |g, _, _, _| {
                g.set_state(gtk4::EventSequenceState::Claimed);
                v.set_menu_open(!v.menu_open.get());
            });
            view.player_btn.add_controller(click);
        }

        // Hover underline + click to focus player window on Title
        {
            let lbl = view.title_label.clone();
            let jmp = view.jump_icon.clone();
            let hov = gtk4::EventControllerMotion::new();
            let lbl_e = lbl.clone();
            let jmp_e = jmp.clone();
            hov.connect_enter(move |_, _, _| {
                lbl_e.add_css_class("hovered");
                jmp_e.set_visible(true);
            });
            hov.connect_leave(move |_| {
                lbl.remove_css_class("hovered");
                jmp.set_visible(false);
            });
            title_row.add_controller(hov);
        }
        {
            let v = Rc::clone(&view);
            let click = gtk4::GestureClick::new();
            click.connect_released(move |_, _, _, _| {
                on_close_shade();
                v.focus_active_player_window();
            });
            title_row.add_controller(click);
        }

        // Play/Pause button hover, press spring, click + sparkle ripple
        {
            let v = Rc::clone(&view);
            let hov = gtk4::EventControllerMotion::new();
            let v_e = Rc::clone(&v);
            hov.connect_enter(move |_, _, _| {
                {
                    let mut s = v_e.play_st.borrow_mut();
                    s.hovered = true;
                    s.scale.target = if s.pressed { 0.90 } else { 1.05 };
                }
                v_e.ensure_play_tick();
            });
            let v_l = Rc::clone(&v);
            hov.connect_leave(move |_| {
                {
                    let mut s = v_l.play_st.borrow_mut();
                    s.hovered = false;
                    s.pressed = false;
                    s.scale.target = 1.0;
                }
                v_l.ensure_play_tick();
            });
            view.play_area.add_controller(hov);
        }
        {
            let v = Rc::clone(&view);
            let click = gtk4::GestureClick::new();
            let v_p = Rc::clone(&v);
            click.connect_pressed(move |_, _, _, _| {
                {
                    let mut s = v_p.play_st.borrow_mut();
                    s.pressed = true;
                    s.scale.target = 0.90;
                }
                v_p.ensure_play_tick();
            });
            let v_r = Rc::clone(&v);
            click.connect_released(move |_, _, _, _| {
                {
                    let mut s = v_r.play_st.borrow_mut();
                    s.pressed = false;
                    s.scale.target = if s.hovered { 1.05 } else { 1.0 };
                }
                v_r.toggle_play_with_ripple();
            });
            view.play_area.add_controller(click);
        }

        // Transport Prev / Next
        {
            let tx = media_cmd_tx.clone();
            prev_btn.connect_clicked(move |_| {
                let _ = tx.send(MediaCommand::Previous);
            });
        }
        {
            let tx = media_cmd_tx;
            next_btn.connect_clicked(move |_| {
                let _ = tx.send(MediaCommand::Next);
            });
        }

        view
    }

    pub fn set_menu_open(self: &Rc<Self>, open: bool) {
        if self.menu_open.get() == open && !open && !self.dropdown_card.is_visible() {
            return;
        }
        self.menu_open.set(open);
        self.player_chevron.set_label(if open { "󰅃" } else { "󰅀" });
        if open {
            self.player_btn.add_css_class("open");
            self.dropdown_clip.set_can_target(true);
            self.dropdown_card.set_visible(true);
        } else {
            self.player_btn.remove_css_class("open");
            self.dropdown_clip.set_can_target(false);
        }
        {
            let mut a = self.dropdown_anim.borrow_mut();
            a.open = open;
            a.scale.target = if open { 1.0 } else { 0.90 };
            a.ty.target = if open { 0.0 } else { -6.0 };
            a.opacity.target = if open { 1.0 } else { 0.0 };
        }
        self.ensure_dropdown_tick();
    }

    fn apply_dropdown_transform(&self, scale: f64, ty: f64, opacity: f64) {
        let sc = crate::cairo_helpers::quantize_gpu_scale(scale, 0.75, 1.10);
        // Origin = TopLeft (0, 6.0 headroom) matching `transformOrigin: Item.TopLeft`
        let xf = gtk4::gsk::Transform::new()
            .translate(&gtk4::graphene::Point::new(0.0, 6.0 + ty as f32))
            .scale(sc, sc);
        self.dropdown_host
            .set_child_transform(&self.dropdown_card, Some(&xf));
        let op = opacity.clamp(0.0, 1.0);
        self.dropdown_card.set_opacity(op);
        if !self.menu_open.get() && op <= 0.01 {
            self.dropdown_card.set_visible(false);
        }
    }

    fn ensure_dropdown_tick(self: &Rc<Self>) {
        {
            let mut a = self.dropdown_anim.borrow_mut();
            if a.tick_running {
                return;
            }
            a.tick_running = true;
            a.last_us = None;
        }
        let v = Rc::clone(self);
        self.dropdown_host.add_tick_callback(move |_, clock| {
            let now_us = clock.frame_time();
            let (sc, ty, op, moving) = {
                let mut a = v.dropdown_anim.borrow_mut();
                let dt = match a.last_us {
                    Some(prev) => ((now_us - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                a.last_us = Some(now_us);
                let pop_k = a.motion.pop_stiffness;
                let pop_d = a.motion.pop_damping_ratio;
                let mut any = false;
                any |= a.scale.step(dt, pop_k, pop_d, 0.0004);
                any |= a.ty.step(dt, pop_k, pop_d, 0.015);
                any |= a.opacity.step(dt, 520.0, 0.95, 0.002);
                if !any {
                    a.tick_running = false;
                }
                (a.scale.val, a.ty.val, a.opacity.val, any)
            };
            v.apply_dropdown_transform(sc, ty, op);
            if moving {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }

    pub fn toggle_play_with_ripple(self: &Rc<Self>) {
        // Compute play button center in card coordinates
        let ox = (self.ripple_area.width() as f64 - 54.0).max(200.0);
        let oy = self.ripple_area.height() as f64 * 0.56;
        self.trigger_ripple(ox, oy);
        let _ = self.media_cmd_tx.send(MediaCommand::TogglePlay);
        let next_playing = {
            let mut sq = self.squiggle.borrow_mut();
            sq.is_playing = !sq.is_playing;
            sq.is_playing
        };
        {
            let mut ps = self.play_st.borrow_mut();
            ps.is_playing = next_playing;
            ps.radius.target = if next_playing { 18.0 } else { 25.0 };
        }
        self.ensure_play_tick();
    }

    pub fn update_umbriel(&self, state: &UmbrielState) {
        *self.umbriel_state.borrow_mut() = state.clone();
    }

    fn focus_active_player_window(&self) {
        let (entry, ident) = self.last_player_entry.borrow().clone();
        let entry_l = entry.to_lowercase();
        let ident_l = ident.to_lowercase();
        let umb = self.umbriel_state.borrow();
        let found = umb.windows.iter().find(|w| {
            if !w.scratchpad.is_empty() {
                return false;
            }
            let aid = w.app_id.to_lowercase();
            let ttl = w.title.to_lowercase();
            (!entry_l.is_empty()
                && (aid == entry_l || aid.contains(&entry_l) || entry_l.contains(&aid)))
                || (!ident_l.is_empty() && (aid.contains(&ident_l) || ttl.contains(&ident_l)))
        });
        if let Some(w) = found {
            let wid = w.id.clone();
            self.rt.spawn(async move {
                let _ = umbriel::focus_window(&wid).await;
            });
        }
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.ripple.borrow_mut().primary = palette.primary_rgb;
        {
            let mut sc = self.scrim_colors.borrow_mut();
            sc.primary_container = Rgb::from_hex(&palette.primary_container, (0, 80, 69));
            sc.surface_high = palette.surface_high_rgb;
            sc.surface_container = Rgb::from_hex(&palette.surface_container, (26, 33, 31));
        }
        self.scrim_area.queue_draw();
    }

    pub fn trigger_ripple(&self, ox: f64, oy: f64) {
        let Some(clock) = self.ripple_area.frame_clock() else {
            return;
        };
        let mut st = self.ripple.borrow_mut();
        let start_us = clock.frame_time();
        st.seed_counter = st.seed_counter.wrapping_add(1);
        let mut seed = (start_us as u64 ^ st.seed_counter.wrapping_mul(0x9e3779b97f4a7c15))
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1);
        let mut next_f64 = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 11) as f64) / ((1u64 << 53) as f64)
        };
        let mut sparkles = Vec::with_capacity(64);
        for _ in 0..64 {
            sparkles.push(Sparkle {
                angle: next_f64() * std::f64::consts::TAU,
                dist_frac: 0.08 + next_f64() * 0.92,
                size: 0.7 + next_f64() * 0.9,
                phase: next_f64() * std::f64::consts::TAU,
            });
        }
        if st.waves.len() >= 6 {
            st.waves.remove(0);
        }
        st.waves.push(RippleWave {
            start_us,
            origin_x: ox,
            origin_y: oy,
            sparkles,
        });
        self.ripple_area.queue_draw();
    }

    pub fn update(self: &Rc<Self>, state: &MediaState) {
        if !state.has_player() {
            self.set_menu_open(false);
            return;
        }

        self.title_label.set_label(&state.title);
        if state.artist.is_empty() {
            self.artist_label.set_visible(false);
        } else {
            self.artist_label.set_label(&state.artist);
            self.artist_label.set_visible(true);
        }

        // Update top-left player app icon when active player changes
        {
            let mut prev = self.last_player_entry.borrow_mut();
            if prev.0 != state.desktop_entry || prev.1 != state.player_name {
                *prev = (state.desktop_entry.clone(), state.player_name.clone());
                let icon = resolve_player_icon_name(
                    &state.desktop_entry,
                    &state.player_name,
                    &self.catalog,
                );
                let shown = apply_player_icon(&self.player_icon_img, icon.as_deref());
                self.player_icon_fallback.set_visible(!shown);
            }
        }

        // Play/Pause morph spring
        let play_changed = {
            let mut ps = self.play_st.borrow_mut();
            let ch = ps.is_playing != state.is_playing;
            ps.is_playing = state.is_playing;
            ps.radius.target = if state.is_playing { 18.0 } else { 25.0 };
            ch
        };
        if play_changed {
            self.ensure_play_tick();
        }

        // Squiggle scrubber target
        {
            let mut sq = self.squiggle.borrow_mut();
            sq.is_playing = state.is_playing;
            if state.length_sec > 0.0 && !sq.dragging {
                sq.target_progress = state.progress();
            }
        }
        self.squiggle_area.queue_draw();

        // Full-bleed cover art
        {
            let mut last_art = self.last_art_path.borrow_mut();
            if *last_art != state.local_art_path {
                *last_art = state.local_art_path.clone();
                if !state.local_art_path.is_empty() {
                    self.art_picture.set_filename(Some(&state.local_art_path));
                    self.art_picture.set_visible(true);
                    self.scrim_colors.borrow_mut().has_art = true;
                } else {
                    self.art_picture.set_filename(Option::<&str>::None);
                    self.art_picture.set_visible(false);
                    self.scrim_colors.borrow_mut().has_art = false;
                }
                self.scrim_area.queue_draw();
            }
        }

        // Rebuild player selector dropdown only when players list or selection changes
        {
            let mut last_p = self.last_players.borrow_mut();
            if last_p.0 != state.bus_name || last_p.1 != state.players {
                *last_p = (state.bus_name.clone(), state.players.clone());
                drop(last_p);
                self.rebuild_player_dropdown(&state.bus_name, &state.players);
            }
        }
    }

    fn rebuild_player_dropdown(self: &Rc<Self>, active_bus: &str, players: &[PlayerInfo]) {
        while let Some(ch) = self.dropdown_list.first_child() {
            self.dropdown_list.remove(&ch);
        }
        for p in players {
            let is_selected = p.bus_name == active_bus;
            let row = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(8)
                .css_classes(if is_selected {
                    vec!["media-drop-row", "active"]
                } else {
                    vec!["media-drop-row"]
                })
                .height_request(38)
                .build();
            row.set_cursor_from_name(Some("pointer"));

            let icon = resolve_player_icon_name(&p.desktop_entry, &p.player_name, &self.catalog);
            if let Some(ic) = icon {
                let img = gtk4::Image::builder()
                    .pixel_size(18)
                    .width_request(18)
                    .height_request(18)
                    .build();
                apply_player_icon(&img, Some(&ic));
                row.append(&img);
            } else {
                let fb = gtk4::Label::builder()
                    .label("󰎆")
                    .css_classes(["mono"])
                    .width_request(18)
                    .build();
                row.append(&fb);
            }

            let col = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(0)
                .valign(gtk4::Align::Center)
                .hexpand(true)
                .build();
            let name_lbl = gtk4::Label::builder()
                .label(if p.player_name.is_empty() {
                    "Media Player"
                } else {
                    &p.player_name
                })
                .css_classes(["media-drop-name"])
                .xalign(0.0)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .build();
            let sub_txt = if !p.title.is_empty() {
                p.title.as_str()
            } else if p.is_playing {
                "Playing"
            } else {
                "Paused"
            };
            let track_lbl = gtk4::Label::builder()
                .label(sub_txt)
                .css_classes(["media-drop-track"])
                .xalign(0.0)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .build();
            col.append(&name_lbl);
            col.append(&track_lbl);
            row.append(&col);

            if is_selected {
                let chk = gtk4::Label::builder()
                    .label("󰄬")
                    .css_classes(["mono", "media-drop-check"])
                    .build();
                row.append(&chk);
            }

            let v = Rc::clone(self);
            let bus = p.bus_name.clone();
            let click = gtk4::GestureClick::new();
            click.connect_released(move |g, _, _, _| {
                g.set_state(gtk4::EventSequenceState::Claimed);
                let _ = v.media_cmd_tx.send(MediaCommand::SelectPlayer(bus.clone()));
                v.set_menu_open(false);
            });
            row.add_controller(click);
            self.dropdown_list.append(&row);
        }

        // Only enable the vertical scrollbar when 4+ players overflow; libadwaita's
        // vertical scrollbar slider enforces ~60px min-height when PolicyType::Automatic.
        if players.len() > 3 {
            self.dropdown_scroll
                .set_vscrollbar_policy(gtk4::PolicyType::Automatic);
            self.dropdown_scroll.set_propagate_natural_height(false);
            self.dropdown_scroll.set_height_request(122);
        } else {
            self.dropdown_scroll
                .set_vscrollbar_policy(gtk4::PolicyType::Never);
            self.dropdown_scroll.set_propagate_natural_height(true);
            self.dropdown_scroll.set_height_request(-1);
        }
    }

    fn ensure_play_tick(self: &Rc<Self>) {
        {
            let mut s = self.play_st.borrow_mut();
            if s.tick_running {
                return;
            }
            s.tick_running = true;
            s.last_us = None;
        }
        let v = Rc::clone(self);
        self.play_area.add_tick_callback(move |_, clock| {
            let now_us = clock.frame_time();
            let moving = {
                let mut s = v.play_st.borrow_mut();
                let dt = match s.last_us {
                    Some(prev) => ((now_us - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                s.last_us = Some(now_us);
                let morph_k = s.motion.morph_stiffness;
                let morph_d = s.motion.morph_damping_ratio;
                let pop_k = s.motion.pop_stiffness;
                let pop_d = s.motion.pop_damping_ratio;
                let mut any = false;
                any |= s.radius.step(dt, morph_k, morph_d, 0.05);
                any |= s.scale.step(dt, pop_k, pop_d, 0.002);
                if !any {
                    s.tick_running = false;
                }
                any
            };
            v.play_area.queue_draw();
            if moving {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }
}

fn make_transport_btn(glyph: &'static str) -> gtk4::Button {
    let icon = gtk4::DrawingArea::builder()
        .content_width(30)
        .content_height(30)
        .can_target(false)
        .build();
    icon.set_draw_func(move |_, cr, w, h| {
        cr.select_font_face(
            "JetBrainsMono Nerd Font",
            gtk4::cairo::FontSlant::Normal,
            gtk4::cairo::FontWeight::Normal,
        );
        cr.set_font_size(18.0);
        if let Ok(ext) = cr.text_extents(glyph) {
            let tx = w as f64 * 0.5 - ext.x_bearing() - ext.width() * 0.5;
            let ty = h as f64 * 0.5 - ext.y_bearing() - ext.height() * 0.5;
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.move_to(tx, ty);
            let _ = cr.show_text(glyph);
        }
    });
    let btn = gtk4::Button::builder()
        .child(&icon)
        .css_classes(["media-transport-btn"])
        .width_request(30)
        .height_request(30)
        .build();
    btn.set_cursor_from_name(Some("pointer"));
    btn
}
