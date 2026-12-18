use expressive_core::tray::{TrayHandle, TrayItem, TrayMenuEntry};
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// M3E System Tray Right-Click Context Menu supporting nested `com.canonical.dbusmenu` submenus.
pub struct TrayContextMenuWindow {
    window: gtk4::Window,
    fixed: gtk4::Fixed,
    card: gtk4::Box,
    title_label: gtk4::Label,
    items_box: gtk4::Box,
    tray_handle: Arc<TrayHandle>,
    rt: tokio::runtime::Handle,
    current_service: RefCell<String>,
    current_menu_path: RefCell<String>,
    menu_stack: RefCell<Vec<(String, Vec<TrayMenuEntry>)>>,
    card_pos: RefCell<(f64, f64)>,
    side_by_side: bool,
}

impl TrayContextMenuWindow {
    pub fn new(
        app: &adw::Application,
        tray_handle: Arc<TrayHandle>,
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
        window.set_anchor(Edge::Bottom, true);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        if side_by_side {
            window.set_margin(Edge::Bottom, 34);
        } else {
            window.set_margin(Edge::Top, 34);
        }
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::OnDemand);

        let fixed = gtk4::Fixed::new();
        fixed.set_hexpand(true);
        fixed.set_vexpand(true);

        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .css_classes(["tray-menu-card"])
            .width_request(228)
            .build();

        let title_label = gtk4::Label::builder()
            .label("Menu")
            .css_classes(["tile-sub"])
            .halign(gtk4::Align::Start)
            .margin_start(6)
            .margin_bottom(2)
            .build();

        let items_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(3)
            .build();

        card.append(&title_label);
        card.append(&items_box);
        fixed.put(&card, 0.0, 0.0);
        window.set_child(Some(&fixed));

        let this = Rc::new(Self {
            window,
            fixed,
            card,
            title_label,
            items_box,
            tray_handle,
            rt,
            current_service: RefCell::new(String::new()),
            current_menu_path: RefCell::new(String::new()),
            menu_stack: RefCell::new(Vec::new()),
            card_pos: RefCell::new((0.0, 0.0)),
            side_by_side,
        });

        let click = gtk4::GestureClick::new();
        {
            let t = Rc::clone(&this);
            click.connect_pressed(move |_, _, x, y| {
                let (cx, cy) = *t.card_pos.borrow();
                let cw = t.card.width().max(228) as f64;
                let ch = t.card.height().max(40) as f64;
                if !(x >= cx && x <= cx + cw && y >= cy && y <= cy + ch) {
                    t.close();
                }
            });
        }
        this.fixed.add_controller(click);

        let keys = gtk4::EventControllerKey::new();
        {
            let t = Rc::clone(&this);
            keys.connect_key_pressed(move |_, k, _, _| {
                if k == gtk4::gdk::Key::Escape {
                    t.close();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }
        this.window.add_controller(keys);

        this
    }

    pub fn close(&self) {
        self.window.set_visible(false);
        self.menu_stack.borrow_mut().clear();
    }

    pub fn open_for_item(self: &Rc<Self>, item: &TrayItem, anchor_x: f64) {
        if item.menu_path.is_empty() {
            self.tray_handle
                .activate(item.service.clone(), item.object_path.clone());
            return;
        }

        *self.current_service.borrow_mut() = item.service.clone();
        *self.current_menu_path.borrow_mut() = item.menu_path.clone();
        self.title_label.set_label(&item.title);
        self.menu_stack.borrow_mut().clear();

        let (mon_w, mon_h) = self.monitor_size();
        let x = (anchor_x - 114.0).clamp(10.0, (mon_w - 240.0).max(10.0));
        let y = if self.side_by_side {
            (mon_h - 34.0 - 280.0).max(12.0)
        } else {
            8.0
        };
        *self.card_pos.borrow_mut() = (x, y);
        self.fixed.move_(&self.card, x, y);

        let service = item.service.clone();
        let menu_path = item.menu_path.clone();
        let root_title = item.title.clone();
        let this = Rc::clone(self);
        let rt = self.rt.clone();

        glib::spawn_future_local(async move {
            let entries = rt
                .spawn(async move { TrayHandle::fetch_menu(&service, &menu_path).await })
                .await
                .unwrap_or_default();
            if entries.is_empty() {
                return;
            }
            this.menu_stack.borrow_mut().push((root_title, entries));
            this.render_top();
            this.window.present();
        });
    }

    fn monitor_size(&self) -> (f64, f64) {
        if let Some(display) = gtk4::gdk::Display::default()
            && let Some(mon) = display
                .monitors()
                .item(0)
                .and_then(|o| o.downcast::<gtk4::gdk::Monitor>().ok())
        {
            let geo = mon.geometry();
            return (geo.width() as f64, geo.height() as f64);
        }
        (1920.0, 1080.0)
    }

    fn render_top(self: &Rc<Self>) {
        while let Some(child) = self.items_box.first_child() {
            self.items_box.remove(&child);
        }

        let stack = self.menu_stack.borrow();
        let Some((title, entries)) = stack.last() else {
            return;
        };
        self.title_label.set_label(title);
        let depth = stack.len();
        let entries_owned = entries.clone();
        drop(stack);

        if depth > 1 {
            let back = gtk4::Button::builder()
                .label("← Back")
                .css_classes(["tray-menu-item"])
                .build();
            let this = Rc::clone(self);
            back.connect_clicked(move |_| {
                this.menu_stack.borrow_mut().pop();
                this.render_top();
            });
            self.items_box.append(&back);
        }

        for entry in entries_owned {
            if entry.is_separator {
                let sep = gtk4::Separator::new(gtk4::Orientation::Horizontal);
                sep.set_margin_top(2);
                sep.set_margin_bottom(2);
                self.items_box.append(&sep);
                continue;
            }
            if entry.label.trim().is_empty() {
                continue;
            }
            let prefix = if entry.toggle_type == "checkmark" && entry.toggle_state == 1 {
                "✓ "
            } else if entry.toggle_type == "radio" && entry.toggle_state == 1 {
                "● "
            } else {
                ""
            };
            let suffix = if !entry.children.is_empty() { " ›" } else { "" };
            let btn = gtk4::Button::builder()
                .label(&format!("{prefix}{}{suffix}", entry.label))
                .css_classes(["tray-menu-item"])
                .sensitive(entry.enabled)
                .build();

            if !entry.children.is_empty() {
                let this = Rc::clone(self);
                let sub_title = entry.label.clone();
                let sub_children = entry.children.clone();
                btn.connect_clicked(move |_| {
                    this.menu_stack
                        .borrow_mut()
                        .push((sub_title.clone(), sub_children.clone()));
                    this.render_top();
                });
            } else {
                let this = Rc::clone(self);
                let item_id = entry.id;
                btn.connect_clicked(move |_| {
                    let svc = this.current_service.borrow().clone();
                    let mp = this.current_menu_path.borrow().clone();
                    this.tray_handle.invoke_menu_item(svc, mp, item_id);
                    this.close();
                });
            }

            self.items_box.append(&btn);
        }
    }
}
