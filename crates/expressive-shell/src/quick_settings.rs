use crate::cairo_helpers;
use crate::icons::{self, VectorIcon};
use crate::tooltip::TooltipRequest;
use expressive_core::audio::{AudioHandle, AudioState};
use expressive_core::backlight::{BacklightHandle, BacklightState};
use expressive_core::bluetooth::{BluetoothHandle, BluetoothState};
use expressive_core::network::{NetworkHandle, NetworkState};
use expressive_core::power_profiles::{PowerProfileHandle, PowerProfileState};
use expressive_core::theme::{Palette, Rgb};
use expressive_core::upower::BatteryState;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Reusable Cairo vector icon widget matching the TopBar's custom rounded-stroke + soft-fill icon set.
/// Automatically inherits the widget's live GTK CSS `color` across `.active`, `:hover`, and theme swaps.
struct VectorIconWidget {
    area: gtk4::DrawingArea,
    icon: Rc<RefCell<VectorIcon>>,
}

impl VectorIconWidget {
    fn new(icon: VectorIcon, icon_size: f64, box_w: i32, box_h: i32) -> Self {
        let icon_rc = Rc::new(RefCell::new(icon));
        let area = gtk4::DrawingArea::builder()
            .content_width(box_w)
            .content_height(box_h)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .can_target(false)
            .build();
        {
            let ic = Rc::clone(&icon_rc);
            area.set_draw_func(move |a, cr, w, h| {
                let col = a.color();
                let fg = Rgb {
                    r: col.red() as f64,
                    g: col.green() as f64,
                    b: col.blue() as f64,
                };
                let alpha = col.alpha() as f64;
                icons::draw_icon(
                    cr,
                    &ic.borrow(),
                    w as f64 * 0.5,
                    h as f64 * 0.5,
                    icon_size,
                    fg,
                    fg,
                    alpha,
                );
            });
        }
        Self {
            area,
            icon: icon_rc,
        }
    }

    fn set_icon(&self, next: VectorIcon) {
        let mut cur = self.icon.borrow_mut();
        if *cur != next {
            *cur = next;
            drop(cur);
            self.area.queue_draw();
        }
    }
}

struct SliderState {
    target_val: f64,
    anim_val: f64,
    dragging: bool,
    muted: bool,
    icon: VectorIcon,
    primary: Rgb,
    on_primary: Rgb,
    track: Rgb,
    on_surface: Rgb,
    outline_variant: Rgb,
    ticking: bool,
    last_frame_us: Option<i64>,
}

pub struct A17Slider {
    pub root: gtk4::DrawingArea,
    state: Rc<RefCell<SliderState>>,
}

impl A17Slider {
    /// Expressive Android 17 slider with asymmetric bar radii, detached vertical handle pill,
    /// smooth external value interpolation, and flipping Cairo vector icon.
    pub fn new(
        icon: VectorIcon,
        initial: f64,
        palette: &Palette,
        on_change: impl Fn(f64) + 'static,
    ) -> Rc<Self> {
        let init = initial.clamp(0.0, 1.0);
        let state = Rc::new(RefCell::new(SliderState {
            target_val: init,
            anim_val: init,
            dragging: false,
            muted: false,
            icon,
            primary: palette.primary_rgb,
            on_primary: palette.on_primary_rgb,
            track: palette.surface_high_rgb,
            on_surface: palette.on_surface_rgb,
            outline_variant: palette.outline_variant_rgb,
            ticking: false,
            last_frame_us: None,
        }));

        let area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .content_height(40)
            .valign(gtk4::Align::Center)
            .build();
        area.set_cursor_from_name(Some("pointer"));

        {
            let st = Rc::clone(&state);
            area.set_draw_func(move |_a, cr, width, height| {
                let s = st.borrow();
                let w = width as f64;
                let h = height as f64;
                let v = s.anim_val.clamp(0.0, 1.0);

                let handle_w = 4.0;
                let gap = 5.0;
                let bar_h = 34.0;
                let bar_y = (h - bar_h) * 0.5;
                let min_x = handle_w * 0.5;
                let max_x = (w - handle_w * 0.5).max(min_x + 1.0);
                let handle_x = min_x + (max_x - min_x) * v;

                let active_rgb = if s.muted {
                    s.outline_variant
                } else {
                    s.primary
                };

                // Left active bar
                let left_w = (handle_x - handle_w * 0.5 - gap).max(0.0);
                if left_w > 1.5 {
                    cr.set_source_rgb(active_rgb.r, active_rgb.g, active_rgb.b);
                    cairo_helpers::asym_rect(cr, 0.0, bar_y, left_w, bar_h, 12.0, 4.0);
                    let _ = cr.fill();
                }

                // Detached tall vertical handle pill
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

                // Right inactive track
                let right_x = handle_x + handle_w * 0.5 + gap;
                let right_w = (w - right_x).max(0.0);
                if right_w > 1.5 {
                    cr.set_source_rgb(s.track.r, s.track.g, s.track.b);
                    cairo_helpers::asym_rect(cr, right_x, bar_y, right_w, bar_h, 4.0, 12.0);
                    let _ = cr.fill();
                }

                // Vector icon: sits near right edge of inactive track while room exists,
                // flips cleanly inside the right edge of the active bar before getting clipped.
                let icon_on_left = right_w < 34.0;
                let icon_cx = if icon_on_left {
                    (left_w - 17.0).max(16.0)
                } else {
                    w - 17.0
                };
                let icon_col = if icon_on_left && !s.muted {
                    s.on_primary
                } else {
                    s.on_surface
                };
                icons::draw_icon(cr, &s.icon, icon_cx, h * 0.5, 16.5, icon_col, icon_col, 1.0);
            });
        }

        let drag = gtk4::GestureDrag::new();
        let start_x = Rc::new(Cell::new(0.0f64));
        let on_change = Rc::new(on_change);
        {
            let st = Rc::clone(&state);
            let a = area.clone();
            let sx = Rc::clone(&start_x);
            let cb = Rc::clone(&on_change);
            drag.connect_drag_begin(move |_, x, _| {
                sx.set(x);
                let w = a.width().max(1) as f64;
                let span = (w - 4.0).max(1.0);
                let v = ((x - 2.0) / span).clamp(0.0, 1.0);
                {
                    let mut s = st.borrow_mut();
                    s.dragging = true;
                    s.target_val = v;
                    s.anim_val = v;
                }
                a.queue_draw();
                cb(v);
            });
        }
        {
            let st = Rc::clone(&state);
            let a = area.clone();
            let sx = Rc::clone(&start_x);
            let cb = Rc::clone(&on_change);
            drag.connect_drag_update(move |_, dx, _| {
                let x = sx.get() + dx;
                let w = a.width().max(1) as f64;
                let span = (w - 4.0).max(1.0);
                let v = ((x - 2.0) / span).clamp(0.0, 1.0);
                {
                    let mut s = st.borrow_mut();
                    s.target_val = v;
                    s.anim_val = v;
                }
                a.queue_draw();
                cb(v);
            });
        }
        {
            let st = Rc::clone(&state);
            drag.connect_drag_end(move |_, _, _| {
                st.borrow_mut().dragging = false;
            });
        }
        area.add_controller(drag);

        Rc::new(Self { root: area, state })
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
        self.root.add_tick_callback(move |area, clock| {
            let now = clock.frame_time();
            let mut s = st.borrow_mut();
            let dt = match s.last_frame_us {
                Some(prev) => ((now - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                None => 1.0 / 60.0,
            };
            s.last_frame_us = Some(now);

            let diff = s.target_val - s.anim_val;
            let keep_going = if s.dragging || diff.abs() < 0.0015 {
                s.anim_val = s.target_val;
                s.ticking = false;
                s.last_frame_us = None;
                false
            } else {
                let k = 1.0 - (-15.0 * dt).exp();
                s.anim_val += diff * k;
                true
            };
            drop(s);
            area.queue_draw();
            if keep_going {
                gtk4::glib::ControlFlow::Continue
            } else {
                gtk4::glib::ControlFlow::Break
            }
        });
    }

    pub fn set_external_value(&self, v: f64, is_muted: bool) {
        let needs_tick = {
            let mut s = self.state.borrow_mut();
            s.muted = is_muted;
            let clamped = v.clamp(0.0, 1.0);
            if !s.dragging {
                s.target_val = clamped;
                (s.target_val - s.anim_val).abs() > 0.0015
            } else {
                false
            }
        };
        if needs_tick {
            self.ensure_tick();
        } else {
            self.root.queue_draw();
        }
    }

    pub fn set_icon(&self, icon: VectorIcon) {
        let changed = {
            let mut s = self.state.borrow_mut();
            if s.icon != icon {
                s.icon = icon;
                true
            } else {
                false
            }
        };
        if changed {
            self.root.queue_draw();
        }
    }

    pub fn update_palette(&self, palette: &Palette) {
        {
            let mut s = self.state.borrow_mut();
            s.primary = palette.primary_rgb;
            s.on_primary = palette.on_primary_rgb;
            s.track = palette.surface_high_rgb;
            s.on_surface = palette.on_surface_rgb;
            s.outline_variant = palette.outline_variant_rgb;
        }
        self.root.queue_draw();
    }
}

struct SplitTileWidget {
    root: gtk4::Box,
    icon_widget: VectorIconWidget,
    chev_widget: VectorIconWidget,
    title_lbl: gtk4::Label,
    sub_lbl: gtk4::Label,
}

impl SplitTileWidget {
    fn new(
        icon: VectorIcon,
        title: &str,
        sub: &str,
        on_toggle: impl Fn() + 'static,
        on_menu: impl Fn() + 'static,
    ) -> Self {
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .css_classes(["qs-split-tile"])
            .height_request(62)
            .hexpand(true)
            .build();
        root.set_cursor_from_name(Some("pointer"));

        let icon_widget = VectorIconWidget::new(icon, 19.0, 46, 46);
        let icon_btn = gtk4::Button::builder()
            .child(&icon_widget.area)
            .css_classes(["qs-split-icon-btn"])
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        icon_btn.set_cursor_from_name(Some("pointer"));
        icon_btn.connect_clicked(move |_| on_toggle());

        let text_col = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(1)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();
        let title_lbl = gtk4::Label::builder()
            .label(title)
            .css_classes(["tile-title"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(12)
            .build();
        let sub_lbl = gtk4::Label::builder()
            .label(sub)
            .css_classes(["tile-sub"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(14)
            .build();
        text_col.append(&title_lbl);
        text_col.append(&sub_lbl);

        let chev_widget = VectorIconWidget::new(VectorIcon::ChevronRight, 13.0, 14, 16);
        chev_widget.area.add_css_class("qs-split-chev");

        root.append(&icon_btn);
        root.append(&text_col);
        root.append(&chev_widget.area);

        // Clicking anywhere on the tile body outside the left toggle button opens its subpage.
        let click = gtk4::GestureClick::builder().button(1).build();
        {
            let ib = icon_btn.clone();
            let r = root.clone();
            click.connect_released(move |_, _, x, y| {
                if let Some(p) = r.compute_point(&ib, &gtk4::graphene::Point::new(x as f32, y as f32))
                {
                    let px = p.x() as f64;
                    let py = p.y() as f64;
                    let w = ib.width() as f64;
                    let h = ib.height() as f64;
                    if px >= 0.0 && px <= w && py >= 0.0 && py <= h {
                        return;
                    }
                }
                on_menu();
            });
        }
        root.add_controller(click);

        Self {
            root,
            icon_widget,
            chev_widget,
            title_lbl,
            sub_lbl,
        }
    }

    fn set_active(&self, active: bool) {
        set_css_class(&self.root, "active", active);
        self.icon_widget.area.queue_draw();
        self.chev_widget.area.queue_draw();
    }

    fn set_icon(&self, icon: VectorIcon) {
        self.icon_widget.set_icon(icon);
    }

    fn set_title(&self, title: &str) {
        self.title_lbl.set_label(title);
    }

    fn set_sub(&self, sub: &str) {
        self.sub_lbl.set_label(sub);
        self.sub_lbl.set_visible(!sub.is_empty());
    }
}

struct WideTileWidget {
    button: gtk4::Button,
    icon_widget: VectorIconWidget,
    title_lbl: gtk4::Label,
    sub_lbl: gtk4::Label,
}

impl WideTileWidget {
    fn new(
        icon: VectorIcon,
        title: &str,
        sub: &str,
        height: i32,
        on_click: impl Fn() + 'static,
    ) -> Self {
        let inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(11)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();

        let icon_widget = VectorIconWidget::new(icon, 18.0, 20, 20);

        let text_col = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(1)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();
        let title_lbl = gtk4::Label::builder()
            .label(title)
            .css_classes(["tile-title"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(15)
            .build();
        let sub_lbl = gtk4::Label::builder()
            .label(sub)
            .css_classes(["tile-sub"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(17)
            .visible(!sub.is_empty())
            .build();
        text_col.append(&title_lbl);
        text_col.append(&sub_lbl);

        inner.append(&icon_widget.area);
        inner.append(&text_col);

        let button = gtk4::Button::builder()
            .child(&inner)
            .css_classes(["qs-wide-tile"])
            .height_request(height)
            .hexpand(true)
            .build();
        button.set_cursor_from_name(Some("pointer"));
        button.connect_clicked(move |_| on_click());

        Self {
            button,
            icon_widget,
            title_lbl,
            sub_lbl,
        }
    }

    fn set_active(&self, active: bool) {
        set_css_class(&self.button, "active", active);
        self.icon_widget.area.queue_draw();
    }

    fn set_icon(&self, icon: VectorIcon) {
        self.icon_widget.set_icon(icon);
    }

    fn set_title(&self, title: &str) {
        self.title_lbl.set_label(title);
    }

    fn set_sub(&self, sub: &str) {
        self.sub_lbl.set_label(sub);
        self.sub_lbl.set_visible(!sub.is_empty());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QsHeaderAction {
    Wallpapers,
    Lock,
    Session,
}

pub struct QuickSettingsView {
    pub root: gtk4::Stack,
    bri_row: gtk4::Box,
    bri_slider: Rc<A17Slider>,
    bri_dark_btn: gtk4::Button,
    bri_dark_icon: VectorIconWidget,
    vol_slider: Rc<A17Slider>,
    sub_vol_slider: Rc<A17Slider>,
    sub_vol_pct: gtk4::Label,
    sub_vol_mute_btn: gtk4::Button,
    sub_vol_mute_icon: VectorIconWidget,
    wifi_tile: SplitTileWidget,
    bt_tile: SplitTileWidget,
    mic_tile: WideTileWidget,
    dark_tile: WideTileWidget,
    dnd_tile: WideTileWidget,
    ppd_tile: WideTileWidget,
    sound_tile: SplitTileWidget,
    viz_tile: WideTileWidget,
    footer_left: gtk4::Label,
    footer_right: gtk4::Label,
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
    has_brightness: Cell<bool>,
    active_page: Rc<RefCell<String>>,
    on_height_change: Rc<RefCell<Option<Box<dyn Fn(f64)>>>>,
    on_tooltip: Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>>,
    on_header_action: Rc<RefCell<Option<Box<dyn Fn(QsHeaderAction)>>>>,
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
            .transition_duration(210)
            .hhomogeneous(false)
            .vhomogeneous(false)
            .hexpand(true)
            .vexpand(true)
            .build();

        let active_page = Rc::new(RefCell::new("main".to_string()));
        let on_height_change: Rc<RefCell<Option<Box<dyn Fn(f64)>>>> = Rc::new(RefCell::new(None));
        let on_tooltip: Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>> =
            Rc::new(RefCell::new(None));
        let on_header_action: Rc<RefCell<Option<Box<dyn Fn(QsHeaderAction)>>>> =
            Rc::new(RefCell::new(None));
        let on_toggle_dark = Rc::new(on_toggle_dark);

        let notify_page = {
            let root_c = root.clone();
            let page_rc = Rc::clone(&active_page);
            let hc_rc = Rc::clone(&on_height_change);
            let tip_rc = Rc::clone(&on_tooltip);
            Rc::new(move |page: &str| {
                emit_tooltip(
                    &tip_rc,
                    TooltipRequest::Hide {
                        target: None,
                        immediate: true,
                    },
                );
                *page_rc.borrow_mut() = page.to_string();
                root_c.set_visible_child_name(page);
                if let Some(cb) = hc_rc.borrow().as_ref() {
                    cb(0.0);
                }
            })
        };

        // =====================================================================
        // PAGE 1: Main Quick Settings View
        // =====================================================================
        let main_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(11)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();

        // 1. Top Action Header Row (Wallpapers, Settings, Customize, SysMon, Lock | Power)
        let header_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();

        let hdr_actions = [
            (VectorIcon::Wallpaper, "Wallpapers", Some(QsHeaderAction::Wallpapers)),
            (VectorIcon::Settings, "Shell settings", None),
            (VectorIcon::Customize, "Customize bar & controls", None),
            (VectorIcon::SysMon, "System monitor", None),
            (VectorIcon::Lock, "Lock screen", Some(QsHeaderAction::Lock)),
        ];
        for (icon, tip, act) in hdr_actions {
            let iw = VectorIconWidget::new(icon, 16.5, 32, 32);
            let btn = gtk4::Button::builder()
                .child(&iw.area)
                .css_classes(["qs-hdr-btn"])
                .valign(gtk4::Align::Center)
                .build();
            btn.set_cursor_from_name(Some("pointer"));
            bind_floating_tooltip(&btn, tip, &on_tooltip);
            if let Some(a) = act {
                let ha = Rc::clone(&on_header_action);
                btn.connect_clicked(move |_| {
                    if let Some(cb) = ha.borrow().as_ref() {
                        cb(a);
                    }
                });
            }
            header_row.append(&btn);
        }

        let hdr_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        hdr_spacer.set_hexpand(true);
        header_row.append(&hdr_spacer);

        let pwr_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(4)
            .valign(gtk4::Align::Center)
            .build();
        let pwr_icon = VectorIconWidget::new(VectorIcon::Power, 16.0, 18, 20);
        let pwr_chev = VectorIconWidget::new(VectorIcon::ChevronDown, 12.0, 12, 16);
        pwr_chev.area.add_css_class("qs-power-chev");
        pwr_inner.append(&pwr_icon.area);
        pwr_inner.append(&pwr_chev.area);
        let pwr_btn = gtk4::Button::builder()
            .child(&pwr_inner)
            .css_classes(["qs-power-btn"])
            .valign(gtk4::Align::Center)
            .build();
        pwr_btn.set_cursor_from_name(Some("pointer"));
        bind_floating_tooltip(&pwr_btn, "Session & power", &on_tooltip);
        {
            let ha = Rc::clone(&on_header_action);
            pwr_btn.connect_clicked(move |_| {
                if let Some(cb) = ha.borrow().as_ref() {
                    cb(QsHeaderAction::Session);
                }
            });
        }
        header_row.append(&pwr_btn);

        // 2. Brightness Slider + Circular Dark/Light Companion Button
        let bri_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();
        let bl_h = Rc::clone(&backlight_handle);
        let bri_slider = A17Slider::new(VectorIcon::Brightness, 1.0, palette, move |v| {
            bl_h.set_brightness(v.max(0.02));
        });
        let bri_dark_icon = VectorIconWidget::new(
            if palette.dark_mode {
                VectorIcon::Moon
            } else {
                VectorIcon::Brightness
            },
            16.5,
            34,
            34,
        );
        let bri_dark_btn = gtk4::Button::builder()
            .child(&bri_dark_icon.area)
            .css_classes(if palette.dark_mode {
                vec!["qs-circle-btn", "active"]
            } else {
                vec!["qs-circle-btn"]
            })
            .valign(gtk4::Align::Center)
            .build();
        bri_dark_btn.set_cursor_from_name(Some("pointer"));
        bind_floating_tooltip(&bri_dark_btn, "Toggle dark / light theme", &on_tooltip);
        {
            let td = Rc::clone(&on_toggle_dark);
            bri_dark_btn.connect_clicked(move |_| td());
        }
        bri_row.append(&bri_slider.root);
        bri_row.append(&bri_dark_btn);

        // 3. Volume Slider + Circular Audio Settings Button
        let vol_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();
        let ah_vol = Rc::clone(&audio_handle);
        let vol_slider = A17Slider::new(
            VectorIcon::Volume {
                volume: 0.5,
                muted: false,
            },
            0.5,
            palette,
            move |v| {
                ah_vol.set_volume(v);
            },
        );
        let mix_icon = VectorIconWidget::new(VectorIcon::Settings, 16.5, 34, 34);
        let mix_btn = gtk4::Button::builder()
            .child(&mix_icon.area)
            .css_classes(["qs-circle-btn"])
            .valign(gtk4::Align::Center)
            .build();
        mix_btn.set_cursor_from_name(Some("pointer"));
        bind_floating_tooltip(&mix_btn, "Sound & volume", &on_tooltip);
        {
            let np = Rc::clone(&notify_page);
            mix_btn.connect_clicked(move |_| np("audio"));
        }
        vol_row.append(&vol_slider.root);
        vol_row.append(&mix_btn);

        // 4. Expressive 2-Column Tile Grid
        let row1 = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .homogeneous(true)
            .build();
        let wifi_tile = SplitTileWidget::new(
            VectorIcon::Wifi {
                enabled: false,
                connected: false,
                strength: 0,
            },
            "Wi-Fi",
            "Off",
            {
                let nh = Rc::clone(&net_handle);
                move || nh.toggle_wifi()
            },
            {
                let nh = Rc::clone(&net_handle);
                let np = Rc::clone(&notify_page);
                move || {
                    nh.request_scan();
                    np("wifi");
                }
            },
        );
        let bt_tile = SplitTileWidget::new(
            VectorIcon::Bluetooth {
                powered: false,
                connected: false,
            },
            "Bluetooth",
            "Off",
            {
                let bh = Rc::clone(&bt_handle);
                move || bh.toggle_power()
            },
            {
                let np = Rc::clone(&notify_page);
                move || np("bluetooth")
            },
        );
        row1.append(&wifi_tile.root);
        row1.append(&bt_tile.root);

        let row2 = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .homogeneous(true)
            .build();
        let mic_tile = WideTileWidget::new(
            VectorIcon::Mic { muted: false },
            "Microphone",
            "Active",
            58,
            {
                let ah = Rc::clone(&audio_handle);
                move || ah.toggle_mic_mute()
            },
        );
        let dark_tile = WideTileWidget::new(
            VectorIcon::ThemeSwitch {
                dark: palette.dark_mode,
            },
            if palette.dark_mode {
                "Dark theme"
            } else {
                "Light theme"
            },
            "",
            58,
            {
                let td = Rc::clone(&on_toggle_dark);
                move || td()
            },
        );
        dark_tile.set_active(palette.dark_mode);
        row2.append(&mic_tile.button);
        row2.append(&dark_tile.button);

        let row3 = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .homogeneous(true)
            .build();
        let dnd_tile_active_cb = Rc::new(on_toggle_dnd);
        let dnd_btn_slot: Rc<RefCell<Option<gtk4::Button>>> = Rc::new(RefCell::new(None));
        let dnd_sub_slot: Rc<RefCell<Option<gtk4::Label>>> = Rc::new(RefCell::new(None));
        let dnd_icon_slot: Rc<RefCell<Option<Rc<RefCell<VectorIcon>>>>> =
            Rc::new(RefCell::new(None));
        let dnd_area_slot: Rc<RefCell<Option<gtk4::DrawingArea>>> = Rc::new(RefCell::new(None));
        let dnd_tile = WideTileWidget::new(
            VectorIcon::Bell {
                dnd: false,
                unread: false,
            },
            "Do Not Disturb",
            "Notifications on",
            58,
            {
                let cb = Rc::clone(&dnd_tile_active_cb);
                let bs = Rc::clone(&dnd_btn_slot);
                let ss = Rc::clone(&dnd_sub_slot);
                let is = Rc::clone(&dnd_icon_slot);
                let ar = Rc::clone(&dnd_area_slot);
                move || {
                    let active = cb();
                    if let Some(btn) = bs.borrow().as_ref() {
                        set_css_class(btn, "active", active);
                    }
                    if let Some(sub) = ss.borrow().as_ref() {
                        sub.set_label(if active {
                            "Notifications muted"
                        } else {
                            "Notifications on"
                        });
                    }
                    if let Some(ic) = is.borrow().as_ref() {
                        *ic.borrow_mut() = VectorIcon::Bell {
                            dnd: active,
                            unread: false,
                        };
                    }
                    if let Some(a) = ar.borrow().as_ref() {
                        a.queue_draw();
                    }
                }
            },
        );
        *dnd_btn_slot.borrow_mut() = Some(dnd_tile.button.clone());
        *dnd_sub_slot.borrow_mut() = Some(dnd_tile.sub_lbl.clone());
        *dnd_icon_slot.borrow_mut() = Some(Rc::clone(&dnd_tile.icon_widget.icon));
        *dnd_area_slot.borrow_mut() = Some(dnd_tile.icon_widget.area.clone());

        let ppd_tile = WideTileWidget::new(
            VectorIcon::PowerProfile {
                mode: "balanced".to_string(),
            },
            "Power",
            "Balanced",
            58,
            {
                let ph = Rc::clone(&ppd_handle);
                move || ph.cycle()
            },
        );
        row3.append(&dnd_tile.button);
        row3.append(&ppd_tile.button);

        let row4 = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .homogeneous(true)
            .build();
        let sound_tile = SplitTileWidget::new(
            VectorIcon::Volume {
                volume: 0.5,
                muted: false,
            },
            "Sound",
            "50%",
            {
                let ah = Rc::clone(&audio_handle);
                move || ah.toggle_mute()
            },
            {
                let np = Rc::clone(&notify_page);
                move || np("audio")
            },
        );
        sound_tile.set_active(true);

        let viz_on = Rc::new(Cell::new(true));
        let viz_btn_slot: Rc<RefCell<Option<gtk4::Button>>> = Rc::new(RefCell::new(None));
        let viz_sub_slot: Rc<RefCell<Option<gtk4::Label>>> = Rc::new(RefCell::new(None));
        let viz_area_slot: Rc<RefCell<Option<gtk4::DrawingArea>>> = Rc::new(RefCell::new(None));
        let viz_tile = WideTileWidget::new(
            VectorIcon::Visualizer,
            "Visualizer",
            "Top bar bars",
            62,
            {
                let vo = Rc::clone(&viz_on);
                let bs = Rc::clone(&viz_btn_slot);
                let ss = Rc::clone(&viz_sub_slot);
                let ar = Rc::clone(&viz_area_slot);
                move || {
                    let next = !vo.get();
                    vo.set(next);
                    if let Some(btn) = bs.borrow().as_ref() {
                        set_css_class(btn, "active", next);
                    }
                    if let Some(sub) = ss.borrow().as_ref() {
                        sub.set_label(if next { "Top bar bars" } else { "Off" });
                    }
                    if let Some(a) = ar.borrow().as_ref() {
                        a.queue_draw();
                    }
                    on_toggle_viz(next);
                }
            },
        );
        viz_tile.set_active(true);
        *viz_btn_slot.borrow_mut() = Some(viz_tile.button.clone());
        *viz_sub_slot.borrow_mut() = Some(viz_tile.sub_lbl.clone());
        *viz_area_slot.borrow_mut() = Some(viz_tile.icon_widget.area.clone());

        row4.append(&sound_tile.root);
        row4.append(&viz_tile.button);

        // 5. Subtle Borderless Footer Readout
        let footer_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .margin_top(2)
            .build();
        let footer_left = gtk4::Label::builder()
            .label("Umbriel · Desktop")
            .css_classes(["qs-footer-text"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();
        let footer_right = gtk4::Label::builder()
            .label("PSS -- MiB")
            .css_classes(["qs-footer-text"])
            .halign(gtk4::Align::End)
            .build();
        footer_row.append(&footer_left);
        footer_row.append(&footer_right);

        main_box.append(&header_row);
        main_box.append(&bri_row);
        main_box.append(&vol_row);
        main_box.append(&row1);
        main_box.append(&row2);
        main_box.append(&row3);
        main_box.append(&row4);
        main_box.append(&footer_row);

        // =====================================================================
        // PAGE 2: Wi-Fi Subpage
        // =====================================================================
        let wifi_page = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(12)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();

        let wifi_hdr = build_subpage_header(
            "Internet & Wi-Fi",
            &on_tooltip,
            {
                let np = Rc::clone(&notify_page);
                move || np("main")
            },
            Some({
                let nh = Rc::clone(&net_handle);
                Box::new(move || nh.request_scan())
            }),
        );

        let pending_wifi: Rc<RefCell<Option<(String, String)>>> = Rc::new(RefCell::new(None));
        let wifi_pw_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .visible(false)
            .build();
        let wifi_pw_entry = gtk4::PasswordEntry::builder()
            .placeholder_text("Wi-Fi password…")
            .show_peek_icon(true)
            .css_classes(["qs-pw-entry"])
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
            .spacing(12)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();
        let bt_hdr = build_subpage_header(
            "Bluetooth",
            &on_tooltip,
            {
                let np = Rc::clone(&notify_page);
                move || np("main")
            },
            Some({
                let bh = Rc::clone(&bt_handle);
                Box::new(move || bh.set_discovery(true))
            }),
        );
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
        // PAGE 4: Sound & Volume Subpage
        // =====================================================================
        let audio_page = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(12)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();
        let audio_hdr = build_subpage_header(
            "Sound & volume",
            &on_tooltip,
            {
                let np = Rc::clone(&notify_page);
                move || np("main")
            },
            None,
        );

        let sub_vol_hdr = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .build();
        let sub_vol_lbl = gtk4::Label::builder()
            .label("Output volume")
            .css_classes(["qs-section-label"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();
        let sub_vol_pct = gtk4::Label::builder()
            .label("50%")
            .css_classes(["qs-section-label"])
            .halign(gtk4::Align::End)
            .build();
        sub_vol_hdr.append(&sub_vol_lbl);
        sub_vol_hdr.append(&sub_vol_pct);

        let sub_vol_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();
        let ah_sub = Rc::clone(&audio_handle);
        let sub_vol_slider = A17Slider::new(
            VectorIcon::Volume {
                volume: 0.5,
                muted: false,
            },
            0.5,
            palette,
            move |v| {
                ah_sub.set_volume(v);
            },
        );
        let sub_vol_mute_icon = VectorIconWidget::new(
            VectorIcon::Volume {
                volume: 0.5,
                muted: false,
            },
            16.5,
            34,
            34,
        );
        let sub_vol_mute_btn = gtk4::Button::builder()
            .child(&sub_vol_mute_icon.area)
            .css_classes(["qs-circle-btn"])
            .valign(gtk4::Align::Center)
            .build();
        sub_vol_mute_btn.set_cursor_from_name(Some("pointer"));
        bind_floating_tooltip(&sub_vol_mute_btn, "Mute / unmute", &on_tooltip);
        {
            let ah = Rc::clone(&audio_handle);
            sub_vol_mute_btn.connect_clicked(move |_| ah.toggle_mute());
        }
        sub_vol_row.append(&sub_vol_slider.root);
        sub_vol_row.append(&sub_vol_mute_btn);

        let audio_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .build();
        let sinks_title = gtk4::Label::builder()
            .label("Output devices")
            .css_classes(["qs-section-label"])
            .halign(gtk4::Align::Start)
            .build();
        let audio_sinks_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .build();
        let apps_title = gtk4::Label::builder()
            .label("Applications")
            .css_classes(["qs-section-label"])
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
        audio_page.append(&sub_vol_hdr);
        audio_page.append(&sub_vol_row);
        audio_page.append(&audio_scroll);

        root.add_named(&main_box, Some("main"));
        root.add_named(&wifi_page, Some("wifi"));
        root.add_named(&bt_page, Some("bluetooth"));
        root.add_named(&audio_page, Some("audio"));

        Rc::new(Self {
            root,
            bri_row,
            bri_slider,
            bri_dark_btn,
            bri_dark_icon,
            vol_slider,
            sub_vol_slider,
            sub_vol_pct,
            sub_vol_mute_btn,
            sub_vol_mute_icon,
            wifi_tile,
            bt_tile,
            mic_tile,
            dark_tile,
            dnd_tile,
            ppd_tile,
            sound_tile,
            viz_tile,
            footer_left,
            footer_right,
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
            has_brightness: Cell::new(true),
            active_page,
            on_height_change,
            on_tooltip,
            on_header_action,
        })
    }

    pub fn set_on_height_change(&self, cb: impl Fn(f64) + 'static) {
        *self.on_height_change.borrow_mut() = Some(Box::new(cb));
    }

    pub fn set_on_tooltip(&self, cb: impl Fn(TooltipRequest) + 'static) {
        *self.on_tooltip.borrow_mut() = Some(Box::new(cb));
    }

    pub fn set_on_header_action(&self, cb: impl Fn(QsHeaderAction) + 'static) {
        *self.on_header_action.borrow_mut() = Some(Box::new(cb));
    }

    pub fn preferred_height(&self) -> f64 {
        match self.active_page.borrow().as_str() {
            "main" => {
                let base = 418.0;
                if self.has_brightness.get() {
                    base + 51.0
                } else {
                    base
                }
            }
            "audio" => 448.0,
            _ => 420.0,
        }
    }

    pub fn go_back_if_subpage(&self) -> bool {
        if self.active_page.borrow().as_str() != "main" {
            self.reset_to_main();
            if let Some(cb) = self.on_height_change.borrow().as_ref() {
                cb(self.preferred_height());
            }
            true
        } else {
            false
        }
    }

    pub fn reset_to_main(&self) {
        *self.active_page.borrow_mut() = "main".to_string();
        self.root.set_visible_child_name("main");
        self.wifi_pw_box.set_visible(false);
    }

    pub fn open_audio_page(&self) {
        *self.active_page.borrow_mut() = "audio".to_string();
        self.root.set_visible_child_name("audio");
        self.wifi_pw_box.set_visible(false);
        if let Some(cb) = self.on_height_change.borrow().as_ref() {
            cb(self.preferred_height());
        }
    }

    pub fn set_dnd_visual(&self, active: bool) {
        self.dnd_tile.set_active(active);
        self.dnd_tile.set_icon(VectorIcon::Bell {
            dnd: active,
            unread: false,
        });
        self.dnd_tile.set_sub(if active {
            "Notifications muted"
        } else {
            "Notifications on"
        });
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.vol_slider.update_palette(palette);
        self.sub_vol_slider.update_palette(palette);
        self.bri_slider.update_palette(palette);

        set_css_class(&self.bri_dark_btn, "active", palette.dark_mode);
        self.bri_dark_icon.set_icon(if palette.dark_mode {
            VectorIcon::Moon
        } else {
            VectorIcon::Brightness
        });
        self.bri_dark_icon.area.queue_draw();

        self.dark_tile.set_active(palette.dark_mode);
        self.dark_tile.set_icon(VectorIcon::ThemeSwitch {
            dark: palette.dark_mode,
        });
        self.dark_tile.set_title(if palette.dark_mode {
            "Dark theme"
        } else {
            "Light theme"
        });
        self.wifi_tile.icon_widget.area.queue_draw();
        self.wifi_tile.chev_widget.area.queue_draw();
        self.bt_tile.icon_widget.area.queue_draw();
        self.bt_tile.chev_widget.area.queue_draw();
        self.mic_tile.icon_widget.area.queue_draw();
        self.dnd_tile.icon_widget.area.queue_draw();
        self.ppd_tile.icon_widget.area.queue_draw();
        self.sound_tile.icon_widget.area.queue_draw();
        self.sound_tile.chev_widget.area.queue_draw();
        self.viz_tile.icon_widget.area.queue_draw();
    }

    pub fn update_battery(&self, state: &BatteryState) {
        if state.has_battery {
            self.footer_left.set_label(&format!(
                "Umbriel · {}{}%",
                if state.charging { "Charging " } else { "Battery " },
                state.percent
            ));
        } else {
            self.footer_left.set_label("Umbriel · Desktop");
        }
    }

    pub fn update_audio(&self, state: &AudioState) {
        let pct = (state.volume * 100.0).round() as i32;
        let vol_icon = VectorIcon::Volume {
            volume: state.volume,
            muted: state.muted,
        };
        self.vol_slider.set_icon(vol_icon.clone());
        self.vol_slider
            .set_external_value(state.volume.min(1.0), state.muted);
        self.sub_vol_slider.set_icon(vol_icon.clone());
        self.sub_vol_slider
            .set_external_value(state.volume.min(1.0), state.muted);

        if state.muted {
            self.sub_vol_pct.set_label("Muted");
        } else {
            self.sub_vol_pct.set_label(&format!("{pct}%"));
        }
        set_css_class(&self.sub_vol_mute_btn, "danger", state.muted);
        self.sub_vol_mute_icon.set_icon(vol_icon.clone());
        self.sub_vol_mute_icon.area.queue_draw();

        // Sound SplitTile
        let pct_str = format!("{pct}%");
        self.sound_tile.set_active(!state.muted);
        self.sound_tile.set_icon(vol_icon);
        self.sound_tile.set_sub(if state.muted {
            "Muted"
        } else {
            &pct_str
        });

        // Microphone WideTile
        self.mic_tile.set_active(!state.mic_muted);
        self.mic_tile.set_icon(VectorIcon::Mic {
            muted: state.mic_muted,
        });
        self.mic_tile
            .set_sub(if state.mic_muted { "Muted" } else { "Active" });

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
                scale.set_width_request(100);
                scale.set_draw_value(false);
                {
                    let idx = stream.index;
                    let ah = Rc::clone(&self.audio_handle);
                    scale.connect_value_changed(move |s| ah.set_app_volume(idx, s.value()));
                }
                let mute_ic = VectorIconWidget::new(
                    VectorIcon::Volume {
                        volume: stream.volume,
                        muted: stream.muted,
                    },
                    14.5,
                    24,
                    24,
                );
                let mute_b = gtk4::Button::builder()
                    .child(&mute_ic.area)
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
        let prev = self.has_brightness.replace(state.available);
        self.bri_row.set_visible(state.available);
        if state.available {
            self.bri_slider.set_external_value(state.brightness, false);
        }
        if prev != state.available
            && let Some(cb) = self.on_height_change.borrow().as_ref()
        {
            cb(self.preferred_height());
        }
    }

    pub fn update_network(&self, state: &NetworkState) {
        if state.has_wifi {
            self.wifi_tile.set_icon(VectorIcon::Wifi {
                enabled: state.wifi_enabled,
                connected: state.wifi_connected,
                strength: state.wifi_strength,
            });
            self.wifi_tile.set_title("Wi-Fi");
            self.wifi_tile.set_active(state.wifi_enabled);
            if state.wifi_enabled {
                if state.wifi_connected && !state.active_ssid.is_empty() {
                    self.wifi_tile.set_sub(&state.active_ssid);
                } else {
                    self.wifi_tile.set_sub("Networks available");
                }
            } else {
                self.wifi_tile.set_sub("Off");
            }
        } else {
            self.wifi_tile.set_icon(VectorIcon::Ethernet);
            self.wifi_tile.set_title("Ethernet");
            self.wifi_tile.set_active(state.ethernet_connected);
            self.wifi_tile.set_sub(if state.ethernet_connected {
                "Connected"
            } else {
                "Disconnected"
            });
        }

        clear_box(&self.wifi_list_box);
        if state.networks.is_empty() {
            let lbl = gtk4::Label::builder()
                .label(if state.wifi_enabled {
                    "No networks found — click refresh"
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
            let inner = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(9)
                .valign(gtk4::Align::Center)
                .build();
            let ic = VectorIconWidget::new(
                VectorIcon::Wifi {
                    enabled: true,
                    connected: true,
                    strength: net.strength,
                },
                15.0,
                16,
                16,
            );
            let status = if net.active { " · Connected" } else { "" };
            let name_lbl = gtk4::Label::builder()
                .label(&format!("{} ({}%){}", net.ssid, net.strength, status))
                .halign(gtk4::Align::Start)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .hexpand(true)
                .build();
            inner.append(&ic.area);
            inner.append(&name_lbl);
            if net.secured {
                let lock_ic = VectorIconWidget::new(VectorIcon::Lock, 13.0, 14, 14);
                inner.append(&lock_ic.area);
            }

            let btn = gtk4::Button::builder()
                .child(&inner)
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
                    pw_entry.set_placeholder_text(Some(&format!("Password for {ssid}…")));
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
        let connected = state.powered && !state.connected_name.is_empty();
        self.bt_tile.set_active(state.powered);
        self.bt_tile.set_icon(VectorIcon::Bluetooth {
            powered: state.powered,
            connected,
        });
        if !state.available {
            self.bt_tile.set_sub("Unavailable");
        } else if state.powered {
            if connected {
                self.bt_tile.set_sub(&state.connected_name);
            } else {
                self.bt_tile.set_sub("On");
            }
        } else {
            self.bt_tile.set_sub("Off");
        }

        clear_box(&self.bt_list_box);
        if state.devices.is_empty() {
            let lbl = gtk4::Label::builder()
                .label(if state.powered {
                    "No Bluetooth devices — click refresh"
                } else {
                    "Bluetooth is turned off"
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
            let inner = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(9)
                .valign(gtk4::Align::Center)
                .build();
            let ic = VectorIconWidget::new(
                VectorIcon::Bluetooth {
                    powered: true,
                    connected: dev.connected,
                },
                15.0,
                16,
                16,
            );
            let lbl = gtk4::Label::builder()
                .label(&format!("{}  ·  {}", dev.name, status))
                .halign(gtk4::Align::Start)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .hexpand(true)
                .build();
            inner.append(&ic.area);
            inner.append(&lbl);

            let btn = gtk4::Button::builder()
                .child(&inner)
                .css_classes(if dev.connected {
                    vec!["list-row", "active"]
                } else {
                    vec!["list-row"]
                })
                .build();
            let path = dev.path.clone();
            let dev_connected = dev.connected;
            let bh = Rc::clone(&self.bt_handle);
            btn.connect_clicked(move |_| {
                if dev_connected {
                    bh.disconnect(path.clone());
                } else {
                    bh.connect(path.clone());
                }
            });
            self.bt_list_box.append(&btn);
        }
    }

    pub fn update_power_profile(&self, state: &PowerProfileState) {
        let (label, active) = match state.active.as_str() {
            "performance" => ("Performance", true),
            "power-saver" => ("Power Saver", true),
            _ => ("Balanced", false),
        };
        self.ppd_tile.set_icon(VectorIcon::PowerProfile {
            mode: state.active.clone(),
        });
        self.ppd_tile.set_sub(label);
        self.ppd_tile.set_active(active);
    }

    pub fn refresh_stats(&self) {
        let (pss, _rss) = expressive_core::read_self_memory_mib();
        self.footer_right.set_label(&format!("PSS {pss:.1} MiB"));
    }
}

fn emit_tooltip(
    cb_slot: &Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>>,
    req: TooltipRequest,
) {
    if let Some(cb) = cb_slot.borrow().as_ref() {
        cb(req);
    }
}

fn bind_floating_tooltip(
    btn: &gtk4::Button,
    text: &str,
    cb_slot: &Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>>,
) {
    let motion = gtk4::EventControllerMotion::new();
    {
        let w = btn.clone().upcast::<gtk4::Widget>();
        let tip = text.to_string();
        let slot = Rc::clone(cb_slot);
        motion.connect_enter(move |_, _, _| {
            emit_tooltip(
                &slot,
                TooltipRequest::Show {
                    target: w.clone(),
                    text: tip.clone(),
                },
            );
        });
    }
    {
        let w = btn.clone().upcast::<gtk4::Widget>();
        let slot = Rc::clone(cb_slot);
        motion.connect_leave(move |_| {
            emit_tooltip(
                &slot,
                TooltipRequest::Hide {
                    target: Some(w.clone()),
                    immediate: false,
                },
            );
        });
    }
    btn.add_controller(motion);

    let w_click = btn.clone().upcast::<gtk4::Widget>();
    let slot_click = Rc::clone(cb_slot);
    btn.connect_clicked(move |_| {
        emit_tooltip(
            &slot_click,
            TooltipRequest::Hide {
                target: Some(w_click.clone()),
                immediate: true,
            },
        );
    });
}

fn build_subpage_header(
    title: &str,
    on_tooltip: &Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>>,
    on_back: impl Fn() + 'static,
    on_refresh: Option<Box<dyn Fn()>>,
) -> gtk4::Box {
    let hdr = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(10)
        .valign(gtk4::Align::Center)
        .build();

    let back_ic = VectorIconWidget::new(VectorIcon::ArrowLeft, 15.5, 32, 32);
    let back = gtk4::Button::builder()
        .child(&back_ic.area)
        .css_classes(["qs-sub-hdr-btn"])
        .build();
    back.set_cursor_from_name(Some("pointer"));
    bind_floating_tooltip(&back, "Back", on_tooltip);
    back.connect_clicked(move |_| on_back());

    let lbl = gtk4::Label::builder()
        .label(title)
        .css_classes(["qs-title"])
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .build();

    hdr.append(&back);
    hdr.append(&lbl);

    if let Some(cb) = on_refresh {
        let ref_ic = VectorIconWidget::new(VectorIcon::Refresh, 15.0, 32, 32);
        let btn = gtk4::Button::builder()
            .child(&ref_ic.area)
            .css_classes(["qs-sub-hdr-btn"])
            .build();
        btn.set_cursor_from_name(Some("pointer"));
        bind_floating_tooltip(&btn, "Refresh", on_tooltip);
        btn.connect_clicked(move |_| cb());
        hdr.append(&btn);
    }
    hdr
}

fn set_css_class(widget: &impl IsA<gtk4::Widget>, class: &str, active: bool) {
    if active {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

fn clear_box(b: &gtk4::Box) {
    while let Some(child) = b.first_child() {
        b.remove(&child);
    }
}
