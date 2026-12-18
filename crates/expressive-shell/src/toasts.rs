use expressive_core::notifications::{NotificationEntry, NotificationHandle};
use expressive_core::theme::{Palette, Rgb};
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

struct ToastItem {
    id: u32,
    card: gtk4::Box,
    remaining_ms: Rc<Cell<f64>>,
    hovered: Rc<Cell<bool>>,
    ring_area: gtk4::DrawingArea,
}

/// Top-right M3E notification toast stack with 1:1 Cairo circular auto-dismiss countdown rings.
pub struct NotificationToastsWindow {
    window: gtk4::Window,
    stack_box: gtk4::Box,
    toasts: Rc<RefCell<Vec<ToastItem>>>,
    primary: Rc<Cell<Rgb>>,
    handle: Arc<NotificationHandle>,
    rt: tokio::runtime::Handle,
}

impl NotificationToastsWindow {
    pub fn new(
        app: &adw::Application,
        palette: &Palette,
        handle: Arc<NotificationHandle>,
        rt: tokio::runtime::Handle,
        side_by_side: bool,
    ) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .application(app)
            .decorated(false)
            .build();

        window.init_layer_shell();
        window.set_namespace(Some("expressive-shade"));
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Right, true);
        window.set_margin(Edge::Top, if side_by_side { 12 } else { 42 });
        window.set_margin(Edge::Right, 14);
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::None);

        let stack_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .width_request(356)
            .build();
        window.set_child(Some(&stack_box));

        let this = Rc::new(Self {
            window,
            stack_box,
            toasts: Rc::new(RefCell::new(Vec::new())),
            primary: Rc::new(Cell::new(palette.primary_rgb)),
            handle,
            rt,
        });

        // 30 FPS countdown ticker (idle no-op when no toasts are active)
        {
            let t = Rc::clone(&this);
            glib::timeout_add_local(std::time::Duration::from_millis(33), move || {
                let mut expired = Vec::new();
                {
                    let list = t.toasts.borrow();
                    if list.is_empty() {
                        return glib::ControlFlow::Continue;
                    }
                    for item in list.iter() {
                        if !item.hovered.get() {
                            let next = (item.remaining_ms.get() - 33.0).max(0.0);
                            item.remaining_ms.set(next);
                            item.ring_area.queue_draw();
                            if next <= 0.0 {
                                expired.push(item.id);
                            }
                        }
                    }
                }
                for id in expired {
                    t.remove_toast(id);
                }
                glib::ControlFlow::Continue
            });
        }

        this
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.primary.set(palette.primary_rgb);
        for item in self.toasts.borrow().iter() {
            item.ring_area.queue_draw();
        }
    }

    pub fn push_toast(self: &Rc<Self>, entry: &NotificationEntry) {
        // Deduplicate by id
        self.remove_toast(entry.id);

        // Keep at most 4 live toasts
        while self.toasts.borrow().len() >= 4 {
            let oldest_id = self.toasts.borrow().last().map(|t| t.id);
            if let Some(oid) = oldest_id {
                self.remove_toast(oid);
            } else {
                break;
            }
        }

        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .css_classes(["toast-card"])
            .width_request(356)
            .build();

        let total_ms = (entry.timeout_ms.max(2500)) as f64;
        let remaining_ms = Rc::new(Cell::new(total_ms));
        let hovered = Rc::new(Cell::new(false));

        let hover_ctrl = gtk4::EventControllerMotion::new();
        {
            let hov = Rc::clone(&hovered);
            hover_ctrl.connect_enter(move |_, _, _| hov.set(true));
        }
        {
            let hov = Rc::clone(&hovered);
            hover_ctrl.connect_leave(move |_| hov.set(false));
        }
        card.add_controller(hover_ctrl);

        let top_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();

        let app_lbl = gtk4::Label::builder()
            .label(&entry.app_name)
            .css_classes(["tile-sub"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();

        // 1:1 Cairo countdown ring around the × dismiss button (`NotificationToasts.qml` L401)
        let close_overlay = gtk4::Overlay::new();
        close_overlay.set_size_request(24, 24);

        let ring_area = gtk4::DrawingArea::builder()
            .content_width(24)
            .content_height(24)
            .can_target(false)
            .build();
        {
            let rem = Rc::clone(&remaining_ms);
            let prim = Rc::clone(&self.primary);
            ring_area.set_draw_func(move |_a, cr, w, h| {
                let cx = w as f64 * 0.5;
                let cy = h as f64 * 0.5;
                let r = (cx.min(cy) - 2.0).max(2.0);
                let frac = (rem.get() / total_ms).clamp(0.0, 1.0);
                let c = prim.get();

                cr.set_line_width(2.0);
                cr.set_source_rgba(c.r, c.g, c.b, 0.22);
                cr.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
                let _ = cr.stroke();

                if frac > 0.01 {
                    cr.set_source_rgba(c.r, c.g, c.b, 0.92);
                    let start = -std::f64::consts::FRAC_PI_2;
                    cr.arc(cx, cy, r, start, start + std::f64::consts::TAU * frac);
                    let _ = cr.stroke();
                }
            });
        }

        let x_btn = gtk4::Button::builder()
            .label("×")
            .css_classes(["flat-icon"])
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        {
            let this = Rc::clone(self);
            let id = entry.id;
            x_btn.connect_clicked(move |_| this.remove_toast(id));
        }

        close_overlay.set_child(Some(&ring_area));
        close_overlay.add_overlay(&x_btn);

        top_row.append(&app_lbl);
        top_row.append(&close_overlay);

        let sum_lbl = gtk4::Label::builder()
            .label(&entry.summary)
            .css_classes(["notif-summary"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();

        card.append(&top_row);
        card.append(&sum_lbl);

        if !entry.body.is_empty() {
            let body_lbl = gtk4::Label::builder()
                .label(&entry.body)
                .css_classes(["qs-sub"])
                .halign(gtk4::Align::Start)
                .xalign(0.0)
                .wrap(true)
                .lines(2)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .build();
            card.append(&body_lbl);
        }

        if !entry.actions.is_empty() {
            let act_row = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(6)
                .margin_top(4)
                .build();
            for act in &entry.actions {
                let ab = gtk4::Button::builder()
                    .label(&act.label)
                    .css_classes(["mini-chip"])
                    .build();
                let h = Arc::clone(&self.handle);
                let rt = self.rt.clone();
                let this = Rc::clone(self);
                let id = entry.id;
                let key = act.id.clone();
                ab.connect_clicked(move |_| {
                    let h = Arc::clone(&h);
                    let key = key.clone();
                    rt.spawn(async move { h.invoke_action(id, &key).await });
                    this.remove_toast(id);
                });
                act_row.append(&ab);
            }
            card.append(&act_row);
        }

        self.stack_box.prepend(&card);
        self.toasts.borrow_mut().insert(
            0,
            ToastItem {
                id: entry.id,
                card,
                remaining_ms,
                hovered,
                ring_area,
            },
        );

        if !self.window.is_visible() {
            self.window.present();
        }
    }

    pub fn remove_toast(&self, id: u32) {
        let mut list = self.toasts.borrow_mut();
        if let Some(pos) = list.iter().position(|t| t.id == id) {
            let item = list.remove(pos);
            self.stack_box.remove(&item.card);
        }
        if list.is_empty() && self.window.is_visible() {
            self.window.set_visible(false);
        }
    }
}
