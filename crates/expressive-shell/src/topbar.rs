use crate::media_pill::TopBarMediaPill;
use crate::morph::ActiveShade;
use crate::status_pill::TopBarStatusPill;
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
use gtk4::cairo;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::mpsc;

struct BellDrawState {
    count: usize,
    dnd: bool,
    active: bool,
    fg: Rgb,
    primary: Rgb,
    on_primary: Rgb,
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
    bell_area: gtk4::DrawingArea,
    bell_state: Rc<RefCell<BellDrawState>>,
    status_pill: Rc<TopBarStatusPill>,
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
            motion.clone(),
            font_sans,
            catalog,
            media_cmd_tx,
            move || on_media(),
        );

        // 2. System Tray Pill (hidden when empty)
        let tray_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(1)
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

        // 4. Notification Bell Pill (24x24 circular button + centered Cairo vector bell)
        let bell_state = Rc::new(RefCell::new(BellDrawState {
            count: 0,
            dnd: false,
            active: false,
            fg: palette.on_surface_rgb,
            primary: palette.primary_rgb,
            on_primary: palette.on_primary_rgb,
        }));
        let bell_area = gtk4::DrawingArea::builder()
            .content_width(22)
            .content_height(22)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        {
            let bs = Rc::clone(&bell_state);
            bell_area.set_draw_func(move |_a, cr, w, h| {
                let s = bs.borrow();
                draw_bell_icon(cr, &s, w as f64, h as f64);
            });
        }

        let bell_btn = gtk4::Button::builder()
            .child(&bell_area)
            .css_classes(["topbar-pill", "bell-pill"])
            .tooltip_text("Notifications")
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        let on_notifs = cbs.on_toggle_notifications;
        bell_btn.connect_clicked(move |_| on_notifs());

        // 5. Control Center Status Pill (custom Cairo vector Wi-Fi + BT + Volume + Battery)
        let status_pill = TopBarStatusPill::new(palette, motion, cbs.on_toggle_qs);

        right_box.append(&media_pill.root);
        right_box.append(&tray_box);
        right_box.append(&kb_btn);
        right_box.append(&bell_btn);
        right_box.append(&status_pill.button);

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
            bell_area,
            bell_state,
            status_pill,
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
        self.status_pill.update_palette(palette);
        {
            let mut bs = self.bell_state.borrow_mut();
            bs.fg = palette.on_surface_rgb;
            bs.primary = palette.primary_rgb;
            bs.on_primary = palette.on_primary_rgb;
        }
        self.bell_area.queue_draw();
    }

    pub fn set_active_shade(&self, shade: ActiveShade) {
        set_class(&self.clock_btn, "active-pill", shade == ActiveShade::Calendar);
        self.media_pill.set_shade_open(shade == ActiveShade::Media);
        set_class(&self.kb_btn, "active-pill", shade == ActiveShade::Keyboard);
        let notifs_open = shade == ActiveShade::Notifications;
        set_class(&self.bell_btn, "active-pill", notifs_open);
        self.bell_state.borrow_mut().active = notifs_open;
        self.bell_area.queue_draw();
        self.status_pill.set_active(shade == ActiveShade::QuickSettings);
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
        self.status_pill.update_audio(state);
    }

    pub fn update_network(&self, state: &NetworkState) {
        self.status_pill.update_network(state);
    }

    pub fn update_bluetooth(&self, state: &BluetoothState) {
        self.status_pill.update_bluetooth(state);
    }

    pub fn update_battery(&self, state: &BatteryState) {
        self.status_pill.update_battery(state);
    }

    pub fn update_notifications_badge(&self, count: usize, dnd: bool) {
        {
            let mut bs = self.bell_state.borrow_mut();
            bs.count = count;
            bs.dnd = dnd;
        }
        let tip = if dnd {
            "Notifications (Do Not Disturb)".to_string()
        } else if count > 0 {
            format!("Notifications ({count})")
        } else {
            "Notifications".to_string()
        };
        self.bell_btn.set_tooltip_text(Some(&tip));
        self.bell_area.queue_draw();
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
                .halign(gtk4::Align::Center)
                .valign(gtk4::Align::Center)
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
                        .compute_point(&win_c, &gtk4::graphene::Point::new(11.0, 0.0))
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

/// Draw a pixel-centered rounded vector notification bell matching the status pill icon family.
fn draw_bell_icon(cr: &cairo::Context, s: &BellDrawState, w: f64, h: f64) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let fg = if s.active { s.on_primary } else { s.fg };
    let dot_col = if s.active { s.on_primary } else { s.primary };
    let bell_alpha = if s.dnd { 0.52 } else { 0.90 };

    cr.push_group();
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);

    // Smooth bell dome & flared skirt
    let trace_bell = |cr: &cairo::Context| {
        cr.new_sub_path();
        cr.arc(cx, cy - 1.35, 3.65, PI, 0.0);
        cr.curve_to(cx + 3.65, cy + 1.0, cx + 4.35, cy + 2.05, cx + 5.15, cy + 2.95);
        cr.line_to(cx - 5.15, cy + 2.95);
        cr.curve_to(cx - 4.35, cy + 2.05, cx - 3.65, cy + 1.0, cx - 3.65, cy - 1.35);
        cr.close_path();
    };

    // Subtle interior fill (matches battery & speaker visual family)
    trace_bell(cr);
    cr.set_source_rgba(fg.r, fg.g, fg.b, if s.dnd { 0.14 } else { 0.24 });
    let _ = cr.fill();

    // Crisp rounded stroke outline
    trace_bell(cr);
    cr.set_source_rgba(fg.r, fg.g, fg.b, bell_alpha);
    cr.set_line_width(1.32);
    let _ = cr.stroke();

    // Small top crown nub
    cr.set_source_rgba(fg.r, fg.g, fg.b, bell_alpha);
    cr.new_sub_path();
    cr.arc(cx, cy - 5.35, 0.85, 0.0, 2.0 * PI);
    let _ = cr.fill();

    // Rounded clapper below the rim
    cr.set_line_width(1.32);
    cr.new_sub_path();
    cr.arc(cx, cy + 3.35, 1.45, 0.15, PI - 0.15);
    let _ = cr.stroke();

    if s.dnd {
        // Cutout diagonal slash for Do Not Disturb
        cr.set_operator(cairo::Operator::Clear);
        cr.set_line_width(2.8);
        cr.move_to(cx - 5.2, cy - 4.9);
        cr.line_to(cx + 5.2, cy + 4.9);
        let _ = cr.stroke();

        cr.set_operator(cairo::Operator::Over);
        cr.set_source_rgba(fg.r, fg.g, fg.b, 0.88);
        cr.set_line_width(1.38);
        cr.move_to(cx - 5.2, cy - 4.9);
        cr.line_to(cx + 5.2, cy + 4.9);
        let _ = cr.stroke();
    } else if s.count > 0 {
        // Crisp unread dot at top-right with a cutout halo
        let dx = cx + 4.3;
        let dy = cy - 4.3;
        cr.set_operator(cairo::Operator::Clear);
        cr.new_sub_path();
        cr.arc(dx, dy, 3.1, 0.0, 2.0 * PI);
        let _ = cr.fill();

        cr.set_operator(cairo::Operator::Over);
        cr.set_source_rgba(dot_col.r, dot_col.g, dot_col.b, 0.98);
        cr.new_sub_path();
        cr.arc(dx, dy, 2.2, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }

    let _ = cr.pop_group_to_source();
    let _ = cr.paint();
}
