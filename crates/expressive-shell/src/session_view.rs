use crate::icons::{self, VectorIcon};
use expressive_core::logind;
use expressive_core::theme::Rgb;
use gtk4::gdk;
use gtk4::prelude::*;
use std::rc::Rc;

fn make_vec_icon(icon: VectorIcon, box_size: i32, draw_size: f64) -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::builder()
        .content_width(box_size)
        .content_height(box_size)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .build();
    area.set_draw_func(move |w, cr, width, height| {
        let rgba = w.color();
        let fg = Rgb {
            r: rgba.red() as f64,
            g: rgba.green() as f64,
            b: rgba.blue() as f64,
        };
        icons::draw_icon(
            cr,
            &icon,
            width as f64 * 0.5,
            height as f64 * 0.5,
            draw_size,
            fg,
            fg,
            rgba.alpha() as f64,
        );
    });
    area
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAction {
    Lock,
    Suspend,
    Reboot,
    PowerOff,
}

/// M3 Expressive Session / Power Overlay (`468 × 174`) with `1–4` / `L-S-R-P` shortcuts
/// backed natively by `org.freedesktop.login1` D-Bus (`expressive_core::logind`).
pub struct SessionView {
    pub root: gtk4::Box,
    rt: tokio::runtime::Handle,
    on_close: Rc<Box<dyn Fn()>>,
}

impl SessionView {
    pub fn new(rt: tokio::runtime::Handle, on_close: impl Fn() + 'static) -> Rc<Self> {
        let on_close: Rc<Box<dyn Fn()>> = Rc::new(Box::new(on_close));

        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(14)
            .margin_top(18)
            .margin_bottom(18)
            .margin_start(18)
            .margin_end(18)
            .hexpand(true)
            .vexpand(true)
            .build();

        // Header row
        let hdr = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();
        let title = gtk4::Label::builder()
            .label("Power & Session")
            .css_classes(["sess-title"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();
        let hint = gtk4::Label::builder()
            .label("Press 1–4 or Esc")
            .css_classes(["sess-hint"])
            .halign(gtk4::Align::End)
            .build();
        hdr.append(&title);
        hdr.append(&hint);
        root.append(&hdr);

        // 4 expressive action cards
        let row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .homogeneous(true)
            .hexpand(true)
            .build();

        let view = Rc::new(Self {
            root,
            rt,
            on_close,
        });

        let specs = [
            ("1", VectorIcon::Lock, "Lock", SessionAction::Lock, false),
            ("2", VectorIcon::Moon, "Suspend", SessionAction::Suspend, false),
            ("3", VectorIcon::Refresh, "Reboot", SessionAction::Reboot, false),
            ("4", VectorIcon::Power, "Power Off", SessionAction::PowerOff, true),
        ];

        for (num, icon, label, action, danger) in specs {
            let ov = gtk4::Overlay::new();
            ov.set_hexpand(true);

            let content = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(7)
                .halign(gtk4::Align::Center)
                .valign(gtk4::Align::Center)
                .build();
            let ic = make_vec_icon(icon, 26, 22.0);
            let lbl = gtk4::Label::builder()
                .label(label)
                .css_classes(["sess-card-label"])
                .build();
            content.append(&ic);
            content.append(&lbl);

            let keycap = gtk4::Label::builder()
                .label(num)
                .css_classes(["sess-keycap"])
                .halign(gtk4::Align::End)
                .valign(gtk4::Align::Start)
                .margin_top(8)
                .margin_end(8)
                .build();
            keycap.set_size_request(18, 18);

            ov.set_child(Some(&content));
            ov.add_overlay(&keycap);

            let btn = gtk4::Button::builder()
                .css_classes(if danger {
                    vec!["sess-card", "danger"]
                } else {
                    vec!["sess-card"]
                })
                .child(&ov)
                .hexpand(true)
                .build();
            btn.set_size_request(-1, 92);
            btn.set_cursor_from_name(Some("pointer"));

            let v = Rc::downgrade(&view);
            btn.connect_clicked(move |_| {
                if let Some(v) = v.upgrade() {
                    v.run_action(action);
                }
            });

            row.append(&btn);
        }

        view.root.append(&row);
        view
    }

    pub fn run_action(&self, action: SessionAction) {
        (self.on_close)();
        self.rt.spawn(async move {
            let res = match action {
                SessionAction::Lock => logind::lock_session().await,
                SessionAction::Suspend => logind::suspend_system().await,
                SessionAction::Reboot => logind::reboot_system().await,
                SessionAction::PowerOff => logind::poweroff_system().await,
            };
            if let Err(err) = res {
                tracing::warn!("Session action {action:?} failed: {err}");
            }
        });
    }

    /// Handle `1-4` and `L/S/R/P` direct keyboard shortcuts while Session view is active.
    pub fn handle_key(&self, key: gdk::Key) -> bool {
        let act = match key {
            gdk::Key::_1 | gdk::Key::KP_1 | gdk::Key::l | gdk::Key::L => Some(SessionAction::Lock),
            gdk::Key::_2 | gdk::Key::KP_2 | gdk::Key::s | gdk::Key::S => {
                Some(SessionAction::Suspend)
            }
            gdk::Key::_3 | gdk::Key::KP_3 | gdk::Key::r | gdk::Key::R => {
                Some(SessionAction::Reboot)
            }
            gdk::Key::_4 | gdk::Key::KP_4 | gdk::Key::p | gdk::Key::P => {
                Some(SessionAction::PowerOff)
            }
            _ => None,
        };
        if let Some(a) = act {
            self.run_action(a);
            true
        } else {
            false
        }
    }
}
