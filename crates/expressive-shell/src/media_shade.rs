use crate::cairo_helpers;
use expressive_core::mpris::{MediaCommand, MediaState};
use expressive_core::theme::Rgb;
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tokio::sync::mpsc;

struct Sparkle {
    angle: f64,
    dist_frac: f64,
    size: f64,
    phase: f64,
}

struct RippleState {
    active: bool,
    start_us: i64,
    origin_x: f64,
    origin_y: f64,
    sparkles: Vec<Sparkle>,
    primary: Rgb,
}

struct SquiggleState {
    is_playing: bool,
    progress: f64,
    amp: f64,
    phase: f64,
    last_us: i64,
}

pub struct MediaShadeView {
    pub root: gtk4::Overlay,
    title_label: gtk4::Label,
    artist_label: gtk4::Label,
    player_badge: gtk4::Label,
    play_btn: gtk4::Button,
    art_picture: gtk4::Picture,
    art_fallback: gtk4::Label,
    last_art_url: RefCell<String>,
    ripple: Rc<RefCell<RippleState>>,
    ripple_area: gtk4::DrawingArea,
    squiggle: Rc<RefCell<SquiggleState>>,
    squiggle_area: gtk4::DrawingArea,
    time_label: gtk4::Label,
}

impl MediaShadeView {
    pub fn new(
        primary_rgb: Rgb,
        media_cmd_tx: mpsc::UnboundedSender<MediaCommand>,
        on_switch_qs: impl Fn() + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Overlay::new();
        root.add_css_class("media-shade-bg");
        root.set_hexpand(true);
        root.set_vexpand(true);

        // Background content container
        let content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(12)
            .margin_top(16)
            .margin_bottom(14)
            .margin_start(16)
            .margin_end(16)
            .build();

        // Top row: Player badge + quick morph button to Quick Settings
        let top_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();

        let player_badge = gtk4::Label::builder()
            .label("Media Player")
            .css_classes(["media-badge"])
            .halign(gtk4::Align::Start)
            .build();

        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);

        let morph_qs_btn = gtk4::Button::builder()
            .label("Quick Settings →")
            .css_classes(["media-badge"])
            .build();
        morph_qs_btn.connect_clicked(move |_| on_switch_qs());

        top_row.append(&player_badge);
        top_row.append(&spacer);
        top_row.append(&morph_qs_btn);

        // Middle row: Album Art + Track Metadata + Play/Pause M3E button
        let mid_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .valign(gtk4::Align::Center)
            .build();

        let art_overlay = gtk4::Overlay::new();
        art_overlay.add_css_class("art-frame");
        art_overlay.set_size_request(58, 58);
        art_overlay.set_overflow(gtk4::Overflow::Hidden);

        let art_fallback = gtk4::Label::builder()
            .label("󰎆")
            .css_classes(["mono"])
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        let art_picture = gtk4::Picture::builder()
            .content_fit(gtk4::ContentFit::Cover)
            .width_request(58)
            .height_request(58)
            .visible(false)
            .build();
        art_overlay.set_child(Some(&art_fallback));
        art_overlay.add_overlay(&art_picture);

        let meta_col = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();

        let title_label = gtk4::Label::builder()
            .label("Nothing Playing")
            .css_classes(["media-title"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        let artist_label = gtk4::Label::builder()
            .label("Start playback or press Play to test sparkle ripple")
            .css_classes(["media-artist"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        meta_col.append(&title_label);
        meta_col.append(&artist_label);

        let play_btn = gtk4::Button::builder()
            .label("▶")
            .css_classes(["media-play-btn", "paused"])
            .valign(gtk4::Align::Center)
            .build();

        mid_row.append(&art_overlay);
        mid_row.append(&meta_col);
        mid_row.append(&play_btn);

        // Bottom row: Prev + Animated Squiggle Scrubber + Next + Time
        let bot_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();

        let prev_btn = gtk4::Button::builder()
            .label("⏮")
            .css_classes(["media-btn"])
            .build();
        let next_btn = gtk4::Button::builder()
            .label("⏭")
            .css_classes(["media-btn"])
            .build();

        let squiggle = Rc::new(RefCell::new(SquiggleState {
            is_playing: false,
            progress: 0.35,
            amp: 0.0,
            phase: 0.0,
            last_us: 0,
        }));

        let squiggle_area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .content_height(24)
            .build();

        {
            let sq = Rc::clone(&squiggle);
            squiggle_area.set_draw_func(move |_area, cr, width, height| {
                let st = sq.borrow();
                let w = width as f64;
                let h = height as f64;
                let cy = h * 0.5;
                let pad = 5.0;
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

                // Played animated sine wave (1:1 with MediaShade.qml)
                if split_x > pad + 2.0 {
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.96);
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

                // Vertical rounded white thumb bar
                cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
                cairo_helpers::rounded_rect(cr, split_x - 2.0, cy - 8.0, 4.0, 16.0, 2.0);
                let _ = cr.fill();
            });
        }

        // Click / drag seeking on squiggle scrubber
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
                let frac = ((x - 5.0) / (w - 10.0).max(1.0)).clamp(0.0, 1.0);
                sq.borrow_mut().progress = frac;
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
                let frac = ((x - 5.0) / (w - 10.0).max(1.0)).clamp(0.0, 1.0);
                sq.borrow_mut().progress = frac;
                area.queue_draw();
                let _ = tx.send(MediaCommand::SeekFraction(frac));
            });
        }
        squiggle_area.add_controller(drag_gesture);

        // Full-refresh-rate frame-clock tick for squiggle phase & smooth amplitude morph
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

                let target_amp = if st.is_playing { 2.4 } else { 0.0 };
                let amp_diff = target_amp - st.amp;
                let mut dirty = false;

                if amp_diff.abs() > 0.01 {
                    st.amp += amp_diff * (dt * 12.0).min(1.0);
                    dirty = true;
                } else {
                    st.amp = target_amp;
                }

                if st.is_playing || st.amp > 0.02 {
                    st.phase = (st.phase + dt * (std::f64::consts::TAU / 1.4)) % std::f64::consts::TAU;
                    dirty = true;
                }

                if dirty && area.is_mapped() {
                    area.queue_draw();
                }
                glib::ControlFlow::Continue
            });
        }

        let time_label = gtk4::Label::builder()
            .label("0:00")
            .css_classes(["mono", "media-artist"])
            .build();

        bot_row.append(&prev_btn);
        bot_row.append(&squiggle_area);
        bot_row.append(&next_btn);
        bot_row.append(&time_label);

        content.append(&top_row);
        content.append(&mid_row);
        content.append(&bot_row);
        root.set_child(Some(&content));

        // Android 13–17 Play/Pause Sparkle Ripple Wave overlay (1:1 port of MediaShade.qml)
        let ripple = Rc::new(RefCell::new(RippleState {
            active: false,
            start_us: 0,
            origin_x: 280.0,
            origin_y: 95.0,
            sparkles: Vec::new(),
            primary: primary_rgb,
        }));

        let ripple_area = gtk4::DrawingArea::new();
        ripple_area.set_can_target(false);
        ripple_area.set_hexpand(true);
        ripple_area.set_vexpand(true);

        {
            let rip = Rc::clone(&ripple);
            ripple_area.set_draw_func(move |area, cr, width, height| {
                let st = rip.borrow();
                if !st.active {
                    return;
                }
                let Some(clock) = area.frame_clock() else {
                    return;
                };
                let elapsed_s = (clock.frame_time() - st.start_us) as f64 / 1_000_000.0;
                let raw_t = (elapsed_s / 1.45).clamp(0.0, 1.0);
                // Easing.OutQuad
                let progress = 1.0 - (1.0 - raw_t) * (1.0 - raw_t);
                if progress <= 0.0 || progress >= 1.0 {
                    return;
                }

                let w = width as f64;
                let h = height as f64;
                let max_r = w.hypot(h) * 1.22;
                let r = (max_r * progress).max(24.0);
                let fade_in = (progress / 0.14).min(1.0);
                let fade_out = (1.0 - progress).powf(1.15);
                let alpha = fade_in * fade_out;

                let c = st.primary;
                let lr = (c.r * 0.45 + 0.55).min(1.0);
                let lg = (c.g * 0.45 + 0.55).min(1.0);
                let lb = (c.b * 0.45 + 0.55).min(1.0);

                let grad = gtk4::cairo::RadialGradient::new(
                    st.origin_x,
                    st.origin_y,
                    0.0,
                    st.origin_x,
                    st.origin_y,
                    r,
                );
                grad.add_color_stop_rgba(0.0, lr, lg, lb, 0.12 * alpha);
                grad.add_color_stop_rgba(0.32, lr, lg, lb, 0.24 * alpha);
                grad.add_color_stop_rgba(0.62, lr, lg, lb, 0.34 * alpha);
                grad.add_color_stop_rgba(0.82, 1.0, 1.0, 1.0, 0.22 * alpha);
                grad.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);

                let _ = cr.set_source(&grad);
                cr.arc(st.origin_x, st.origin_y, r, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();

                let band_half = (max_r * 0.34).max(55.0);
                let wave_center = r * 0.68;
                for sp in &st.sparkles {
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
                    let px = st.origin_x + sp.angle.cos() * d;
                    let py = st.origin_y + sp.angle.sin() * d;
                    cr.set_source_rgba(1.0, 1.0, 1.0, a);
                    cr.arc(px, py, sp.size, 0.0, std::f64::consts::TAU);
                    let _ = cr.fill();
                }
            });
        }

        // Frame-clock tick for active sparkle ripple
        {
            let rip = Rc::clone(&ripple);
            ripple_area.add_tick_callback(move |area, clock| {
                let mut st = rip.borrow_mut();
                if !st.active {
                    return glib::ControlFlow::Continue;
                }
                let elapsed_s = (clock.frame_time() - st.start_us) as f64 / 1_000_000.0;
                if elapsed_s >= 1.45 {
                    st.active = false;
                }
                area.queue_draw();
                glib::ControlFlow::Continue
            });
        }

        root.add_overlay(&ripple_area);

        let view = Rc::new(Self {
            root,
            title_label,
            artist_label,
            player_badge,
            play_btn: play_btn.clone(),
            art_picture,
            art_fallback,
            last_art_url: RefCell::new(String::new()),
            ripple,
            ripple_area,
            squiggle,
            squiggle_area,
            time_label,
        });

        // Wire media transport controls
        {
            let tx = media_cmd_tx.clone();
            prev_btn.connect_clicked(move |_| {
                let _ = tx.send(MediaCommand::Previous);
            });
        }
        {
            let tx = media_cmd_tx.clone();
            next_btn.connect_clicked(move |_| {
                let _ = tx.send(MediaCommand::Next);
            });
        }
        {
            let tx = media_cmd_tx;
            let v = Rc::clone(&view);
            play_btn.connect_clicked(move |btn| {
                // Trigger sparkle ripple from Play button center
                let ox = v.ripple_area.width() as f64 * 0.84;
                let oy = v.ripple_area.height() as f64 * 0.50;
                v.trigger_ripple(ox, oy);
                // Also toggle local demo squiggle if no MPRIS player is active
                let _ = tx.send(MediaCommand::TogglePlay);
                let mut sq = v.squiggle.borrow_mut();
                sq.is_playing = !sq.is_playing;
                if sq.is_playing {
                    btn.set_label("⏸");
                    btn.remove_css_class("paused");
                } else {
                    btn.set_label("▶");
                    btn.add_css_class("paused");
                }
            });
        }

        view
    }

    pub fn set_primary(&self, rgb: Rgb) {
        self.ripple.borrow_mut().primary = rgb;
    }

    pub fn trigger_ripple(&self, ox: f64, oy: f64) {
        let Some(clock) = self.ripple_area.frame_clock() else {
            return;
        };
        let mut st = self.ripple.borrow_mut();
        st.origin_x = ox;
        st.origin_y = oy;
        st.start_us = clock.frame_time();
        st.active = true;
        // Deterministic fast PRNG (zero extra crate needed)
        let mut seed = (st.start_us as u64).wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut next_f64 = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 11) as f64) / ((1u64 << 53) as f64)
        };
        st.sparkles.clear();
        for _ in 0..64 {
            st.sparkles.push(Sparkle {
                angle: next_f64() * std::f64::consts::TAU,
                dist_frac: 0.08 + next_f64() * 0.92,
                size: 0.7 + next_f64() * 0.9,
                phase: next_f64() * std::f64::consts::TAU,
            });
        }
        self.ripple_area.queue_draw();
    }

    pub fn update(&self, state: &MediaState) {
        if state.has_player() {
            self.title_label.set_label(&state.title);
            self.artist_label.set_label(if state.artist.is_empty() {
                &state.player_name
            } else {
                &state.artist
            });
            self.player_badge.set_label(&state.player_name);
            if state.is_playing {
                self.play_btn.set_label("⏸");
                self.play_btn.remove_css_class("paused");
            } else {
                self.play_btn.set_label("▶");
                self.play_btn.add_css_class("paused");
            }

            {
                let mut sq = self.squiggle.borrow_mut();
                sq.is_playing = state.is_playing;
                if state.length_sec > 0.0 {
                    sq.progress = state.progress();
                }
            }
            self.squiggle_area.queue_draw();

            let mins = (state.position_sec as u64) / 60;
            let secs = (state.position_sec as u64) % 60;
            self.time_label.set_label(&format!("{mins}:{secs:02}"));

            let mut last_art = self.last_art_url.borrow_mut();
            if *last_art != state.art_url {
                *last_art = state.art_url.clone();
                if let Some(path) = state.art_url.strip_prefix("file://") {
                    self.art_picture.set_filename(Some(path));
                    self.art_picture.set_visible(true);
                    self.art_fallback.set_visible(false);
                } else {
                    self.art_picture.set_visible(false);
                    self.art_fallback.set_visible(true);
                }
            }
        }
    }
}
