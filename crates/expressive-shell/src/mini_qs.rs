use crate::cairo_helpers;
use expressive_core::theme::{Palette, Rgb};
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct SliderColors {
    primary: Rgb,
    on_primary: Rgb,
    track: Rgb,
    on_surface: Rgb,
}

pub struct A17Slider {
    pub root: gtk4::Overlay,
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
        root.set_height_request(40);

        let value = Rc::new(Cell::new(initial.clamp(0.0, 1.0)));
        let colors = Rc::new(RefCell::new(SliderColors {
            primary: palette.primary_rgb,
            on_primary: palette.on_primary_rgb,
            track: palette.surface_high_rgb,
            on_surface: palette.on_surface_rgb,
        }));

        let area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .content_height(40)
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
            let cols = Rc::clone(&colors);
            let r_ic = right_icon.clone();
            let l_ic = left_icon.clone();
            area.set_draw_func(move |_a, cr, width, height| {
                let w = width as f64;
                let h = height as f64;
                let v = val.get().clamp(0.0, 1.0);
                let c = cols.borrow();

                let handle_w = 4.0;
                let gap = 5.0;
                let bar_h = 34.0;
                let bar_y = (h - bar_h) * 0.5;
                let min_x = handle_w * 0.5;
                let max_x = (w - handle_w * 0.5).max(min_x + 1.0);
                let handle_x = min_x + (max_x - min_x) * v;

                // Left active track (12px outer radius, 4px inner radius)
                let left_w = (handle_x - handle_w * 0.5 - gap).max(0.0);
                if left_w > 1.5 {
                    cr.set_source_rgb(c.primary.r, c.primary.g, c.primary.b);
                    cairo_helpers::asym_rect(cr, 0.0, bar_y, left_w, bar_h, 12.0, 4.0);
                    let _ = cr.fill();
                }

                // Detached tall vertical handle pill
                cr.set_source_rgb(c.primary.r, c.primary.g, c.primary.b);
                cairo_helpers::rounded_rect(
                    cr,
                    handle_x - handle_w * 0.5,
                    1.0,
                    handle_w,
                    h - 2.0,
                    2.0,
                );
                let _ = cr.fill();

                // Right inactive track (4px inner radius, 12px outer radius)
                let right_x = handle_x + handle_w * 0.5 + gap;
                let right_w = (w - right_x).max(0.0);
                if right_w > 1.5 {
                    cr.set_source_rgb(c.track.r, c.track.g, c.track.b);
                    cairo_helpers::asym_rect(cr, right_x, bar_y, right_w, bar_h, 4.0, 12.0);
                    let _ = cr.fill();
                }

                // Flip icon to left of handle before right track gets too narrow
                let icon_on_left = right_w < 36.0;
                r_ic.set_visible(!icon_on_left);
                l_ic.set_visible(icon_on_left);
                let _ = (c.on_primary, c.on_surface);
            });
        }

        let drag = gtk4::GestureDrag::new();
        let start_x = Rc::new(Cell::new(0.0f64));
        let on_change = Rc::new(on_change);
        {
            let val = Rc::clone(&value);
            let a = area.clone();
            let sx = Rc::clone(&start_x);
            let cb = Rc::clone(&on_change);
            drag.connect_drag_begin(move |_, x, _| {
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
        area.add_controller(drag);

        root.set_child(Some(&area));
        root.add_overlay(&right_icon);
        root.add_overlay(&left_icon);

        Rc::new(Self {
            root,
            colors,
            area,
        })
    }

    pub fn update_palette(&self, palette: &Palette) {
        let mut c = self.colors.borrow_mut();
        c.primary = palette.primary_rgb;
        c.on_primary = palette.on_primary_rgb;
        c.track = palette.surface_high_rgb;
        c.on_surface = palette.on_surface_rgb;
        drop(c);
        self.area.queue_draw();
    }
}

pub struct MiniQsView {
    pub root: gtk4::Box,
    vol_slider: Rc<A17Slider>,
    bri_slider: Rc<A17Slider>,
    mem_label: gtk4::Label,
    dark_btn: gtk4::Button,
}

impl MiniQsView {
    pub fn new(
        palette: &Palette,
        on_switch_media: impl Fn() + 'static,
        on_toggle_dark: impl Fn() + 'static,
        on_toggle_viz: impl Fn(bool) + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(12)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .hexpand(true)
            .vexpand(true)
            .build();

        // Header row with direct morph button back to MediaShade
        let header = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();

        let title = gtk4::Label::builder()
            .label("Quick Settings · PoC")
            .css_classes(["qs-title"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();

        let morph_media_btn = gtk4::Button::builder()
            .label("← Media Shade")
            .css_classes(["topbar-pill"])
            .build();
        morph_media_btn.connect_clicked(move |_| on_switch_media());

        header.append(&title);
        header.append(&morph_media_btn);

        // Two M3E Quick Toggle tiles
        let tiles_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .homogeneous(true)
            .build();

        let dark_btn = gtk4::Button::builder()
            .label(if palette.dark_mode {
                "󰖔  Dark Theme"
            } else {
                "󰖙  Light Theme"
            })
            .css_classes(["qs-tile", "active"])
            .build();
        dark_btn.connect_clicked(move |_| on_toggle_dark());

        let viz_on = Rc::new(Cell::new(true));
        let viz_btn = gtk4::Button::builder()
            .label("󰐰  FFT Visualizer")
            .css_classes(["qs-tile", "active"])
            .build();
        {
            let viz_on = Rc::clone(&viz_on);
            viz_btn.connect_clicked(move |btn| {
                let next = !viz_on.get();
                viz_on.set(next);
                if next {
                    btn.add_css_class("active");
                } else {
                    btn.remove_css_class("active");
                }
                on_toggle_viz(next);
            });
        }

        tiles_row.append(&dark_btn);
        tiles_row.append(&viz_btn);

        // 1:1 Android 17 Detached-Handle Cairo Sliders
        let vol_hdr = gtk4::Label::builder()
            .label("Volume · 68%")
            .css_classes(["qs-sub"])
            .halign(gtk4::Align::Start)
            .build();
        let vol_hdr_c = vol_hdr.clone();
        let vol_slider = A17Slider::new("󰕾", 0.68, palette, move |v| {
            vol_hdr_c.set_label(&format!("Volume · {}%", (v * 100.0).round() as i32));
        });

        let bri_hdr = gtk4::Label::builder()
            .label("Brightness · 82%")
            .css_classes(["qs-sub"])
            .halign(gtk4::Align::Start)
            .build();
        let bri_hdr_c = bri_hdr.clone();
        let bri_slider = A17Slider::new("󰃠", 0.82, palette, move |v| {
            bri_hdr_c.set_label(&format!("Brightness · {}%", (v * 100.0).round() as i32));
        });

        // Live Memory Benchmark Box
        let stat_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .css_classes(["qs-stat-box"])
            .build();
        let mem_label = gtk4::Label::builder()
            .label("Live RAM: measuring...")
            .css_classes(["mono", "qs-sub"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();
        stat_box.append(&mem_label);

        root.append(&header);
        root.append(&tiles_row);
        root.append(&vol_hdr);
        root.append(&vol_slider.root);
        root.append(&bri_hdr);
        root.append(&bri_slider.root);
        root.append(&stat_box);

        Rc::new(Self {
            root,
            vol_slider,
            bri_slider,
            mem_label,
            dark_btn,
        })
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.vol_slider.update_palette(palette);
        self.bri_slider.update_palette(palette);
        self.dark_btn.set_label(if palette.dark_mode {
            "󰖔  Dark Theme"
        } else {
            "󰖙  Light Theme"
        });
    }

    pub fn refresh_stats(&self) {
        let (pss, rss) = expressive_core::read_self_memory_mib();
        self.mem_label.set_label(&format!(
            "expressive-shell v2  ·  PSS {pss:.1} MiB  ·  RSS {rss:.1} MiB"
        ));
    }
}
