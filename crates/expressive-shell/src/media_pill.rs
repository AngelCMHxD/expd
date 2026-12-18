use crate::cairo_helpers;
use crate::media_shade::{apply_player_icon, resolve_player_icon_name};
use expressive_core::config::MotionConfig;
use expressive_core::desktop::AppCatalog;
use expressive_core::mpris::{MediaCommand, MediaState};
use expressive_core::theme::{Palette, Rgb};
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use tokio::sync::mpsc;

const PILL_HEIGHT: f64 = 24.0;
const MAX_PILL_WIDTH: f64 = 184.0;
const LEFT_ICON_PAD: f64 = 4.0;
const ICON_SLOT: f64 = 18.0;
const TEXT_LEFT: f64 = LEFT_ICON_PAD + ICON_SLOT + 6.0; // 28px
const TEXT_RIGHT_PAD: f64 = 10.0;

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

#[derive(Clone, Copy)]
struct PillPalette {
    primary: Rgb,
    on_primary: Rgb,
    primary_container: Rgb,
    on_primary_container: Rgb,
    surface_low: Rgb,
    on_surface: Rgb,
}

impl PillPalette {
    fn from_palette(p: &Palette) -> Self {
        Self {
            primary: p.primary_rgb,
            on_primary: p.on_primary_rgb,
            primary_container: Rgb::from_hex(&p.primary_container, (0, 80, 69)),
            on_primary_container: Rgb::from_hex(&p.on_primary_container, (156, 242, 224)),
            surface_low: Rgb::from_hex(&p.surface_container_low, (22, 29, 27)),
            on_surface: p.on_surface_rgb,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MarqueePhase {
    Idle,
    PauseStart,
    ScrollOut,
    PauseEnd,
    ScrollBack,
    PauseLoop,
    Resetting,
}

struct MediaPillState {
    has_player: bool,
    is_playing: bool,
    shade_open: bool,
    viz_enabled: bool,
    title: String,
    text_width: f64,
    has_app_icon: bool,
    last_player_key: (String, String),
    spectrum: [f32; 24],

    hovered: bool,
    hover_x: f64,
    pressed_body: bool,
    pressed_play: bool,

    // Smoothly animated properties
    viz_alpha: Spring,
    play_btn_scale: Spring,
    pill_scale: Spring,
    open_mix: Spring,
    playing_mix: Spring,
    hover_mix: Spring,

    // Hover marquee state
    marquee_phase: MarqueePhase,
    marquee_elapsed: f64,
    scroll_x: f64,
    reset_start_x: f64,

    colors: PillPalette,
    font_sans: String,
    motion: MotionConfig,
    last_us: Option<i64>,
    tick_running: bool,
}

impl MediaPillState {
    fn target_pill_width(&self) -> f64 {
        if !self.has_player || self.title.is_empty() {
            return 0.0;
        }
        (TEXT_LEFT + self.text_width + TEXT_RIGHT_PAD).clamp(84.0, MAX_PILL_WIDTH)
    }

    fn text_clip_width(&self, pill_w: f64) -> f64 {
        (pill_w - TEXT_LEFT - TEXT_RIGHT_PAD).max(1.0)
    }

    fn overflow(&self, pill_w: f64) -> f64 {
        (self.text_width - self.text_clip_width(pill_w)).max(0.0)
    }
}

/// TopBar media pill with real player app icon, hover-to-play/pause icon morph,
/// adaptive 24-band FFT visualizer, and soft-edge hover marquee (no ellipsis).
pub struct TopBarMediaPill {
    pub root: gtk4::Overlay,
    canvas: gtk4::DrawingArea,
    app_icon: gtk4::Image,
    st: Rc<RefCell<MediaPillState>>,
    catalog: Rc<AppCatalog>,
}

impl TopBarMediaPill {
    pub fn new(
        palette: &Palette,
        motion: MotionConfig,
        font_sans: &str,
        catalog: Rc<AppCatalog>,
        media_cmd_tx: mpsc::UnboundedSender<MediaCommand>,
        on_toggle_shade: impl Fn() + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Overlay::builder()
            .hexpand(false)
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();
        root.set_cursor_from_name(Some("pointer"));

        let canvas = gtk4::DrawingArea::builder()
            .content_width(140)
            .content_height(PILL_HEIGHT as i32)
            .hexpand(false)
            .vexpand(false)
            .build();

        // Crisp 15x15 player app icon overlaid at (5.5, 4.5) inside the 18x18 left slot;
        // hides on hover so the circular Play/Pause button takes over cleanly.
        let app_icon = gtk4::Image::builder()
            .pixel_size(15)
            .width_request(15)
            .height_request(15)
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Center)
            .margin_start(6)
            .can_target(false)
            .visible(false)
            .build();

        root.set_child(Some(&canvas));
        root.add_overlay(&app_icon);

        let st = Rc::new(RefCell::new(MediaPillState {
            has_player: false,
            is_playing: false,
            shade_open: false,
            viz_enabled: true,
            title: String::new(),
            text_width: 0.0,
            has_app_icon: false,
            last_player_key: (String::new(), String::new()),
            spectrum: [0.0; 24],
            hovered: false,
            hover_x: 0.0,
            pressed_body: false,
            pressed_play: false,
            viz_alpha: Spring::new(0.0),
            play_btn_scale: Spring::new(1.0),
            pill_scale: Spring::new(1.0),
            open_mix: Spring::new(0.0),
            playing_mix: Spring::new(0.0),
            hover_mix: Spring::new(0.0),
            marquee_phase: MarqueePhase::Idle,
            marquee_elapsed: 0.0,
            scroll_x: 0.0,
            reset_start_x: 0.0,
            colors: PillPalette::from_palette(palette),
            font_sans: font_sans.to_string(),
            motion,
            last_us: None,
            tick_running: false,
        }));

        let pill = Rc::new(Self {
            root,
            canvas,
            app_icon,
            st,
            catalog,
        });

        // Cairo Draw Handler
        {
            let st_draw = Rc::clone(&pill.st);
            pill.canvas.set_draw_func(move |_, cr, w, h| {
                let s = st_draw.borrow();
                draw_media_pill(cr, w as f64, h as f64, &s);
            });
        }

        // Hover tracking (morphs left icon -> play/pause + starts hover marquee)
        {
            let p = Rc::clone(&pill);
            let hov = gtk4::EventControllerMotion::new();
            let p_e = Rc::clone(&p);
            hov.connect_enter(move |_, x, _| {
                let (has_icon, should_tick) = {
                    let mut s = p_e.st.borrow_mut();
                    s.hovered = true;
                    s.hover_x = x;
                    s.hover_mix.target = 1.0;
                    let w = p_e.canvas.width().max(1) as f64;
                    if s.overflow(w) > 2.0 {
                        s.marquee_phase = MarqueePhase::PauseStart;
                        s.marquee_elapsed = 0.0;
                    }
                    (s.has_app_icon, true)
                };
                if has_icon {
                    p_e.app_icon.set_visible(false);
                }
                if should_tick {
                    p_e.ensure_tick();
                }
            });
            let p_m = Rc::clone(&p);
            hov.connect_motion(move |_, x, _| {
                p_m.st.borrow_mut().hover_x = x;
            });
            let p_l = Rc::clone(&p);
            hov.connect_leave(move |_| {
                let has_icon = {
                    let mut s = p_l.st.borrow_mut();
                    s.hovered = false;
                    s.pressed_body = false;
                    s.pressed_play = false;
                    s.hover_mix.target = 0.0;
                    s.pill_scale.target = 1.0;
                    s.play_btn_scale.target = 1.0;
                    if s.scroll_x > 0.5 {
                        s.reset_start_x = s.scroll_x;
                        s.marquee_phase = MarqueePhase::Resetting;
                        s.marquee_elapsed = 0.0;
                    } else {
                        s.marquee_phase = MarqueePhase::Idle;
                        s.scroll_x = 0.0;
                    }
                    s.has_app_icon
                };
                if has_icon {
                    p_l.app_icon.set_visible(true);
                }
                p_l.ensure_tick();
            });
            pill.root.add_controller(hov);
        }

        // Left-click: left 24px play button toggles playback, rest of pill toggles MediaShade
        {
            let p = Rc::clone(&pill);
            let tx = media_cmd_tx.clone();
            let click = gtk4::GestureClick::builder().button(1).build();
            let p_p = Rc::clone(&p);
            click.connect_pressed(move |_, _, x, _| {
                {
                    let mut s = p_p.st.borrow_mut();
                    if x <= LEFT_ICON_PAD + ICON_SLOT + 2.0 {
                        s.pressed_play = true;
                        s.play_btn_scale.target = 0.88;
                    } else {
                        s.pressed_body = true;
                        s.pill_scale.target = 0.95;
                    }
                }
                p_p.ensure_tick();
            });
            let p_r = Rc::clone(&p);
            click.connect_released(move |_, _, x, _| {
                let was_play = {
                    let mut s = p_r.st.borrow_mut();
                    let wp = s.pressed_play;
                    s.pressed_play = false;
                    s.pressed_body = false;
                    s.play_btn_scale.target = 1.0;
                    s.pill_scale.target = 1.0;
                    wp
                };
                p_r.ensure_tick();
                if was_play && x <= LEFT_ICON_PAD + ICON_SLOT + 4.0 {
                    let _ = tx.send(MediaCommand::TogglePlay);
                } else {
                    on_toggle_shade();
                }
            });
            pill.root.add_controller(click);
        }

        // Right-click anywhere on pill toggles play/pause
        {
            let rclick = gtk4::GestureClick::builder().button(3).build();
            rclick.connect_released(move |_, _, _, _| {
                let _ = media_cmd_tx.send(MediaCommand::TogglePlay);
            });
            pill.root.add_controller(rclick);
        }

        pill
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.st.borrow_mut().colors = PillPalette::from_palette(palette);
        self.canvas.queue_draw();
    }

    pub fn set_shade_open(self: &Rc<Self>, open: bool) {
        {
            let mut s = self.st.borrow_mut();
            s.shade_open = open;
            s.open_mix.target = if open { 1.0 } else { 0.0 };
        }
        self.ensure_tick();
    }

    pub fn set_viz_enabled(self: &Rc<Self>, enabled: bool) {
        {
            let mut s = self.st.borrow_mut();
            s.viz_enabled = enabled;
            let show_viz = s.is_playing && enabled;
            s.viz_alpha.target = if show_viz { 1.0 } else { 0.0 };
        }
        self.ensure_tick();
    }

    pub fn update_spectrum(&self, bands: &[f32; 24]) {
        let mut s = self.st.borrow_mut();
        s.spectrum = *bands;
        let visible = s.viz_alpha.val > 0.01 && self.canvas.is_mapped();
        drop(s);
        if visible {
            self.canvas.queue_draw();
        }
    }

    pub fn update_media(self: &Rc<Self>, state: &MediaState) {
        let has = state.has_player();
        self.root.set_visible(has);
        if !has {
            let mut s = self.st.borrow_mut();
            s.has_player = false;
            s.is_playing = false;
            s.title.clear();
            return;
        }

        let (need_icon_refresh, desired_w, show_icon_now) = {
            let mut s = self.st.borrow_mut();
            s.has_player = true;
            s.is_playing = state.is_playing;
            s.playing_mix.target = if state.is_playing { 1.0 } else { 0.0 };
            s.viz_alpha.target = if state.is_playing && s.viz_enabled {
                1.0
            } else {
                0.0
            };

            if s.title != state.title {
                s.title = state.title.clone();
                s.text_width = measure_title_width(&s.font_sans, &s.title);
                s.scroll_x = 0.0;
                if s.hovered {
                    let w = s.target_pill_width();
                    s.marquee_phase = if s.overflow(w) > 2.0 {
                        MarqueePhase::PauseStart
                    } else {
                        MarqueePhase::Idle
                    };
                    s.marquee_elapsed = 0.0;
                } else {
                    s.marquee_phase = MarqueePhase::Idle;
                }
            }

            let key = (state.desktop_entry.clone(), state.player_name.clone());
            let icon_changed = s.last_player_key != key;
            if icon_changed {
                s.last_player_key = key;
            }
            let w = s.target_pill_width().round() as i32;
            (icon_changed, w, s.has_app_icon && !s.hovered)
        };

        if need_icon_refresh {
            let icon =
                resolve_player_icon_name(&state.desktop_entry, &state.player_name, &self.catalog);
            let ok = apply_player_icon(&self.app_icon, icon.as_deref());
            let mut s = self.st.borrow_mut();
            s.has_app_icon = ok;
            self.app_icon.set_visible(ok && !s.hovered);
        } else {
            self.app_icon.set_visible(show_icon_now);
        }

        if self.canvas.content_width() != desired_w {
            self.canvas.set_content_width(desired_w);
        }
        self.canvas.queue_draw();
        self.ensure_tick();
    }

    fn ensure_tick(self: &Rc<Self>) {
        {
            let mut s = self.st.borrow_mut();
            if s.tick_running {
                return;
            }
            s.tick_running = true;
            s.last_us = None;
        }
        let p = Rc::clone(self);
        self.canvas.add_tick_callback(move |_, clock| {
            let now_us = clock.frame_time();
            let moving = {
                let mut s = p.st.borrow_mut();
                let dt = match s.last_us {
                    Some(prev) => ((now_us - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                s.last_us = Some(now_us);

                let pop_k = s.motion.pop_stiffness;
                let pop_d = s.motion.pop_damping_ratio;
                let mut any = false;

                any |= s.viz_alpha.step(dt, 280.0, 0.95, 0.004);
                any |= s.open_mix.step(dt, 480.0, 0.95, 0.004);
                any |= s.playing_mix.step(dt, 480.0, 0.95, 0.004);
                any |= s.hover_mix.step(dt, 480.0, 0.95, 0.004);
                any |= s.play_btn_scale.step(dt, pop_k, pop_d, 0.002);
                any |= s.pill_scale.step(dt, pop_k, pop_d, 0.002);

                // Hover marquee animation (exact timings from `TopBarMediaPill.qml`)
                let pill_w = p.canvas.width().max(1) as f64;
                let overflow = s.overflow(pill_w);
                match s.marquee_phase {
                    MarqueePhase::Idle => {}
                    MarqueePhase::PauseStart => {
                        s.marquee_elapsed += dt;
                        if s.marquee_elapsed >= 0.40 {
                            s.marquee_phase = MarqueePhase::ScrollOut;
                            s.marquee_elapsed = 0.0;
                        }
                        any = true;
                    }
                    MarqueePhase::ScrollOut => {
                        let dur = (overflow * 0.032).max(1.2);
                        s.marquee_elapsed += dt;
                        let t = (s.marquee_elapsed / dur).clamp(0.0, 1.0);
                        let ease = 0.5 - 0.5 * (t * std::f64::consts::PI).cos(); // InOutSine
                        s.scroll_x = overflow * ease;
                        if t >= 1.0 {
                            s.marquee_phase = MarqueePhase::PauseEnd;
                            s.marquee_elapsed = 0.0;
                        }
                        any = true;
                    }
                    MarqueePhase::PauseEnd => {
                        s.marquee_elapsed += dt;
                        if s.marquee_elapsed >= 0.90 {
                            s.marquee_phase = MarqueePhase::ScrollBack;
                            s.marquee_elapsed = 0.0;
                        }
                        any = true;
                    }
                    MarqueePhase::ScrollBack => {
                        let dur = (overflow * 0.022).max(0.9);
                        s.marquee_elapsed += dt;
                        let t = (s.marquee_elapsed / dur).clamp(0.0, 1.0);
                        let ease = 0.5 - 0.5 * (t * std::f64::consts::PI).cos();
                        s.scroll_x = overflow * (1.0 - ease);
                        if t >= 1.0 {
                            s.marquee_phase = MarqueePhase::PauseLoop;
                            s.marquee_elapsed = 0.0;
                        }
                        any = true;
                    }
                    MarqueePhase::PauseLoop => {
                        s.marquee_elapsed += dt;
                        if s.marquee_elapsed >= 0.50 {
                            s.marquee_phase = MarqueePhase::PauseStart;
                            s.marquee_elapsed = 0.0;
                        }
                        any = true;
                    }
                    MarqueePhase::Resetting => {
                        s.marquee_elapsed += dt;
                        let t = (s.marquee_elapsed / 0.32).clamp(0.0, 1.0);
                        let ease = 1.0 - (1.0 - t).powi(3); // OutCubic
                        s.scroll_x = s.reset_start_x * (1.0 - ease);
                        if t >= 1.0 {
                            s.scroll_x = 0.0;
                            s.marquee_phase = MarqueePhase::Idle;
                        } else {
                            any = true;
                        }
                    }
                }

                if !any {
                    s.tick_running = false;
                }
                any
            };
            p.canvas.queue_draw();
            if moving {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }
}

fn measure_title_width(font_sans: &str, text: &str) -> f64 {
    let Ok(surf) = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 1, 1) else {
        return text.len() as f64 * 6.5;
    };
    let Ok(cr) = gtk4::cairo::Context::new(&surf) else {
        return text.len() as f64 * 6.5;
    };
    cr.select_font_face(
        font_sans,
        gtk4::cairo::FontSlant::Normal,
        gtk4::cairo::FontWeight::Bold,
    );
    cr.set_font_size(11.0);
    cr.text_extents(text)
        .map(|e| e.x_advance())
        .unwrap_or(text.len() as f64 * 6.5)
}

fn lerp_rgb(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    Rgb {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
    }
}

fn draw_media_pill(cr: &gtk4::cairo::Context, w: f64, h: f64, s: &MediaPillState) {
    if w < 10.0 || h < 8.0 || !s.has_player {
        return;
    }

    let c = s.colors;
    let open_t = s.open_mix.val.clamp(0.0, 1.0);
    let play_t = s.playing_mix.val.clamp(0.0, 1.0);

    // Pill background color: paused -> surface_low, playing -> primary_container, open -> primary
    let closed_bg = lerp_rgb(c.surface_low, c.primary_container, play_t);
    let bg = lerp_rgb(closed_bg, c.primary, open_t);

    // Pill border color & alpha
    let closed_border = lerp_rgb(c.on_surface, c.primary, play_t);
    let closed_ba = 0.28 + (0.35 - 0.28) * play_t;
    let border = lerp_rgb(closed_border, c.primary, open_t);
    let border_a = closed_ba + (1.0 - closed_ba) * open_t;

    // Text color
    let closed_fg = lerp_rgb(c.on_surface, c.on_primary_container, play_t);
    let fg = lerp_rgb(closed_fg, c.on_primary, open_t);

    let _ = cr.save();
    let sc = s.pill_scale.val.clamp(0.88, 1.05);
    if (sc - 1.0).abs() > 0.001 {
        cr.translate(w * 0.5, h * 0.5);
        cr.scale(sc, sc);
        cr.translate(-w * 0.5, -h * 0.5);
    }

    // 1. Pill background fill + clip to capsule
    let _ = cr.save();
    cairo_helpers::rounded_rect(cr, 0.5, 0.5, w - 1.0, h - 1.0, (h - 1.0) * 0.5);
    cr.set_source_rgb(bg.r, bg.g, bg.b);
    let _ = cr.fill_preserve();
    cr.clip();

    // 2. Real-time adaptive FFT audio visualizer behind pill content
    if s.viz_alpha.val > 0.01 && w >= 24.0 {
        let pad_x = 6.0;
        let usable_w = w - pad_x * 2.0;
        let step = 4.5;
        let bar_w = 2.2;
        let count = ((usable_w / step).floor() as usize).max(4);
        let total_w = (count - 1) as f64 * step + bar_w;
        let start_x = (w - total_w) * 0.5;
        let max_h = h - 6.0;

        let bar_col = lerp_rgb(c.primary, c.on_primary, open_t);
        let bar_a = (0.28 + (0.24 - 0.28) * open_t) * s.viz_alpha.val.clamp(0.0, 1.0);
        cr.set_source_rgba(bar_col.r, bar_col.g, bar_col.b, bar_a);

        for i in 0..count {
            let pos = if count > 1 {
                (i as f64 / (count - 1) as f64) * 23.0
            } else {
                0.0
            };
            let lo = pos.floor() as usize;
            let hi = (lo + 1).min(23);
            let frac = pos - lo as f64;
            let val = (s.spectrum[lo] as f64 * (1.0 - frac) + s.spectrum[hi] as f64 * frac)
                .clamp(0.0, 1.0);
            let bh = (max_h * (0.12 + 0.88 * val)).max(2.5);
            let bx = start_x + i as f64 * step;
            let by = h - 3.0 - bh;
            cairo_helpers::rounded_rect(cr, bx, by, bar_w, bh, 1.1);
            let _ = cr.fill();
        }
    }

    // 3. Left 18x18 icon slot (shows Play/Pause circle on hover, or 󰎆 fallback if no app icon)
    let ic_cx = LEFT_ICON_PAD + ICON_SLOT * 0.5;
    let ic_cy = h * 0.5;
    if s.hover_mix.val > 0.02 {
        let _ = cr.save();
        let bsc = s.play_btn_scale.val.clamp(0.75, 1.1);
        cr.translate(ic_cx, ic_cy);
        cr.scale(bsc, bsc);

        let is_bright = s.shade_open || s.is_playing;
        let circle_rgb = if is_bright {
            if s.shade_open {
                c.on_primary
            } else {
                c.primary
            }
        } else {
            c.on_surface
        };
        let glyph_rgb = if is_bright {
            if s.shade_open {
                c.primary
            } else {
                c.on_primary
            }
        } else {
            c.surface_low
        };

        let ha = s.hover_mix.val.clamp(0.0, 1.0);
        cr.set_source_rgba(circle_rgb.r, circle_rgb.g, circle_rgb.b, ha);
        cr.arc(0.0, 0.0, 9.0, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();

        let glyph = if s.is_playing { "󰏤" } else { "󰐊" };
        cr.select_font_face(
            "JetBrainsMono Nerd Font",
            gtk4::cairo::FontSlant::Normal,
            gtk4::cairo::FontWeight::Normal,
        );
        cr.set_font_size(11.0);
        if let Ok(ext) = cr.text_extents(glyph) {
            let tx = -ext.x_bearing() - ext.width() * 0.5;
            let ty = -ext.y_bearing() - ext.height() * 0.5;
            cr.set_source_rgba(glyph_rgb.r, glyph_rgb.g, glyph_rgb.b, ha);
            cr.move_to(tx, ty);
            let _ = cr.show_text(glyph);
        }
        let _ = cr.restore();
    } else if !s.has_app_icon {
        cr.select_font_face(
            "JetBrainsMono Nerd Font",
            gtk4::cairo::FontSlant::Normal,
            gtk4::cairo::FontWeight::Normal,
        );
        cr.set_font_size(12.0);
        if let Ok(ext) = cr.text_extents("󰎆") {
            let tx = ic_cx - ext.x_bearing() - ext.width() * 0.5;
            let ty = ic_cy - ext.y_bearing() - ext.height() * 0.5;
            cr.set_source_rgb(fg.r, fg.g, fg.b);
            cr.move_to(tx, ty);
            let _ = cr.show_text("󰎆");
        }
    }

    // 4. Clipped scrolling marquee title with soft left & right edge fades (NO ellipsis!)
    let clip_w = s.text_clip_width(w);
    let overflow = s.overflow(w);
    let _ = cr.save();
    cr.rectangle(TEXT_LEFT, 0.0, clip_w, h);
    cr.clip();

    cr.select_font_face(
        &s.font_sans,
        gtk4::cairo::FontSlant::Normal,
        gtk4::cairo::FontWeight::Bold,
    );
    cr.set_font_size(11.0);
    if let Ok(ext) = cr.text_extents(&s.title) {
        let ty = h * 0.5 - ext.y_bearing() - ext.height() * 0.5;
        cr.set_source_rgb(fg.r, fg.g, fg.b);
        cr.move_to(TEXT_LEFT - s.scroll_x, ty);
        let _ = cr.show_text(&s.title);
    }

    // Soft 16px left-edge fade when scrolled
    if s.scroll_x > 1.0 {
        let fa = ((s.scroll_x - 1.0) / 8.0).clamp(0.0, 1.0);
        let g = gtk4::cairo::LinearGradient::new(TEXT_LEFT, 0.0, TEXT_LEFT + 16.0, 0.0);
        g.add_color_stop_rgba(0.0, bg.r, bg.g, bg.b, fa);
        g.add_color_stop_rgba(1.0, bg.r, bg.g, bg.b, 0.0);
        let _ = cr.set_source(&g);
        cr.rectangle(TEXT_LEFT, 0.0, 16.0, h);
        let _ = cr.fill();
    }

    // Soft 22px right-edge fade when overflowing
    if overflow > 2.0 && s.scroll_x < overflow - 1.0 {
        let fa = ((overflow - 1.0 - s.scroll_x) / 8.0).clamp(0.0, 1.0);
        let rx = TEXT_LEFT + clip_w;
        let g = gtk4::cairo::LinearGradient::new(rx - 22.0, 0.0, rx, 0.0);
        g.add_color_stop_rgba(0.0, bg.r, bg.g, bg.b, 0.0);
        g.add_color_stop_rgba(1.0, bg.r, bg.g, bg.b, fa);
        let _ = cr.set_source(&g);
        cr.rectangle(rx - 22.0, 0.0, 22.0, h);
        let _ = cr.fill();
    }
    let _ = cr.restore();

    let _ = cr.restore(); // pop pill clip

    // 5. Crisp 1px pill border
    cairo_helpers::rounded_rect(cr, 0.5, 0.5, w - 1.0, h - 1.0, (h - 1.0) * 0.5);
    cr.set_source_rgba(border.r, border.g, border.b, border_a);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    let _ = cr.restore();
}
