use crate::cairo_helpers;
use expressive_core::theme::{Palette, Rgb};
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct OsdBarState {
    value: f64,
    muted: bool,
    primary: Rgb,
    track: Rgb,
}

/// Bottom-centered M3E spring pop-in OSD for live Volume and Backlight changes.
pub struct OsdWindow {
    window: gtk4::Window,
    pill: gtk4::Box,
    icon_label: gtk4::Label,
    pct_label: gtk4::Label,
    bar_area: gtk4::DrawingArea,
    bar_state: Rc<RefCell<OsdBarState>>,
    hide_source: RefCell<Option<glib::SourceId>>,
    armed: Cell<bool>,
    anim: RefCell<Option<adw::Animation>>,
}

impl OsdWindow {
    pub fn new(app: &adw::Application, palette: &Palette, side_by_side: bool) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .application(app)
            .decorated(false)
            .build();

        window.init_layer_shell();
        window.set_namespace(Some("expressive-shade"));
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Bottom, true);
        window.set_margin(Edge::Bottom, if side_by_side { 48 } else { 22 });
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::None);

        let pill = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .css_classes(["osd-pill"])
            .width_request(252)
            .height_request(48)
            .valign(gtk4::Align::Center)
            .build();

        let icon_label = gtk4::Label::builder()
            .label("󰕾")
            .css_classes(["mono", "osd-icon"])
            .build();

        let bar_state = Rc::new(RefCell::new(OsdBarState {
            value: 0.5,
            muted: false,
            primary: palette.primary_rgb,
            track: palette.surface_high_rgb,
        }));

        let bar_area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .content_height(10)
            .valign(gtk4::Align::Center)
            .build();
        {
            let st = Rc::clone(&bar_state);
            bar_area.set_draw_func(move |_a, cr, w, h| {
                let s = st.borrow();
                let wf = w as f64;
                let hf = h as f64;
                let r = hf * 0.5;
                cr.set_source_rgb(s.track.r, s.track.g, s.track.b);
                cairo_helpers::rounded_rect(cr, 0.0, 0.0, wf, hf, r);
                let _ = cr.fill();

                let fill_w = (wf * s.value.clamp(0.0, 1.0)).max(0.0);
                if fill_w > 1.5 {
                    let col = if s.muted { s.track } else { s.primary };
                    cr.set_source_rgb(col.r, col.g, col.b);
                    cairo_helpers::rounded_rect(cr, 0.0, 0.0, fill_w, hf, r);
                    let _ = cr.fill();
                }
            });
        }

        let pct_label = gtk4::Label::builder()
            .label("50%")
            .css_classes(["mono", "qs-sub"])
            .width_chars(4)
            .xalign(1.0)
            .build();

        pill.append(&icon_label);
        pill.append(&bar_area);
        pill.append(&pct_label);
        window.set_child(Some(&pill));

        let this = Rc::new(Self {
            window,
            pill,
            icon_label,
            pct_label,
            bar_area,
            bar_state,
            hide_source: RefCell::new(None),
            armed: Cell::new(false),
            anim: RefCell::new(None),
        });

        // Arm OSD after startup settles so initial audio/backlight sync doesn't flash OSD
        {
            let t = Rc::clone(&this);
            glib::timeout_add_local_once(std::time::Duration::from_millis(1600), move || {
                t.armed.set(true);
            });
        }

        this
    }

    pub fn update_palette(&self, palette: &Palette) {
        let mut st = self.bar_state.borrow_mut();
        st.primary = palette.primary_rgb;
        st.track = palette.surface_high_rgb;
        drop(st);
        self.bar_area.queue_draw();
    }

    pub fn show(self: &Rc<Self>, icon: &str, value: f64, muted: bool) {
        if !self.armed.get() {
            return;
        }
        self.icon_label.set_label(icon);
        let pct = (value.clamp(0.0, 1.5) * 100.0).round() as i32;
        let pct_str = format!("{pct}%");
        self.pct_label
            .set_label(if muted { "Mute" } else { &pct_str });
        {
            let mut st = self.bar_state.borrow_mut();
            st.value = value.clamp(0.0, 1.0);
            st.muted = muted;
        }
        self.bar_area.queue_draw();

        if let Some(old) = self.hide_source.borrow_mut().take() {
            old.remove();
        }
        if let Some(a) = self.anim.borrow_mut().take() {
            a.pause();
        }

        let was_visible = self.window.is_visible();
        if !was_visible {
            self.pill.set_opacity(0.0);
            self.window.present();
            let p = self.pill.clone();
            let target = adw::CallbackAnimationTarget::new(move |v| {
                p.set_opacity(v.clamp(0.0, 1.0));
            });
            let anim = adw::TimedAnimation::new(&self.pill, 0.0, 1.0, 110, target);
            anim.play();
            *self.anim.borrow_mut() = Some(anim.upcast());
        } else {
            self.pill.set_opacity(1.0);
        }

        let t = Rc::clone(self);
        let id = glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || {
            t.hide_source.borrow_mut().take();
            let p = t.pill.clone();
            let target = adw::CallbackAnimationTarget::new(move |v| {
                p.set_opacity(v.clamp(0.0, 1.0));
            });
            let anim = adw::TimedAnimation::new(&t.pill, 1.0, 0.0, 140, target);
            let win = t.window.clone();
            anim.connect_done(move |_| win.set_visible(false));
            anim.play();
            *t.anim.borrow_mut() = Some(anim.upcast());
        });
        *self.hide_source.borrow_mut() = Some(id);
    }
}
