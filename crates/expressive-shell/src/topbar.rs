use crate::cairo_helpers;
use crate::morph::ActiveShade;
use expressive_core::audio::AudioState;
use expressive_core::audio_viz::BAND_COUNT;
use expressive_core::bluetooth::BluetoothState;
use expressive_core::config::MotionConfig;
use expressive_core::mpris::MediaState;
use expressive_core::network::NetworkState;
use expressive_core::theme::{Palette, Rgb};
use expressive_core::tray::{TrayHandle, TrayItem};
use expressive_core::umbriel::{self, UmbrielState};
use expressive_core::upower::BatteryState;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

struct WsPillItem {
    id: String,
    btn: gtk4::Button,
    cur_width: Rc<Cell<f64>>,
    active: bool,
    anim: Option<adw::SpringAnimation>,
}

struct VizDrawState {
    spectrum: [f32; BAND_COUNT],
    primary: Rgb,
    on_primary: Rgb,
    is_open: bool,
    visible: bool,
}

struct BatteryDrawState {
    percent: u32,
    charging: bool,
    fg: Rgb,
    primary: Rgb,
    on_primary: Rgb,
    active_pill: bool,
}

pub struct TopBarCallbacks {
    pub on_toggle_calendar: Box<dyn Fn()>,
    pub on_toggle_media: Box<dyn Fn()>,
    pub on_toggle_keyboard: Box<dyn Fn()>,
    pub on_toggle_notifications: Box<dyn Fn()>,
    pub on_toggle_qs: Box<dyn Fn()>,
    pub on_tray_menu: Box<dyn Fn(TrayItem, f64)>,
}

pub struct TopBarWindow {
    pub window: gtk4::Window,
    clock_btn: gtk4::Button,
    clock_label: gtk4::Label,
    ram_label: gtk4::Label,
    ws_box: gtk4::Box,
    ws_items: RefCell<Vec<WsPillItem>>,
    media_pill: gtk4::Overlay,
    media_label: gtk4::Label,
    viz_area: gtk4::DrawingArea,
    viz_state: Rc<RefCell<VizDrawState>>,
    tray_box: gtk4::Box,
    kb_btn: gtk4::Button,
    bell_btn: gtk4::Button,
    bell_icon: gtk4::Label,
    bell_badge: gtk4::Label,
    status_btn: gtk4::Button,
    wifi_icon: gtk4::Label,
    bt_icon: gtk4::Label,
    vol_icon: gtk4::Label,
    bat_area: gtk4::DrawingArea,
    bat_state: Rc<RefCell<BatteryDrawState>>,
    tray_handle: Arc<TrayHandle>,
    on_tray_menu: Rc<Box<dyn Fn(TrayItem, f64)>>,
    motion: MotionConfig,
    rt: tokio::runtime::Handle,
}

impl TopBarWindow {
    pub fn new(
        app: &adw::Application,
        palette: &Palette,
        motion: MotionConfig,
        rt: tokio::runtime::Handle,
        tray_handle: Arc<TrayHandle>,
        side_by_side_bottom: bool,
        cbs: TopBarCallbacks,
    ) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .application(app)
            .decorated(false)
            .default_height(34)
            .build();

        window.init_layer_shell();
        window.set_namespace(Some("expressive-topbar"));
        window.set_layer(Layer::Top);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        if side_by_side_bottom {
            window.set_anchor(Edge::Bottom, true);
            window.set_exclusive_zone(0);
        } else {
            window.set_anchor(Edge::Top, true);
            window.set_exclusive_zone(34);
        }
        window.set_keyboard_mode(KeyboardMode::None);

        let bar = gtk4::CenterBox::new();
        bar.add_css_class("topbar-root");
        bar.set_hexpand(true);
        bar.set_height_request(34);

        // =====================================================================
        // LEFT: Clickable Clock Pill (CalendarShade) + Live RAM PSS badge
        // =====================================================================
        let left_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();

        let clock_label = gtk4::Label::builder()
            .label("--:--")
            .css_classes(["clock-label"])
            .build();
        let clock_btn = gtk4::Button::builder()
            .child(&clock_label)
            .css_classes(["topbar-pill"])
            .valign(gtk4::Align::Center)
            .build();
        let on_cal = cbs.on_toggle_calendar;
        clock_btn.connect_clicked(move |_| on_cal());

        let ram_label = gtk4::Label::builder()
            .label("PSS -- MiB")
            .css_classes(["ram-badge"])
            .valign(gtk4::Align::Center)
            .build();

        left_box.append(&clock_btn);
        left_box.append(&ram_label);

        // =====================================================================
        // CENTER: Morphing Workspace Pills (`TopBarCenterPill.qml`)
        // =====================================================================
        let ws_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .css_classes(["ws-container"])
            .valign(gtk4::Align::Center)
            .build();

        let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
        {
            let rt_scroll = rt.clone();
            scroll.connect_scroll(move |_, _, dy| {
                let action = if dy < 0.0 {
                    "workspace-previous"
                } else {
                    "workspace-next"
                };
                rt_scroll.spawn(async move {
                    let _ = umbriel::send_action(action).await;
                });
                glib::Propagation::Stop
            });
        }
        ws_box.add_controller(scroll);

        // =====================================================================
        // RIGHT: MediaPill (FFT) + Tray + Keyboard + Bell + Status Pill (Battery Cairo)
        // =====================================================================
        let right_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .build();

        // 1. Live 24-band Cairo FFT MediaPill
        let media_pill = gtk4::Overlay::new();
        media_pill.add_css_class("media-pill");
        media_pill.set_overflow(gtk4::Overflow::Hidden);
        media_pill.set_hexpand(false);
        media_pill.set_halign(gtk4::Align::End);
        media_pill.set_valign(gtk4::Align::Center);
        media_pill.set_size_request(156, 24);

        let viz_state = Rc::new(RefCell::new(VizDrawState {
            spectrum: [0.0; BAND_COUNT],
            primary: palette.primary_rgb,
            on_primary: palette.on_primary_rgb,
            is_open: false,
            visible: true,
        }));

        let viz_area = gtk4::DrawingArea::builder()
            .content_width(156)
            .content_height(24)
            .hexpand(false)
            .vexpand(false)
            .can_target(false)
            .build();
        {
            let vs = Rc::clone(&viz_state);
            viz_area.set_draw_func(move |_area, cr, width, height| {
                let st = vs.borrow();
                if !st.visible || width < 24 {
                    return;
                }
                let w = width as f64;
                let h = height as f64;
                let pad_x = 6.0;
                let usable_w = w - pad_x * 2.0;
                let step = 4.5;
                let bar_w = 2.2;
                let count = ((usable_w / step).floor() as usize).max(4);
                let total_w = (count - 1) as f64 * step + bar_w;
                let start_x = (w - total_w) * 0.5;
                let max_h = (h - 6.0).max(2.0);

                if st.is_open {
                    cr.set_source_rgba(st.on_primary.r, st.on_primary.g, st.on_primary.b, 0.24);
                } else {
                    cr.set_source_rgba(st.primary.r, st.primary.g, st.primary.b, 0.30);
                }

                for i in 0..count {
                    let pos = if count > 1 {
                        (i as f64 / (count - 1) as f64) * (BAND_COUNT - 1) as f64
                    } else {
                        0.0
                    };
                    let lo = (pos.floor() as usize).min(BAND_COUNT - 1);
                    let hi = (lo + 1).min(BAND_COUNT - 1);
                    let frac = pos - lo as f64;
                    let val = st.spectrum[lo] as f64 * (1.0 - frac) + st.spectrum[hi] as f64 * frac;
                    let bh = (max_h * (0.12 + 0.88 * val)).max(2.5);
                    let bx = start_x + i as f64 * step;
                    let by = h - 3.0 - bh;
                    cairo_helpers::rounded_rect(cr, bx, by, bar_w, bh, 1.1);
                    let _ = cr.fill();
                }
            });
        }

        let media_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(5)
            .margin_start(10)
            .margin_end(10)
            .valign(gtk4::Align::Center)
            .halign(gtk4::Align::Center)
            .build();
        let media_icon = gtk4::Label::builder()
            .label("󰎆")
            .css_classes(["mono"])
            .build();
        let media_label = gtk4::Label::builder()
            .label("Media")
            .css_classes(["media-pill-label"])
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(16)
            .build();
        media_inner.append(&media_icon);
        media_inner.append(&media_label);

        media_pill.set_child(Some(&viz_area));
        media_pill.add_overlay(&media_inner);

        let media_click = gtk4::GestureClick::new();
        let on_media = cbs.on_toggle_media;
        media_click.connect_released(move |_, _, _, _| on_media());
        media_pill.add_controller(media_click);

        // 2. System Tray Pill (hidden when empty)
        let tray_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(2)
            .css_classes(["tray-pill"])
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();

        // 3. Keyboard Layout Pill (hidden when only 1 layout)
        let kb_btn = gtk4::Button::builder()
            .label("US")
            .css_classes(["topbar-pill", "mono"])
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();
        let on_kb = cbs.on_toggle_keyboard;
        kb_btn.connect_clicked(move |_| on_kb());

        // 4. Notification Bell Pill
        let bell_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(4)
            .valign(gtk4::Align::Center)
            .build();
        let bell_icon = gtk4::Label::builder()
            .label("󰂚")
            .css_classes(["mono"])
            .build();
        let bell_badge = gtk4::Label::builder()
            .label("0")
            .css_classes(["bell-badge"])
            .visible(false)
            .build();
        bell_inner.append(&bell_icon);
        bell_inner.append(&bell_badge);

        let bell_btn = gtk4::Button::builder()
            .child(&bell_inner)
            .css_classes(["topbar-pill"])
            .valign(gtk4::Align::Center)
            .build();
        let on_notifs = cbs.on_toggle_notifications;
        bell_btn.connect_clicked(move |_| on_notifs());

        // 5. Status Pill (Wi-Fi + BT + Volume + Cairo Battery) -> QuickSettingsShade
        let status_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(7)
            .valign(gtk4::Align::Center)
            .build();
        let wifi_icon = gtk4::Label::builder()
            .label("󰤨")
            .css_classes(["mono"])
            .build();
        let bt_icon = gtk4::Label::builder()
            .label("󰂯")
            .css_classes(["mono"])
            .visible(false)
            .build();
        let vol_icon = gtk4::Label::builder()
            .label("󰕾")
            .css_classes(["mono"])
            .build();

        let bat_state = Rc::new(RefCell::new(BatteryDrawState {
            percent: 100,
            charging: false,
            fg: palette.on_surface_rgb,
            primary: palette.primary_rgb,
            on_primary: palette.on_primary_rgb,
            active_pill: false,
        }));

        // 1:1 Cairo Battery Pill (`TopBarStatusPill.qml` L138)
        let bat_area = gtk4::DrawingArea::builder()
            .content_width(28)
            .content_height(14)
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();
        {
            let bs = Rc::clone(&bat_state);
            bat_area.set_draw_func(move |_a, cr, w, h| {
                let s = bs.borrow();
                let wf = w as f64;
                let hf = h as f64;
                let fg = if s.active_pill { s.on_primary } else { s.fg };
                let body_w = wf - 4.0;
                let body_h = hf - 2.0;

                // Outer battery shell
                cr.set_source_rgba(fg.r, fg.g, fg.b, 0.85);
                cr.set_line_width(1.3);
                cairo_helpers::rounded_rect(cr, 1.0, 1.0, body_w, body_h, 3.5);
                let _ = cr.stroke();

                // Battery nub
                cairo_helpers::rounded_rect(cr, body_w + 1.8, (hf - 5.0) * 0.5, 2.0, 5.0, 1.0);
                let _ = cr.fill();

                // Inner fill bar
                let frac = (s.percent as f64 / 100.0).clamp(0.0, 1.0);
                let fill_w = ((body_w - 4.0) * frac).max(1.5);
                if s.charging {
                    cr.set_source_rgba(0.30, 0.85, 0.40, 0.95);
                } else if s.percent <= 20 {
                    cr.set_source_rgba(1.0, 0.45, 0.42, 0.95);
                } else if s.active_pill {
                    cr.set_source_rgba(s.on_primary.r, s.on_primary.g, s.on_primary.b, 0.92);
                } else {
                    cr.set_source_rgba(s.primary.r, s.primary.g, s.primary.b, 0.92);
                }
                cairo_helpers::rounded_rect(cr, 3.0, 3.0, fill_w, body_h - 4.0, 2.0);
                let _ = cr.fill();
            });
        }

        status_inner.append(&wifi_icon);
        status_inner.append(&bt_icon);
        status_inner.append(&vol_icon);
        status_inner.append(&bat_area);

        let status_btn = gtk4::Button::builder()
            .child(&status_inner)
            .css_classes(["topbar-pill"])
            .hexpand(false)
            .valign(gtk4::Align::Center)
            .build();
        let on_qs = cbs.on_toggle_qs;
        status_btn.connect_clicked(move |_| on_qs());

        right_box.append(&media_pill);
        right_box.append(&tray_box);
        right_box.append(&kb_btn);
        right_box.append(&bell_btn);
        right_box.append(&status_btn);

        bar.set_start_widget(Some(&left_box));
        bar.set_center_widget(Some(&ws_box));
        bar.set_end_widget(Some(&right_box));
        window.set_child(Some(&bar));

        let this = Rc::new(Self {
            window,
            clock_btn,
            clock_label,
            ram_label,
            ws_box,
            ws_items: RefCell::new(Vec::new()),
            media_pill,
            media_label,
            viz_area,
            viz_state,
            tray_box,
            kb_btn,
            bell_btn,
            bell_icon,
            bell_badge,
            status_btn,
            wifi_icon,
            bt_icon,
            vol_icon,
            bat_area,
            bat_state,
            tray_handle,
            on_tray_menu: Rc::new(cbs.on_tray_menu),
            motion,
            rt,
        });

        this.refresh_clock_and_ram();
        this
    }

    pub fn refresh_clock_and_ram(&self) {
        if let Ok(now) = glib::DateTime::now_local()
            && let Ok(fmt) = now.format("%a, %b %-d  ·  %-I:%M %p")
        {
            self.clock_label.set_label(&fmt);
        }
        let (pss, _rss) = expressive_core::read_self_memory_mib();
        self.ram_label.set_label(&format!("PSS {pss:.1} MiB"));
    }

    pub fn update_palette(&self, palette: &Palette) {
        {
            let mut st = self.viz_state.borrow_mut();
            st.primary = palette.primary_rgb;
            st.on_primary = palette.on_primary_rgb;
        }
        {
            let mut bs = self.bat_state.borrow_mut();
            bs.fg = palette.on_surface_rgb;
            bs.primary = palette.primary_rgb;
            bs.on_primary = palette.on_primary_rgb;
        }
        self.viz_area.queue_draw();
        self.bat_area.queue_draw();
    }

    pub fn set_active_shade(&self, shade: ActiveShade) {
        set_class(&self.clock_btn, "active-pill", shade == ActiveShade::Calendar);
        set_class(&self.media_pill, "open", shade == ActiveShade::Media);
        set_class(&self.kb_btn, "active-pill", shade == ActiveShade::Keyboard);
        set_class(
            &self.bell_btn,
            "active-pill",
            shade == ActiveShade::Notifications,
        );
        set_class(
            &self.status_btn,
            "active-pill",
            shade == ActiveShade::QuickSettings,
        );

        self.viz_state.borrow_mut().is_open = shade == ActiveShade::Media;
        self.bat_state.borrow_mut().active_pill = shade == ActiveShade::QuickSettings;
        self.viz_area.queue_draw();
        self.bat_area.queue_draw();
    }

    pub fn set_viz_enabled(&self, enabled: bool) {
        self.viz_state.borrow_mut().visible = enabled;
        self.viz_area.queue_draw();
    }

    pub fn update_spectrum(&self, spec: [f32; BAND_COUNT]) {
        self.viz_state.borrow_mut().spectrum = spec;
        if self.viz_area.is_mapped() {
            self.viz_area.queue_draw();
        }
    }

    pub fn update_media(&self, state: &MediaState) {
        if state.has_player() {
            self.media_label.set_label(&state.title);
            set_class(&self.media_pill, "playing", state.is_playing);
        } else {
            self.media_label.set_label("Media");
            self.media_pill.remove_css_class("playing");
        }
    }

    pub fn update_audio(&self, state: &AudioState) {
        let icon = if state.muted || state.volume <= 0.005 {
            "󰖁"
        } else if state.volume < 0.35 {
            "󰕿"
        } else if state.volume < 0.70 {
            "󰖀"
        } else {
            "󰕾"
        };
        self.vol_icon.set_label(icon);
    }

    pub fn update_network(&self, state: &NetworkState) {
        let icon = if state.ethernet_connected {
            "󰈀"
        } else if !state.wifi_enabled {
            "󰤭"
        } else if !state.wifi_connected {
            "󰤯"
        } else if state.wifi_strength >= 70 {
            "󰤨"
        } else if state.wifi_strength >= 40 {
            "󰤥"
        } else {
            "󰤢"
        };
        self.wifi_icon.set_label(icon);
    }

    pub fn update_bluetooth(&self, state: &BluetoothState) {
        self.bt_icon.set_visible(state.powered);
        self.bt_icon.set_label(if !state.connected_name.is_empty() {
            "󰂱"
        } else {
            "󰂯"
        });
    }

    pub fn update_battery(&self, state: &BatteryState) {
        self.bat_area.set_visible(state.has_battery);
        if state.has_battery {
            let mut bs = self.bat_state.borrow_mut();
            bs.percent = state.percent;
            bs.charging = state.charging;
            drop(bs);
            self.bat_area.set_tooltip_text(Some(&format!(
                "Battery: {}%{}",
                state.percent,
                if state.charging { " (Charging)" } else { "" }
            )));
            self.bat_area.queue_draw();
        }
    }

    pub fn update_notifications_badge(&self, count: usize, dnd: bool) {
        self.bell_icon.set_label(if dnd { "󰂛" } else { "󰂚" });
        self.bell_badge.set_visible(count > 0);
        if count > 0 {
            self.bell_badge.set_label(&count.min(99).to_string());
        }
    }

    pub fn update_tray(&self, items: &[TrayItem]) {
        while let Some(child) = self.tray_box.first_child() {
            self.tray_box.remove(&child);
        }
        self.tray_box.set_visible(!items.is_empty());

        for item in items {
            let img = if let Some(ref pm) = item.pixmap {
                let bytes = glib::Bytes::from(&pm.rgba);
                let tex = gtk4::gdk::MemoryTexture::new(
                    pm.width,
                    pm.height,
                    gtk4::gdk::MemoryFormat::R8g8b8a8,
                    &bytes,
                    (pm.width * 4) as usize,
                );
                gtk4::Image::builder()
                    .paintable(&tex)
                    .pixel_size(15)
                    .build()
            } else if !item.icon_name.is_empty() {
                if item.icon_name.starts_with('/') {
                    gtk4::Image::builder()
                        .file(&item.icon_name)
                        .pixel_size(15)
                        .build()
                } else {
                    gtk4::Image::builder()
                        .icon_name(&item.icon_name)
                        .pixel_size(15)
                        .build()
                }
            } else {
                gtk4::Image::builder()
                    .icon_name("application-x-executable")
                    .pixel_size(15)
                    .build()
            };

            let btn = gtk4::Button::builder()
                .child(&img)
                .css_classes(["tray-icon-btn"])
                .tooltip_text(&item.title)
                .build();

            // Left click -> Activate SNI item
            {
                let th = Arc::clone(&self.tray_handle);
                let svc = item.service.clone();
                let obj = item.object_path.clone();
                btn.connect_clicked(move |_| th.activate(svc.clone(), obj.clone()));
            }

            // Right click -> Open DBusMenu TrayContextMenu anchored to button X
            let rclick = gtk4::GestureClick::builder().button(3).build();
            {
                let cb = Rc::clone(&self.on_tray_menu);
                let item_c = item.clone();
                let btn_c = btn.clone();
                let win_c = self.window.clone();
                rclick.connect_pressed(move |_, _, _, _| {
                    let x = btn_c
                        .compute_point(&win_c, &gtk4::graphene::Point::new(10.0, 0.0))
                        .map(|p| p.x() as f64)
                        .unwrap_or(1600.0);
                    cb(item_c.clone(), x);
                });
            }
            btn.add_controller(rclick);
            self.tray_box.append(&btn);
        }
    }

    pub fn update_umbriel(&self, state: &UmbrielState) {
        // Keyboard layout pill
        self.kb_btn.set_visible(state.has_multiple_layouts());
        if state.has_multiple_layouts() {
            self.kb_btn.set_label(&state.current_layout_code());
        }

        // Workspace pills with adw::SpringAnimation width morphing
        let workspaces = &state.workspaces;
        let mut items = self.ws_items.borrow_mut();
        let same_ids = items.len() == workspaces.len()
            && items
                .iter()
                .zip(workspaces.iter())
                .all(|(a, b)| a.id == b.id);

        if !same_ids {
            while let Some(child) = self.ws_box.first_child() {
                self.ws_box.remove(&child);
            }
            items.clear();

            for ws in workspaces {
                let target_w = if ws.active { 38.0 } else { 22.0 };
                let label = if ws.name.is_empty() {
                    ws.index.to_string()
                } else {
                    ws.name.clone()
                };
                let btn = gtk4::Button::builder()
                    .label(&label)
                    .css_classes(["ws-pill"])
                    .width_request(target_w as i32)
                    .height_request(20)
                    .build();
                if ws.occupied {
                    btn.add_css_class("occupied");
                }
                if ws.active {
                    btn.add_css_class("active");
                }

                let idx = ws.index;
                let rt = self.rt.clone();
                btn.connect_clicked(move |_| {
                    rt.spawn(async move {
                        let _ = umbriel::send_action(&format!("workspace-switch {idx}")).await;
                    });
                });

                self.ws_box.append(&btn);
                items.push(WsPillItem {
                    id: ws.id.clone(),
                    btn,
                    cur_width: Rc::new(Cell::new(target_w)),
                    active: ws.active,
                    anim: None,
                });
            }
            return;
        }

        for (item, ws) in items.iter_mut().zip(workspaces.iter()) {
            set_class(&item.btn, "occupied", ws.occupied);
            if item.active != ws.active {
                item.active = ws.active;
                set_class(&item.btn, "active", ws.active);

                if let Some(old) = item.anim.take() {
                    old.pause();
                }

                let from_w = item.cur_width.get();
                let to_w = if ws.active { 38.0 } else { 22.0 };
                let btn_c = item.btn.clone();
                let cur_w_c = Rc::clone(&item.cur_width);

                let target = adw::CallbackAnimationTarget::new(move |w| {
                    cur_w_c.set(w);
                    btn_c.set_width_request(w.round().max(16.0) as i32);
                });
                let params = adw::SpringParams::new(
                    self.motion.morph_damping_ratio,
                    1.0,
                    self.motion.morph_stiffness,
                );
                let anim = adw::SpringAnimation::new(&item.btn, from_w, to_w, params, target);
                anim.set_epsilon(0.2);
                anim.play();
                item.anim = Some(anim);
            }
        }
    }
}

fn set_class(widget: &impl IsA<gtk4::Widget>, class: &str, active: bool) {
    if active {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}
