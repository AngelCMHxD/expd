use crate::cairo_helpers;
use expressive_core::audio::{AudioHandle, AudioState};
use expressive_core::backlight::{BacklightHandle, BacklightState};
use expressive_core::bluetooth::{BluetoothHandle, BluetoothState};
use expressive_core::network::{NetworkHandle, NetworkState};
use expressive_core::power_profiles::{PowerProfileHandle, PowerProfileState};
use expressive_core::theme::{Palette, Rgb};
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct SliderColors {
    primary: Rgb,
    track: Rgb,
}

pub struct A17Slider {
    pub root: gtk4::Overlay,
    value: Rc<Cell<f64>>,
    dragging: Rc<Cell<bool>>,
    muted: Rc<Cell<bool>>,
    colors: Rc<RefCell<SliderColors>>,
    area: gtk4::DrawingArea,
}

impl A17Slider {
    /// 1:1 Cairo port of `components/quicksettings/A17Slider.qml`
    /// (asymmetric outer/inner corner radii + detached vertical handle + flipping icon).
    pub fn new(
        icon: &str,
        initial: f64,
        palette: &Palette,
        on_change: impl Fn(f64) + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Overlay::new();
        root.set_hexpand(true);
        root.set_height_request(38);

        let value = Rc::new(Cell::new(initial.clamp(0.0, 1.0)));
        let dragging = Rc::new(Cell::new(false));
        let muted = Rc::new(Cell::new(false));
        let colors = Rc::new(RefCell::new(SliderColors {
            primary: palette.primary_rgb,
            track: palette.surface_high_rgb,
        }));

        let area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .content_height(38)
            .build();

        let right_icon = gtk4::Label::builder()
            .label(icon)
            .css_classes(["mono"])
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Center)
            .margin_end(12)
            .can_target(false)
            .build();

        let left_icon = gtk4::Label::builder()
            .label(icon)
            .css_classes(["mono"])
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Center)
            .margin_start(12)
            .can_target(false)
            .visible(false)
            .build();

        {
            let val = Rc::clone(&value);
            let mut_f = Rc::clone(&muted);
            let cols = Rc::clone(&colors);
            let r_ic = right_icon.clone();
            let l_ic = left_icon.clone();
            area.set_draw_func(move |_a, cr, width, height| {
                let w = width as f64;
                let h = height as f64;
                let v = val.get().clamp(0.0, 1.0);
                let is_muted = mut_f.get();
                let c = cols.borrow();

                let handle_w = 4.0;
                let gap = 5.0;
                let bar_h = 32.0;
                let bar_y = (h - bar_h) * 0.5;
                let min_x = handle_w * 0.5;
                let max_x = (w - handle_w * 0.5).max(min_x + 1.0);
                let handle_x = min_x + (max_x - min_x) * v;

                let active_rgb = if is_muted { c.track } else { c.primary };

                let left_w = (handle_x - handle_w * 0.5 - gap).max(0.0);
                if left_w > 1.5 {
                    cr.set_source_rgb(active_rgb.r, active_rgb.g, active_rgb.b);
                    cairo_helpers::asym_rect(cr, 0.0, bar_y, left_w, bar_h, 12.0, 4.0);
                    let _ = cr.fill();
                }

                cr.set_source_rgb(active_rgb.r, active_rgb.g, active_rgb.b);
                cairo_helpers::rounded_rect(
                    cr,
                    handle_x - handle_w * 0.5,
                    1.0,
                    handle_w,
                    h - 2.0,
                    2.0,
                );
                let _ = cr.fill();

                let right_x = handle_x + handle_w * 0.5 + gap;
                let right_w = (w - right_x).max(0.0);
                if right_w > 1.5 {
                    cr.set_source_rgb(c.track.r, c.track.g, c.track.b);
                    cairo_helpers::asym_rect(cr, right_x, bar_y, right_w, bar_h, 4.0, 12.0);
                    let _ = cr.fill();
                }

                let icon_on_left = right_w < 36.0;
                r_ic.set_visible(!icon_on_left);
                l_ic.set_visible(icon_on_left);
            });
        }

        let drag = gtk4::GestureDrag::new();
        let start_x = Rc::new(Cell::new(0.0f64));
        let on_change = Rc::new(on_change);
        {
            let val = Rc::clone(&value);
            let drg = Rc::clone(&dragging);
            let a = area.clone();
            let sx = Rc::clone(&start_x);
            let cb = Rc::clone(&on_change);
            drag.connect_drag_begin(move |_, x, _| {
                drg.set(true);
                sx.set(x);
                let w = a.width().max(1) as f64;
                let v = (x / w).clamp(0.0, 1.0);
                val.set(v);
                a.queue_draw();
                cb(v);
            });
        }
        {
            let val = Rc::clone(&value);
            let a = area.clone();
            let sx = Rc::clone(&start_x);
            let cb = Rc::clone(&on_change);
            drag.connect_drag_update(move |_, dx, _| {
                let x = sx.get() + dx;
                let w = a.width().max(1) as f64;
                let v = (x / w).clamp(0.0, 1.0);
                val.set(v);
                a.queue_draw();
                cb(v);
            });
        }
        {
            let drg = Rc::clone(&dragging);
            drag.connect_drag_end(move |_, _, _| {
                drg.set(false);
            });
        }
        area.add_controller(drag);

        root.set_child(Some(&area));
        root.add_overlay(&right_icon);
        root.add_overlay(&left_icon);

        Rc::new(Self {
            root,
            value,
            dragging,
            muted,
            colors,
            area,
        })
    }

    pub fn set_external_value(&self, v: f64, is_muted: bool) {
        self.muted.set(is_muted);
        if !self.dragging.get() {
            self.value.set(v.clamp(0.0, 1.0));
        }
        self.area.queue_draw();
    }

    pub fn update_palette(&self, palette: &Palette) {
        let mut c = self.colors.borrow_mut();
        c.primary = palette.primary_rgb;
        c.track = palette.surface_high_rgb;
        drop(c);
        self.area.queue_draw();
    }
}

pub struct QuickSettingsView {
    pub root: gtk4::Stack,
    vol_hdr: gtk4::Label,
    vol_mute_btn: gtk4::Button,
    vol_slider: Rc<A17Slider>,
    bri_box: gtk4::Box,
    bri_hdr: gtk4::Label,
    bri_slider: Rc<A17Slider>,
    wifi_tile: gtk4::Box,
    wifi_sub: gtk4::Label,
    bt_tile: gtk4::Box,
    bt_sub: gtk4::Label,
    dnd_btn: gtk4::Button,
    ppd_btn: gtk4::Button,
    dark_btn: gtk4::Button,
    mem_label: gtk4::Label,
    wifi_list_box: gtk4::Box,
    wifi_pw_box: gtk4::Box,
    wifi_pw_entry: gtk4::PasswordEntry,
    pending_wifi: Rc<RefCell<Option<(String, String)>>>,
    bt_list_box: gtk4::Box,
    audio_sinks_box: gtk4::Box,
    audio_apps_box: gtk4::Box,
    audio_handle: Rc<AudioHandle>,
    net_handle: Rc<NetworkHandle>,
    bt_handle: Rc<BluetoothHandle>,
}

impl QuickSettingsView {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        palette: &Palette,
        audio_handle: Rc<AudioHandle>,
        backlight_handle: Rc<BacklightHandle>,
        net_handle: Rc<NetworkHandle>,
        bt_handle: Rc<BluetoothHandle>,
        ppd_handle: Rc<PowerProfileHandle>,
        on_toggle_dnd: impl Fn() -> bool + 'static,
        on_toggle_dark: impl Fn() + 'static,
        on_toggle_viz: impl Fn(bool) + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Stack::builder()
            .transition_type(gtk4::StackTransitionType::SlideLeftRight)
            .transition_duration(200)
            .hhomogeneous(false)
            .vhomogeneous(false)
            .hexpand(true)
            .vexpand(true)
            .build();

        // =====================================================================
        // PAGE 1: Main Android 17 Quick Settings
        // =====================================================================
        let main_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(14)
            .margin_end(14)
            .build();

        // Row 1: Split Tiles (Wi-Fi + Bluetooth)
        let row1 = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .homogeneous(true)
            .build();

        let (wifi_tile, wifi_main_btn, wifi_arrow_btn, wifi_sub) =
            build_split_tile("󰤨", "Wi-Fi", "Off");
        let (bt_tile, bt_main_btn, bt_arrow_btn, bt_sub) =
            build_split_tile("󰂯", "Bluetooth", "Off");

        {
            let nh = Rc::clone(&net_handle);
            wifi_main_btn.connect_clicked(move |_| nh.toggle_wifi());
        }
        {
            let r = root.clone();
            let nh = Rc::clone(&net_handle);
            wifi_arrow_btn.connect_clicked(move |_| {
                nh.request_scan();
                r.set_visible_child_name("wifi");
            });
        }
        {
            let bh = Rc::clone(&bt_handle);
            bt_main_btn.connect_clicked(move |_| bh.toggle_power());
        }
        {
            let r = root.clone();
            bt_arrow_btn.connect_clicked(move |_| {
                r.set_visible_child_name("bluetooth");
            });
        }

        row1.append(&wifi_tile);
        row1.append(&bt_tile);

        // Row 2: DND + Power Profile
        let row2 = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .homogeneous(true)
            .build();

        let dnd_btn = gtk4::Button::builder()
            .label("󰂛  Do Not Disturb")
            .css_classes(["qs-tile"])
            .build();
        dnd_btn.connect_clicked(move |btn| {
            let active = on_toggle_dnd();
            if active {
                btn.add_css_class("active");
            } else {
                btn.remove_css_class("active");
            }
        });

        let ppd_btn = gtk4::Button::builder()
            .label("󰾅  Balanced")
            .css_classes(["qs-tile"])
            .build();
        {
            let ph = Rc::clone(&ppd_handle);
            ppd_btn.connect_clicked(move |_| ph.cycle());
        }

        row2.append(&dnd_btn);
        row2.append(&ppd_btn);

        // Row 3: Dark Mode + FFT Visualizer + Audio Mixer button
        let row3 = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .homogeneous(true)
            .build();

        let dark_btn = gtk4::Button::builder()
            .label(if palette.dark_mode {
                "󰖔  Dark"
            } else {
                "󰖙  Light"
            })
            .css_classes(["qs-tile", "active"])
            .build();
        dark_btn.connect_clicked(move |_| on_toggle_dark());

        let viz_on = Rc::new(Cell::new(true));
        let viz_btn = gtk4::Button::builder()
            .label("󰐰  Visualizer")
            .css_classes(["qs-tile", "active"])
            .build();
        {
            let vo = Rc::clone(&viz_on);
            viz_btn.connect_clicked(move |btn| {
                let next = !vo.get();
                vo.set(next);
                if next {
                    btn.add_css_class("active");
                } else {
                    btn.remove_css_class("active");
                }
                on_toggle_viz(next);
            });
        }

        let audio_btn = gtk4::Button::builder()
            .label("󰕾  Mixer →")
            .css_classes(["qs-tile"])
            .build();
        {
            let r = root.clone();
            audio_btn.connect_clicked(move |_| r.set_visible_child_name("audio"));
        }

        row3.append(&dark_btn);
        row3.append(&viz_btn);
        row3.append(&audio_btn);

        // Live PipeWire-Pulse Volume A17Slider
        let vol_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();
        let vol_hdr = gtk4::Label::builder()
            .label("Volume · 50%")
            .css_classes(["qs-sub"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();
        let vol_mute_btn = gtk4::Button::builder()
            .label("Mute")
            .css_classes(["mini-chip"])
            .build();
        {
            let ah = Rc::clone(&audio_handle);
            vol_mute_btn.connect_clicked(move |_| ah.toggle_mute());
        }
        vol_row.append(&vol_hdr);
        vol_row.append(&vol_mute_btn);

        let vol_hdr_c = vol_hdr.clone();
        let ah_vol = Rc::clone(&audio_handle);
        let vol_slider = A17Slider::new("󰕾", 0.5, palette, move |v| {
            vol_hdr_c.set_label(&format!("Volume · {}%", (v * 100.0).round() as i32));
            ah_vol.set_volume(v);
        });

        // Live Backlight A17Slider (auto-hidden if no backlight)
        let bri_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .build();
        let bri_hdr = gtk4::Label::builder()
            .label("Brightness · 100%")
            .css_classes(["qs-sub"])
            .halign(gtk4::Align::Start)
            .build();
        let bri_hdr_c = bri_hdr.clone();
        let bl_h = Rc::clone(&backlight_handle);
        let bri_slider = A17Slider::new("󰃠", 1.0, palette, move |v| {
            let clamped = v.max(0.02);
            bri_hdr_c.set_label(&format!("Brightness · {}%", (clamped * 100.0).round() as i32));
            bl_h.set_brightness(clamped);
        });
        bri_box.append(&bri_hdr);
        bri_box.append(&bri_slider.root);

        // Live RAM stats footer
        let stat_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .css_classes(["qs-stat-box"])
            .build();
        let mem_label = gtk4::Label::builder()
            .label("expressive-shell v2")
            .css_classes(["mono", "qs-sub"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();
        stat_box.append(&mem_label);

        main_box.append(&row1);
        main_box.append(&row2);
        main_box.append(&row3);
        main_box.append(&vol_row);
        main_box.append(&vol_slider.root);
        main_box.append(&bri_box);
        main_box.append(&stat_box);

        // =====================================================================
        // PAGE 2: Wi-Fi Subpage
        // =====================================================================
        let wifi_page = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(14)
            .margin_end(14)
            .build();

        let wifi_hdr = build_subpage_header("Wi-Fi Networks", &root, Some("Scan"), {
            let nh = Rc::clone(&net_handle);
            move || nh.request_scan()
        });

        let pending_wifi: Rc<RefCell<Option<(String, String)>>> = Rc::new(RefCell::new(None));
        let wifi_pw_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .visible(false)
            .build();
        let wifi_pw_entry = gtk4::PasswordEntry::builder()
            .placeholder_text("Wi-Fi password...")
            .show_peek_icon(true)
            .hexpand(true)
            .build();
        let wifi_pw_connect = gtk4::Button::builder()
            .label("Connect")
            .css_classes(["mini-chip", "active"])
            .build();
        {
            let pw = wifi_pw_entry.clone();
            let pw_box = wifi_pw_box.clone();
            let pend = Rc::clone(&pending_wifi);
            let nh = Rc::clone(&net_handle);
            wifi_pw_connect.connect_clicked(move |_| {
                if let Some((ap_path, ssid)) = pend.borrow_mut().take() {
                    let pass = pw.text().to_string();
                    pw.set_text("");
                    pw_box.set_visible(false);
                    nh.connect(ap_path, ssid, Some(pass));
                }
            });
        }
        wifi_pw_box.append(&wifi_pw_entry);
        wifi_pw_box.append(&wifi_pw_connect);

        let wifi_list_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .build();
        let wifi_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .child(&wifi_list_box)
            .build();

        wifi_page.append(&wifi_hdr);
        wifi_page.append(&wifi_pw_box);
        wifi_page.append(&wifi_scroll);

        // =====================================================================
        // PAGE 3: Bluetooth Subpage
        // =====================================================================
        let bt_page = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(14)
            .margin_end(14)
            .build();
        let bt_hdr = build_subpage_header("Bluetooth Devices", &root, Some("Scan"), {
            let bh = Rc::clone(&bt_handle);
            move || bh.set_discovery(true)
        });
        let bt_list_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .build();
        let bt_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .child(&bt_list_box)
            .build();
        bt_page.append(&bt_hdr);
        bt_page.append(&bt_scroll);

        // =====================================================================
        // PAGE 4: Audio Mixer Subpage (Output Devices + Per-App Streams)
        // =====================================================================
        let audio_page = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(14)
            .margin_end(14)
            .build();
        let audio_hdr = build_subpage_header("Audio Mixer", &root, None, || {});
        let audio_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .build();
        let sinks_title = gtk4::Label::builder()
            .label("Output Devices")
            .css_classes(["qs-sub"])
            .halign(gtk4::Align::Start)
            .build();
        let audio_sinks_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .build();
        let apps_title = gtk4::Label::builder()
            .label("Applications")
            .css_classes(["qs-sub"])
            .halign(gtk4::Align::Start)
            .margin_top(6)
            .build();
        let audio_apps_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .build();
        audio_inner.append(&sinks_title);
        audio_inner.append(&audio_sinks_box);
        audio_inner.append(&apps_title);
        audio_inner.append(&audio_apps_box);
        let audio_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .child(&audio_inner)
            .build();
        audio_page.append(&audio_hdr);
        audio_page.append(&audio_scroll);

        root.add_named(&main_box, Some("main"));
        root.add_named(&wifi_page, Some("wifi"));
        root.add_named(&bt_page, Some("bluetooth"));
        root.add_named(&audio_page, Some("audio"));

        Rc::new(Self {
            root,
            vol_hdr,
            vol_mute_btn,
            vol_slider,
            bri_box,
            bri_hdr,
            bri_slider,
            wifi_tile,
            wifi_sub,
            bt_tile,
            bt_sub,
            dnd_btn,
            ppd_btn,
            dark_btn,
            mem_label,
            wifi_list_box,
            wifi_pw_box,
            wifi_pw_entry,
            pending_wifi,
            bt_list_box,
            audio_sinks_box,
            audio_apps_box,
            audio_handle,
            net_handle,
            bt_handle,
        })
    }

    pub fn reset_to_main(&self) {
        self.root.set_visible_child_name("main");
        self.wifi_pw_box.set_visible(false);
    }

    pub fn open_audio_page(&self) {
        self.root.set_visible_child_name("audio");
        self.wifi_pw_box.set_visible(false);
    }

    pub fn set_dnd_visual(&self, active: bool) {
        if active {
            self.dnd_btn.add_css_class("active");
        } else {
            self.dnd_btn.remove_css_class("active");
        }
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.vol_slider.update_palette(palette);
        self.bri_slider.update_palette(palette);
        self.dark_btn.set_label(if palette.dark_mode {
            "󰖔  Dark"
        } else {
            "󰖙  Light"
        });
    }

    pub fn update_audio(&self, state: &AudioState) {
        let pct = (state.volume * 100.0).round() as i32;
        self.vol_hdr.set_label(if state.muted {
            "Volume · Muted"
        } else {
            ""
        });
        if !state.muted {
            self.vol_hdr.set_label(&format!("Volume · {pct}%"));
        }
        self.vol_mute_btn
            .set_label(if state.muted { "Unmute" } else { "Mute" });
        self.vol_slider
            .set_external_value(state.volume.min(1.0), state.muted);

        // Rebuild output sinks list
        clear_box(&self.audio_sinks_box);
        for sink in &state.sinks {
            let btn = gtk4::Button::builder()
                .label(&format!(
                    "{}  {}",
                    if sink.is_default { "●" } else { "○" },
                    sink.description
                ))
                .css_classes(if sink.is_default {
                    vec!["list-row", "active"]
                } else {
                    vec!["list-row"]
                })
                .build();
            let name = sink.name.clone();
            let ah = Rc::clone(&self.audio_handle);
            btn.connect_clicked(move |_| ah.set_default_sink(name.clone()));
            self.audio_sinks_box.append(&btn);
        }

        // Rebuild per-app streams
        clear_box(&self.audio_apps_box);
        if state.app_streams.is_empty() {
            let empty = gtk4::Label::builder()
                .label("No active audio streams")
                .css_classes(["qs-sub"])
                .halign(gtk4::Align::Start)
                .build();
            self.audio_apps_box.append(&empty);
        } else {
            for stream in &state.app_streams {
                let row = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Horizontal)
                    .spacing(8)
                    .css_classes(["list-row"])
                    .build();
                let lbl = gtk4::Label::builder()
                    .label(&format!(
                        "{} ({}%)",
                        stream.name,
                        (stream.volume * 100.0).round() as i32
                    ))
                    .halign(gtk4::Align::Start)
                    .ellipsize(gtk4::pango::EllipsizeMode::End)
                    .hexpand(true)
                    .build();
                let scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 0.0, 1.0, 0.05);
                scale.set_value(stream.volume.clamp(0.0, 1.0));
                scale.set_width_request(110);
                scale.set_draw_value(false);
                {
                    let idx = stream.index;
                    let ah = Rc::clone(&self.audio_handle);
                    scale.connect_value_changed(move |s| ah.set_app_volume(idx, s.value()));
                }
                let mute_b = gtk4::Button::builder()
                    .label(if stream.muted { "󰖁" } else { "󰕾" })
                    .css_classes(["mini-chip"])
                    .build();
                {
                    let idx = stream.index;
                    let ah = Rc::clone(&self.audio_handle);
                    mute_b.connect_clicked(move |_| ah.toggle_app_mute(idx));
                }
                row.append(&lbl);
                row.append(&scale);
                row.append(&mute_b);
                self.audio_apps_box.append(&row);
            }
        }
    }

    pub fn update_backlight(&self, state: &BacklightState) {
        self.bri_box.set_visible(state.available);
        if state.available {
            let pct = (state.brightness * 100.0).round() as i32;
            self.bri_hdr.set_label(&format!("Brightness · {pct}%"));
            self.bri_slider.set_external_value(state.brightness, false);
        }
    }

    pub fn update_network(&self, state: &NetworkState) {
        if state.wifi_enabled {
            self.wifi_tile.add_css_class("active");
            if state.wifi_connected && !state.active_ssid.is_empty() {
                self.wifi_sub.set_label(&state.active_ssid);
            } else {
                self.wifi_sub.set_label("On");
            }
        } else {
            self.wifi_tile.remove_css_class("active");
            self.wifi_sub.set_label(if state.ethernet_connected {
                "Ethernet"
            } else {
                "Off"
            });
        }

        clear_box(&self.wifi_list_box);
        if state.networks.is_empty() {
            let lbl = gtk4::Label::builder()
                .label(if state.wifi_enabled {
                    "No networks found — click Scan"
                } else {
                    "Wi-Fi is turned off"
                })
                .css_classes(["qs-sub"])
                .margin_top(12)
                .build();
            self.wifi_list_box.append(&lbl);
            return;
        }

        for net in &state.networks {
            let lock = if net.secured { " 󰌾" } else { "" };
            let status = if net.active { "  · Connected" } else { "" };
            let btn = gtk4::Button::builder()
                .label(&format!(
                    "󰤨  {} ({}%){}{}",
                    net.ssid, net.strength, lock, status
                ))
                .css_classes(if net.active {
                    vec!["list-row", "active"]
                } else {
                    vec!["list-row"]
                })
                .build();
            let ap = net.ap_path.clone();
            let ssid = net.ssid.clone();
            let active = net.active;
            let secured = net.secured;
            let nh = Rc::clone(&self.net_handle);
            let pw_box = self.wifi_pw_box.clone();
            let pw_entry = self.wifi_pw_entry.clone();
            let pend = Rc::clone(&self.pending_wifi);
            btn.connect_clicked(move |_| {
                if active {
                    nh.disconnect_wifi();
                } else if secured {
                    *pend.borrow_mut() = Some((ap.clone(), ssid.clone()));
                    pw_entry.set_placeholder_text(Some(&format!("Password for {ssid}...")));
                    pw_box.set_visible(true);
                    pw_entry.grab_focus();
                } else {
                    nh.connect(ap.clone(), ssid.clone(), None);
                }
            });
            self.wifi_list_box.append(&btn);
        }
    }

    pub fn update_bluetooth(&self, state: &BluetoothState) {
        if state.powered {
            self.bt_tile.add_css_class("active");
            if !state.connected_name.is_empty() {
                self.bt_sub.set_label(&state.connected_name);
            } else {
                self.bt_sub.set_label("On");
            }
        } else {
            self.bt_tile.remove_css_class("active");
            self.bt_sub.set_label("Off");
        }

        clear_box(&self.bt_list_box);
        if state.devices.is_empty() {
            let lbl = gtk4::Label::builder()
                .label(if state.powered {
                    "No paired devices — click Scan"
                } else {
                    "Bluetooth is off"
                })
                .css_classes(["qs-sub"])
                .margin_top(12)
                .build();
            self.bt_list_box.append(&lbl);
            return;
        }

        for dev in &state.devices {
            let status = if dev.connected {
                "Connected"
            } else if dev.paired {
                "Paired"
            } else {
                "Available"
            };
            let btn = gtk4::Button::builder()
                .label(&format!("󰂯  {}  ·  {}", dev.name, status))
                .css_classes(if dev.connected {
                    vec!["list-row", "active"]
                } else {
                    vec!["list-row"]
                })
                .build();
            let path = dev.path.clone();
            let connected = dev.connected;
            let bh = Rc::clone(&self.bt_handle);
            btn.connect_clicked(move |_| {
                if connected {
                    bh.disconnect(path.clone());
                } else {
                    bh.connect(path.clone());
                }
            });
            self.bt_list_box.append(&btn);
        }
    }

    pub fn update_power_profile(&self, state: &PowerProfileState) {
        self.ppd_btn.set_visible(state.available);
        let (icon, name) = match state.active.as_str() {
            "performance" => ("󰓅", "Performance"),
            "power-saver" => ("󰌪", "Power Saver"),
            _ => ("󰾅", "Balanced"),
        };
        self.ppd_btn.set_label(&format!("{icon}  {name}"));
        if state.active == "performance" {
            self.ppd_btn.add_css_class("active");
        } else {
            self.ppd_btn.remove_css_class("active");
        }
    }

    pub fn refresh_stats(&self) {
        let (pss, rss) = expressive_core::read_self_memory_mib();
        self.mem_label.set_label(&format!(
            "expressive-shell v2  ·  PSS {pss:.1} MiB  ·  RSS {rss:.1} MiB"
        ));
    }
}

fn build_split_tile(
    icon: &str,
    title: &str,
    sub: &str,
) -> (gtk4::Box, gtk4::Button, gtk4::Button, gtk4::Label) {
    let tile = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .css_classes(["split-tile"])
        .build();

    let main_btn = gtk4::Button::builder()
        .css_classes(["split-tile-main"])
        .hexpand(true)
        .build();
    let inner = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .valign(gtk4::Align::Center)
        .build();
    let ic = gtk4::Label::builder()
        .label(icon)
        .css_classes(["mono"])
        .build();
    let text_col = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(1)
        .valign(gtk4::Align::Center)
        .build();
    let t_lbl = gtk4::Label::builder()
        .label(title)
        .css_classes(["tile-title"])
        .halign(gtk4::Align::Start)
        .build();
    let s_lbl = gtk4::Label::builder()
        .label(sub)
        .css_classes(["tile-sub"])
        .halign(gtk4::Align::Start)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .max_width_chars(12)
        .build();
    text_col.append(&t_lbl);
    text_col.append(&s_lbl);
    inner.append(&ic);
    inner.append(&text_col);
    main_btn.set_child(Some(&inner));

    let arrow_btn = gtk4::Button::builder()
        .label("›")
        .css_classes(["split-tile-arrow"])
        .build();

    tile.append(&main_btn);
    tile.append(&arrow_btn);
    (tile, main_btn, arrow_btn, s_lbl)
}

fn build_subpage_header(
    title: &str,
    stack: &gtk4::Stack,
    action_label: Option<&str>,
    on_action: impl Fn() + 'static,
) -> gtk4::Box {
    let hdr = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .build();
    let back = gtk4::Button::builder()
        .label("←")
        .css_classes(["mini-chip"])
        .build();
    {
        let st = stack.clone();
        back.connect_clicked(move |_| st.set_visible_child_name("main"));
    }
    let lbl = gtk4::Label::builder()
        .label(title)
        .css_classes(["qs-title"])
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .build();
    hdr.append(&back);
    hdr.append(&lbl);
    if let Some(al) = action_label {
        let act = gtk4::Button::builder()
            .label(al)
            .css_classes(["mini-chip"])
            .build();
        act.connect_clicked(move |_| on_action());
        hdr.append(&act);
    }
    hdr
}

fn clear_box(b: &gtk4::Box) {
    while let Some(child) = b.first_child() {
        b.remove(&child);
    }
}
