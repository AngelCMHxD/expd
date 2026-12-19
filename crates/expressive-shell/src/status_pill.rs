use crate::cairo_helpers;
use crate::icons;
use expressive_core::audio::AudioState;
use expressive_core::bluetooth::BluetoothState;
use expressive_core::config::MotionConfig;
use expressive_core::network::NetworkState;
use expressive_core::theme::{Palette, Rgb};
use expressive_core::upower::BatteryState;
use gtk4::cairo;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

const CANVAS_H: f64 = 16.0;
const EDGE_PAD: f64 = 1.0;
const ICON_GAP: f64 = 8.5;

const MIC_W: f64 = 12.0;
const WIFI_W: f64 = 15.0;
const ETH_W: f64 = 14.0;
const BT_IDLE_W: f64 = 8.6;
const BT_CONN_W: f64 = 13.6;
const VOL_W: f64 = 14.0;
const BAT_W: f64 = 27.0;

#[derive(Clone, Copy)]
struct Spring1D {
    val: f64,
    vel: f64,
    target: f64,
}

impl Spring1D {
    fn new(v: f64) -> Self {
        Self {
            val: v,
            vel: 0.0,
            target: v,
        }
    }

    fn set_target(&mut self, t: f64) {
        self.target = t;
    }

    fn snap(&mut self, v: f64) {
        self.val = v;
        self.vel = 0.0;
        self.target = v;
    }

    fn step(&mut self, dt: f64, stiffness: f64, damping_ratio: f64) -> bool {
        let damping = 2.0 * damping_ratio * stiffness.sqrt();
        let diff = self.val - self.target;
        let acc = -stiffness * diff - damping * self.vel;
        self.vel += acc * dt;
        self.val += self.vel * dt;
        if (self.val - self.target).abs() < 0.002 && self.vel.abs() < 0.01 {
            self.val = self.target;
            self.vel = 0.0;
            false
        } else {
            true
        }
    }
}

struct StatusPillState {
    // Live data
    ethernet_connected: bool,
    wifi_enabled: bool,
    wifi_connected: bool,
    wifi_strength: u8,
    active_ssid: String,

    bt_powered: bool,
    bt_connected: bool,
    bt_connected_name: String,

    volume: f64,
    muted: bool,
    mic_muted: bool,

    has_battery: bool,
    bat_percent: u32,
    bat_charging: bool,

    active_pill: bool,

    // Theme colors
    fg: Rgb,
    primary: Rgb,
    on_primary: Rgb,
    error: Rgb,

    // Motion parameters
    morph_stiffness: f64,
    morph_damping: f64,

    // Animated properties
    mic_vis: Spring1D,
    bt_vis: Spring1D,
    bt_conn: Spring1D,
    bat_vis: Spring1D,
    bat_fill: Spring1D,
    active_t: Spring1D,

    last_frame_us: Option<i64>,
    ticking: bool,
    current_width: i32,
}

impl StatusPillState {
    fn new(palette: &Palette, motion: &MotionConfig) -> Self {
        Self {
            ethernet_connected: false,
            wifi_enabled: true,
            wifi_connected: false,
            wifi_strength: 0,
            active_ssid: String::new(),

            bt_powered: false,
            bt_connected: false,
            bt_connected_name: String::new(),

            volume: 0.5,
            muted: false,
            mic_muted: false,

            has_battery: false,
            bat_percent: 100,
            bat_charging: false,

            active_pill: false,

            fg: palette.on_surface_rgb,
            primary: palette.primary_rgb,
            on_primary: palette.on_primary_rgb,
            error: Rgb::from_hex(&palette.error, (255, 180, 171)),

            morph_stiffness: motion.morph_stiffness.max(120.0),
            morph_damping: motion.morph_damping_ratio.clamp(0.45, 1.2),

            mic_vis: Spring1D::new(0.0),
            bt_vis: Spring1D::new(0.0),
            bt_conn: Spring1D::new(0.0),
            bat_vis: Spring1D::new(0.0),
            bat_fill: Spring1D::new(1.0),
            active_t: Spring1D::new(0.0),

            last_frame_us: None,
            ticking: false,
            current_width: 0,
        }
    }

    fn net_width(&self) -> f64 {
        if self.ethernet_connected {
            ETH_W
        } else {
            WIFI_W
        }
    }

    fn bt_width(&self) -> f64 {
        let t = self.bt_conn.val.clamp(0.0, 1.0);
        BT_IDLE_W + (BT_CONN_W - BT_IDLE_W) * t
    }

    fn layout_width(&self) -> f64 {
        let mic_t = self.mic_vis.val.clamp(0.0, 1.0);
        let bt_t = self.bt_vis.val.clamp(0.0, 1.0);
        let bat_t = self.bat_vis.val.clamp(0.0, 1.0);

        let mut w = EDGE_PAD * 2.0;
        // Optional mic-muted icon before Wi-Fi
        w += mic_t * (MIC_W + ICON_GAP);
        // Always-shown network icon
        w += self.net_width();
        // Optional Bluetooth icon
        w += bt_t * (ICON_GAP + self.bt_width());
        // Always-shown Volume icon
        w += ICON_GAP + VOL_W;
        // Optional Battery icon
        w += bat_t * (ICON_GAP + BAT_W);
        w
    }

    fn tooltip_summary(&self) -> String {
        let mut parts = Vec::new();
        if self.ethernet_connected {
            parts.push("Ethernet".to_string());
        } else if !self.wifi_enabled {
            parts.push("Wi-Fi Off".to_string());
        } else if self.wifi_connected {
            if !self.active_ssid.is_empty() {
                parts.push(format!("{} ({}%)", self.active_ssid, self.wifi_strength));
            } else {
                parts.push(format!("Wi-Fi {}%", self.wifi_strength));
            }
        } else {
            parts.push("Wi-Fi Disconnected".to_string());
        }

        if self.bt_powered {
            if self.bt_connected && !self.bt_connected_name.is_empty() {
                parts.push(format!("BT: {}", self.bt_connected_name));
            } else {
                parts.push("Bluetooth On".to_string());
            }
        }

        if self.muted || self.volume <= 0.005 {
            parts.push("Muted".to_string());
        } else {
            parts.push(format!("Vol {}%", (self.volume * 100.0).round() as u32));
        }

        if self.mic_muted {
            parts.push("Mic Muted".to_string());
        }

        if self.has_battery {
            parts.push(format!(
                "Battery {}%{}",
                self.bat_percent,
                if self.bat_charging { " (Charging)" } else { "" }
            ));
        }

        parts.join("  ·  ")
    }
}

pub struct TopBarStatusPill {
    pub button: gtk4::Button,
    area: gtk4::DrawingArea,
    state: Rc<RefCell<StatusPillState>>,
}

impl TopBarStatusPill {
    pub fn new(
        palette: &Palette,
        motion: MotionConfig,
        on_toggle_qs: Box<dyn Fn()>,
    ) -> Rc<Self> {
        let state = Rc::new(RefCell::new(StatusPillState::new(palette, &motion)));
        let init_w = state.borrow().layout_width().ceil() as i32;
        state.borrow_mut().current_width = init_w;

        let area = gtk4::DrawingArea::builder()
            .content_width(init_w)
            .content_height(CANVAS_H as i32)
            .valign(gtk4::Align::Center)
            .build();

        {
            let st = Rc::clone(&state);
            area.set_draw_func(move |_area, cr, _w, h| {
                let s = st.borrow();
                draw_status_icons(cr, &s, h as f64);
            });
        }

        let button = gtk4::Button::builder()
            .child(&area)
            .css_classes(["topbar-pill", "status-pill"])
            .hexpand(false)
            .valign(gtk4::Align::Center)
            .build();
        button.set_cursor_from_name(Some("pointer"));
        button.connect_clicked(move |_| on_toggle_qs());

        let this = Rc::new(Self {
            button,
            area,
            state,
        });
        this.refresh_tooltip();
        this
    }

    fn ensure_tick(&self) {
        {
            let mut s = self.state.borrow_mut();
            if s.ticking {
                return;
            }
            s.ticking = true;
            s.last_frame_us = None;
        }

        let st = Rc::clone(&self.state);
        self.area.add_tick_callback(move |area, clock| {
            let now = clock.frame_time();
            let mut s = st.borrow_mut();
            let dt = match s.last_frame_us {
                Some(prev) => ((now - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                None => 1.0 / 60.0,
            };
            s.last_frame_us = Some(now);

            let k = s.morph_stiffness;
            let d = s.morph_damping;

            let mut active = false;
            active |= s.mic_vis.step(dt, k, d);
            active |= s.bt_vis.step(dt, k, d);
            active |= s.bt_conn.step(dt, k, d);
            active |= s.bat_vis.step(dt, k, d);
            active |= s.bat_fill.step(dt, k * 0.7, 0.95);
            active |= s.active_t.step(dt, 420.0, 1.0);

            let desired_w = s.layout_width().ceil() as i32;
            let width_changed = desired_w != s.current_width;
            if width_changed {
                s.current_width = desired_w;
            }

            if !active {
                s.ticking = false;
                s.last_frame_us = None;
            }
            drop(s);

            if width_changed {
                area.set_content_width(desired_w);
            }
            area.queue_draw();

            if active {
                gtk4::glib::ControlFlow::Continue
            } else {
                gtk4::glib::ControlFlow::Break
            }
        });
    }

    fn refresh_tooltip(&self) {
        let tip = self.state.borrow().tooltip_summary();
        self.button.set_tooltip_text(Some(&tip));
    }

    pub fn update_palette(&self, palette: &Palette) {
        {
            let mut s = self.state.borrow_mut();
            s.fg = palette.on_surface_rgb;
            s.primary = palette.primary_rgb;
            s.on_primary = palette.on_primary_rgb;
            s.error = Rgb::from_hex(&palette.error, (255, 180, 171));
        }
        self.area.queue_draw();
    }

    pub fn set_active(&self, active: bool) {
        if active {
            self.button.add_css_class("active-pill");
        } else {
            self.button.remove_css_class("active-pill");
        }
        {
            let mut s = self.state.borrow_mut();
            s.active_pill = active;
            s.active_t.set_target(if active { 1.0 } else { 0.0 });
        }
        self.ensure_tick();
    }

    pub fn update_network(&self, state: &NetworkState) {
        let width_changed = {
            let mut s = self.state.borrow_mut();
            let prev_eth = s.ethernet_connected;
            s.ethernet_connected = state.ethernet_connected;
            s.wifi_enabled = state.wifi_enabled;
            s.wifi_connected = state.wifi_connected;
            s.wifi_strength = state.wifi_strength;
            s.active_ssid = state.active_ssid.clone();
            if prev_eth != state.ethernet_connected {
                let desired = s.layout_width().ceil() as i32;
                s.current_width = desired;
                Some(desired)
            } else {
                None
            }
        };
        if let Some(w) = width_changed {
            self.area.set_content_width(w);
        }
        self.area.queue_draw();
        self.refresh_tooltip();
    }

    pub fn update_bluetooth(&self, state: &BluetoothState) {
        {
            let mut s = self.state.borrow_mut();
            let connected = state.powered && !state.connected_name.is_empty();
            s.bt_powered = state.powered;
            s.bt_connected = connected;
            s.bt_connected_name = state.connected_name.clone();
            s.bt_vis.set_target(if state.powered { 1.0 } else { 0.0 });
            s.bt_conn.set_target(if connected { 1.0 } else { 0.0 });
        }
        self.ensure_tick();
        self.refresh_tooltip();
    }

    pub fn update_audio(&self, state: &AudioState) {
        {
            let mut s = self.state.borrow_mut();
            s.volume = state.volume;
            s.muted = state.muted;
            s.mic_muted = state.mic_muted;
            s.mic_vis.set_target(if state.mic_muted { 1.0 } else { 0.0 });
        }
        self.ensure_tick();
        self.refresh_tooltip();
    }

    pub fn update_battery(&self, state: &BatteryState) {
        {
            let mut s = self.state.borrow_mut();
            let first_reveal = !s.has_battery && state.has_battery;
            s.has_battery = state.has_battery;
            s.bat_percent = state.percent;
            s.bat_charging = state.charging;
            let frac = (state.percent as f64 / 100.0).clamp(0.0, 1.0);
            if first_reveal {
                s.bat_fill.snap(frac);
            } else {
                s.bat_fill.set_target(frac);
            }
            s.bat_vis.set_target(if state.has_battery { 1.0 } else { 0.0 });
        }
        self.ensure_tick();
        self.refresh_tooltip();
    }
}

fn draw_status_icons(cr: &cairo::Context, s: &StatusPillState, h: f64) {
    let cy = h * 0.5;
    let act = s.active_t.val.clamp(0.0, 1.0);
    let fg = icons::mix_rgb(s.fg, s.on_primary, act);
    let accent = icons::mix_rgb(s.primary, s.on_primary, act);
    let err = icons::mix_rgb(s.error, s.on_primary, act);

    let mut x = EDGE_PAD;

    // 1. Optional Mic Muted icon
    let mic_t = s.mic_vis.val.clamp(0.0, 1.0);
    if mic_t > 0.01 {
        let _ = cr.save();
        let slot_w = mic_t * MIC_W;
        let cx = x + slot_w * 0.5;
        cr.translate(cx, cy);
        let sc = 0.6 + 0.4 * mic_t;
        cr.scale(sc, sc);
        icons::draw_mic_centered(cr, err, true, mic_t);
        let _ = cr.restore();
        x += mic_t * (MIC_W + ICON_GAP);
    }

    // 2. Network icon (Wi-Fi or Ethernet)
    if s.ethernet_connected {
        let _ = cr.save();
        cr.translate(x + ETH_W * 0.5, cy);
        icons::draw_ethernet_centered(cr, fg, accent, 1.0);
        let _ = cr.restore();
        x += ETH_W;
    } else {
        let _ = cr.save();
        cr.translate(x + WIFI_W * 0.5, cy);
        icons::draw_wifi_centered(
            cr,
            fg,
            s.wifi_enabled,
            s.wifi_connected,
            s.wifi_strength,
            1.0,
        );
        let _ = cr.restore();
        x += WIFI_W;
    }

    // 3. Optional Bluetooth icon
    let bt_t = s.bt_vis.val.clamp(0.0, 1.0);
    if bt_t > 0.01 {
        x += bt_t * ICON_GAP;
        let bt_w = s.bt_width();
        let _ = cr.save();
        let cx = x + (bt_t * bt_w) * 0.5;
        cr.translate(cx, cy);
        let sc = 0.6 + 0.4 * bt_t;
        cr.scale(sc, sc);
        icons::draw_bluetooth_centered(cr, fg, accent, true, s.bt_conn.val.clamp(0.0, 1.0), bt_t);
        let _ = cr.restore();
        x += bt_t * bt_w;
    }

    // 4. Speaker / Volume icon
    x += ICON_GAP;
    {
        let _ = cr.save();
        cr.translate(x + VOL_W * 0.5, cy);
        icons::draw_volume_centered(cr, fg, err, s.volume, s.muted, 1.0);
        let _ = cr.restore();
    }
    x += VOL_W;

    // 5. Optional Battery icon (preserving the crisp rounded shell + colored inner fill look)
    let bat_t = s.bat_vis.val.clamp(0.0, 1.0);
    if bat_t > 0.01 {
        x += bat_t * ICON_GAP;
        let _ = cr.save();
        let bx = x;
        if bat_t < 0.999 {
            let cx = bx + (bat_t * BAT_W) * 0.5;
            cr.translate(cx, cy);
            let sc = 0.65 + 0.35 * bat_t;
            cr.scale(sc, sc);
            cr.translate(-BAT_W * 0.5, -cy);
        }
        draw_battery_icon(
            cr,
            if bat_t < 0.999 { 0.0 } else { bx },
            cy,
            fg,
            accent,
            s.bat_fill.val.clamp(0.0, 1.0),
            s.bat_percent,
            s.bat_charging,
            act,
            bat_t,
        );
        let _ = cr.restore();
    }
}

/// Crisp rounded-shell + proportional inner-fill Battery icon.
#[allow(clippy::too_many_arguments)]
fn draw_battery_icon(
    cr: &cairo::Context,
    x: f64,
    cy: f64,
    fg: Rgb,
    accent: Rgb,
    fill_frac: f64,
    percent: u32,
    charging: bool,
    active_t: f64,
    alpha: f64,
) {
    let body_w = 23.0;
    let body_h = 12.0;
    let bx = x + 0.7;
    let by = cy - body_h * 0.5;

    // Outer rounded battery shell
    cr.set_source_rgba(fg.r, fg.g, fg.b, 0.86 * alpha);
    cr.set_line_width(1.32);
    cairo_helpers::rounded_rect(cr, bx, by, body_w, body_h, 3.5);
    let _ = cr.stroke();

    // Positive terminal nub
    cairo_helpers::rounded_rect(cr, bx + body_w + 1.2, cy - 2.5, 2.0, 5.0, 1.0);
    let _ = cr.fill();

    // Inner fill bar
    let fill_w = ((body_w - 4.2) * fill_frac).max(1.8);
    let fill_col = if charging {
        let green = Rgb {
            r: 0.30,
            g: 0.85,
            b: 0.40,
        };
        icons::mix_rgb(green, fg, active_t * 0.15)
    } else if percent <= 20 {
        let low = Rgb {
            r: 1.0,
            g: 0.45,
            b: 0.42,
        };
        icons::mix_rgb(low, fg, active_t * 0.25)
    } else {
        accent
    };
    let fill_a = if charging || percent <= 20 { 0.95 } else { 0.92 } * alpha;
    cr.set_source_rgba(fill_col.r, fill_col.g, fill_col.b, fill_a);
    cairo_helpers::rounded_rect(cr, bx + 2.1, by + 2.1, fill_w, body_h - 4.2, 2.0);
    let _ = cr.fill();
}
