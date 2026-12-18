use crate::cairo_helpers;
use crate::media_pill::TopBarMediaPill;
use crate::morph::ActiveShade;
use crate::workspace_pill::WorkspacePill;
use expressive_core::audio::AudioState;
use expressive_core::audio_viz::BAND_COUNT;
use expressive_core::bluetooth::BluetoothState;
use expressive_core::config::MotionConfig;
use expressive_core::desktop::AppCatalog;
use expressive_core::mpris::{MediaCommand, MediaState};
use expressive_core::network::NetworkState;
use expressive_core::theme::{Palette, Rgb};
use expressive_core::tray::{TrayHandle, TrayItem};
use expressive_core::umbriel::UmbrielState;
use expressive_core::upower::BatteryState;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::mpsc;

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
    ws_pill: Rc<WorkspacePill>,
    media_pill: Rc<TopBarMediaPill>,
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
}

impl TopBarWindow {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app: &adw::Application,
        palette: &Palette,
        motion: MotionConfig,
        font_sans: &str,
        catalog: Rc<AppCatalog>,
        media_cmd_tx: mpsc::UnboundedSender<MediaCommand>,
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
        // CENTER: 1:1 Subpixel TopBarCenterPill (dots, active app-icon pill, gliding halo, scratchpads)
        // =====================================================================
        let ws_pill = WorkspacePill::new(palette, Rc::clone(&catalog), motion.clone(), rt);

        // =====================================================================
        // RIGHT: MediaPill (app icon + hover play + FFT + fade marquee) + Tray + Keyboard + Bell + Status Pill
        // =====================================================================
        let right_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .build();

        // 1. TopBar Media Pill
        let on_media = cbs.on_toggle_media;
        let media_pill = TopBarMediaPill::new(
            palette,
            motion,
            font_sans,
            catalog,
            media_cmd_tx,
            move || on_media(),
        );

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

        right_box.append(&media_pill.root);
        right_box.append(&tray_box);
        right_box.append(&kb_btn);
        right_box.append(&bell_btn);
        right_box.append(&status_btn);

        bar.set_start_widget(Some(&left_box));
        bar.set_center_widget(Some(&ws_pill.root));
        bar.set_end_widget(Some(&right_box));
        window.set_child(Some(&bar));

        let this = Rc::new(Self {
            window,
            clock_btn,
            clock_label,
            ram_label,
            ws_pill,
            media_pill,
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
        self.ws_pill.update_palette(palette);
        self.media_pill.update_palette(palette);
        {
            let mut bs = self.bat_state.borrow_mut();
            bs.fg = palette.on_surface_rgb;
            bs.primary = palette.primary_rgb;
            bs.on_primary = palette.on_primary_rgb;
        }
        self.bat_area.queue_draw();
    }

    pub fn set_active_shade(&self, shade: ActiveShade) {
        set_class(&self.clock_btn, "active-pill", shade == ActiveShade::Calendar);
        self.media_pill.set_shade_open(shade == ActiveShade::Media);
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

        self.bat_state.borrow_mut().active_pill = shade == ActiveShade::QuickSettings;
        self.bat_area.queue_draw();
    }

    pub fn set_viz_enabled(&self, enabled: bool) {
        self.media_pill.set_viz_enabled(enabled);
    }

    pub fn update_spectrum(&self, spec: [f32; BAND_COUNT]) {
        self.media_pill.update_spectrum(&spec);
    }

    pub fn update_media(&self, state: &MediaState) {
        self.media_pill.update_media(state);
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

        // 1:1 Workspace dots + active app-icon pill + gliding focus halo + scratchpads
        self.ws_pill.update(state);
    }
}

fn set_class(widget: &impl IsA<gtk4::Widget>, class: &str, active: bool) {
    if active {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}
