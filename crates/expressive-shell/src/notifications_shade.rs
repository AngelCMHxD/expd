use expressive_core::notifications::{NotificationEntry, NotificationHandle};
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

struct RowSlot {
    id: u32,
    revealer: gtk4::Revealer,
    removing: Cell<bool>,
}

struct GroupSlot {
    app_key: String,
    revealer: gtk4::Revealer,
    card: gtk4::Box,
    title_lbl: gtk4::Label,
    items_box: gtk4::Box,
    rows: RefCell<Vec<Rc<RowSlot>>>,
    removing: Cell<bool>,
}

/// Notifications Shade — keeps the clean v2 card aesthetic while adding the original QML
/// incremental enter/exit height+opacity animations, clear-all cascade, right-click dismiss,
/// and dynamic MorphShadeWindow height springing.
pub struct NotificationsShadeView {
    pub root: gtk4::Box,
    list_box: gtk4::Box,
    empty_revealer: gtk4::Revealer,
    count_label: gtk4::Label,
    dnd_btn: gtk4::Button,
    clear_btn: gtk4::Button,
    handle: Arc<NotificationHandle>,
    rt: tokio::runtime::Handle,
    groups: RefCell<Vec<Rc<GroupSlot>>>,
    clearing_all: Cell<bool>,
    on_height_change: RefCell<Option<Box<dyn Fn(f64)>>>,
    last_reported_h: Cell<f64>,
    last_count: Cell<usize>,
}

impl NotificationsShadeView {
    pub fn new(
        handle: Arc<NotificationHandle>,
        rt: tokio::runtime::Handle,
        on_dnd_changed: impl Fn(bool) + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(14)
            .margin_end(14)
            .hexpand(true)
            .vexpand(true)
            .build();

        let header = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();

        let count_label = gtk4::Label::builder()
            .label("Notifications")
            .css_classes(["qs-title"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();

        let test_btn = gtk4::Button::builder()
            .label("Test")
            .css_classes(["mini-chip"])
            .tooltip_text("Push a local test toast")
            .build();
        test_btn.set_cursor_from_name(Some("pointer"));
        {
            let h = Arc::clone(&handle);
            let rt_c = rt.clone();
            test_btn.connect_clicked(move |_| {
                let h = Arc::clone(&h);
                rt_c.spawn(async move {
                    h.push_local(
                        "Expressive Shell",
                        "dialog-information",
                        "M3 Expressive Notification",
                        "Native Rust D-Bus notifications & Cairo countdown rings are live!",
                    )
                    .await;
                });
            });
        }

        let dnd_btn = gtk4::Button::builder()
            .label("DND")
            .css_classes(["mini-chip"])
            .build();
        dnd_btn.set_cursor_from_name(Some("pointer"));
        {
            let h = Arc::clone(&handle);
            dnd_btn.connect_clicked(move |btn| {
                let next = !h.dnd();
                h.set_dnd(next);
                if next {
                    btn.add_css_class("active");
                } else {
                    btn.remove_css_class("active");
                }
                on_dnd_changed(next);
            });
        }

        let clear_btn = gtk4::Button::builder()
            .label("Clear")
            .css_classes(["mini-chip"])
            .sensitive(false)
            .opacity(0.55)
            .build();
        clear_btn.set_cursor_from_name(Some("pointer"));

        header.append(&count_label);
        header.append(&test_btn);
        header.append(&dnd_btn);
        header.append(&clear_btn);

        let empty_lbl = gtk4::Label::builder()
            .label("All caught up — no notifications")
            .css_classes(["qs-sub"])
            .margin_top(26)
            .margin_bottom(26)
            .halign(gtk4::Align::Center)
            .build();
        let empty_revealer = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::Crossfade)
            .transition_duration(180)
            .reveal_child(true)
            .child(&empty_lbl)
            .build();

        let list_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .build();

        let scroll_content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(0)
            .build();
        scroll_content.append(&empty_revealer);
        scroll_content.append(&list_box);

        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .child(&scroll_content)
            .build();

        root.append(&header);
        root.append(&scroll);

        let view = Rc::new(Self {
            root,
            list_box,
            empty_revealer,
            count_label,
            dnd_btn,
            clear_btn,
            handle,
            rt,
            groups: RefCell::new(Vec::new()),
            clearing_all: Cell::new(false),
            on_height_change: RefCell::new(None),
            last_reported_h: Cell::new(168.0),
            last_count: Cell::new(0),
        });

        // Smooth Clear All cascade animation (matches `animateClearAll()` in `NotificationsShade.qml`)
        {
            let v = Rc::clone(&view);
            view.clear_btn.connect_clicked(move |_| {
                v.animate_clear_all();
            });
        }

        view
    }

    pub fn set_on_height_change(&self, cb: impl Fn(f64) + 'static) {
        *self.on_height_change.borrow_mut() = Some(Box::new(cb));
    }

    pub fn preferred_height(&self) -> f64 {
        let groups = self.groups.borrow();
        let active_groups: Vec<_> = groups.iter().filter(|g| !g.removing.get()).collect();
        if active_groups.is_empty() {
            return 168.0;
        }
        // Header + margins + spacing (~64px) + per-group estimate
        let mut h = 68.0;
        for g in &active_groups {
            let active_rows = g
                .rows
                .borrow()
                .iter()
                .filter(|r| !r.removing.get())
                .count()
                .max(1);
            // Group header + padding (~50px) + rows (~72px each) + group gap (8px)
            h += 50.0 + active_rows as f64 * 72.0 + 8.0;
        }
        h.clamp(168.0, 520.0)
    }

    fn notify_height_if_changed(&self) {
        let h = self.preferred_height();
        if (h - self.last_reported_h.get()).abs() > 1.0 {
            self.last_reported_h.set(h);
            if let Some(cb) = self.on_height_change.borrow().as_ref() {
                cb(h);
            }
        }
    }

    pub fn set_dnd_visual(&self, active: bool) {
        if active {
            self.dnd_btn.add_css_class("active");
        } else {
            self.dnd_btn.remove_css_class("active");
        }
    }

    fn animate_clear_all(self: &Rc<Self>) {
        if self.clearing_all.get() || self.groups.borrow().is_empty() {
            return;
        }
        self.clearing_all.set(true);
        {
            let groups = self.groups.borrow();
            for g in groups.iter() {
                g.removing.set(true);
                g.revealer.set_reveal_child(false);
                animate_opacity(&g.card, 1.0, 0.0, 170);
            }
        }
        self.notify_height_if_changed();
        let v = Rc::clone(self);
        glib::timeout_add_local_once(std::time::Duration::from_millis(220), move || {
            v.clearing_all.set(false);
            let h = Arc::clone(&v.handle);
            v.rt.spawn(async move {
                h.clear_all().await;
            });
        });
    }

    fn animate_dismiss_group(self: &Rc<Self>, app_name: String, slot: Rc<GroupSlot>) {
        if slot.removing.get() {
            return;
        }
        slot.removing.set(true);
        slot.revealer.set_reveal_child(false);
        animate_opacity(&slot.card, 1.0, 0.0, 170);
        self.notify_height_if_changed();

        let h = Arc::clone(&self.handle);
        let rt = self.rt.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(230), move || {
            rt.spawn(async move {
                h.dismiss_app(&app_name).await;
            });
        });
    }

    fn animate_dismiss_row(self: &Rc<Self>, id: u32, row_slot: Rc<RowSlot>, grp_slot: Rc<GroupSlot>, app_name: String) {
        if row_slot.removing.get() || grp_slot.removing.get() {
            return;
        }
        let remaining = grp_slot
            .rows
            .borrow()
            .iter()
            .filter(|r| !r.removing.get())
            .count();
        if remaining <= 1 {
            self.animate_dismiss_group(app_name, grp_slot);
            return;
        }
        row_slot.removing.set(true);
        row_slot.revealer.set_reveal_child(false);
        if let Some(child) = row_slot.revealer.child() {
            animate_opacity(&child, 1.0, 0.0, 140);
        }
        self.notify_height_if_changed();

        let h = Arc::clone(&self.handle);
        let rt = self.rt.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(215), move || {
            rt.spawn(async move {
                h.dismiss(id).await;
            });
        });
    }

    pub fn update(self: &Rc<Self>, entries: &[NotificationEntry]) {
        self.last_count.set(entries.len());
        if entries.is_empty() {
            self.count_label.set_label("Notifications");
            self.clear_btn.set_sensitive(false);
            self.clear_btn.set_opacity(0.55);
            self.empty_revealer.set_reveal_child(true);
        } else {
            self.count_label
                .set_label(&format!("Notifications · {}", entries.len()));
            self.clear_btn.set_sensitive(true);
            self.clear_btn.set_opacity(1.0);
            self.empty_revealer.set_reveal_child(false);
        }

        // Group notifications by lowercase app_name, ordered by most recent notification per app
        let mut order: Vec<String> = Vec::new();
        let mut by_key: HashMap<String, (String, Vec<&NotificationEntry>)> = HashMap::new();
        for entry in entries {
            let app_name = if entry.app_name.is_empty() {
                "Notification".to_string()
            } else {
                entry.app_name.clone()
            };
            let key = app_name.to_lowercase();
            if !by_key.contains_key(&key) {
                order.push(key.clone());
                by_key.insert(key.clone(), (app_name, Vec::new()));
            }
            if let Some((_, list)) = by_key.get_mut(&key) {
                list.push(entry);
            }
        }

        let next_keys: HashSet<&String> = order.iter().collect();

        // 1. Remove groups no longer present
        {
            let mut groups = self.groups.borrow_mut();
            let mut i = 0;
            while i < groups.len() {
                if !next_keys.contains(&groups[i].app_key) {
                    let removed = groups.remove(i);
                    self.list_box.remove(&removed.revealer);
                } else {
                    i += 1;
                }
            }
        }

        // 2. Insert or update groups in recency order (preserving existing widgets for smooth animations!)
        let animate_new = self.root.is_mapped();
        let mut existing_map: HashMap<String, Rc<GroupSlot>> = {
            let mut groups = self.groups.borrow_mut();
            groups
                .drain(..)
                .map(|g| (g.app_key.clone(), g))
                .collect()
        };

        let mut next_groups: Vec<Rc<GroupSlot>> = Vec::with_capacity(order.len());
        let mut prev_widget: Option<gtk4::Widget> = None;

        for key in order {
            let Some((app_name, items)) = by_key.remove(&key) else {
                continue;
            };
            let title_text = if items.len() > 1 {
                format!("{app_name} ({})", items.len())
            } else {
                app_name.clone()
            };

            let group_rc = if let Some(existing) = existing_map.remove(&key) {
                existing.title_lbl.set_label(&title_text);
                existing.removing.set(false);
                existing.revealer.set_reveal_child(true);
                existing.card.set_opacity(1.0);
                // Reconcile child rows incrementally
                self.reconcile_group_rows(&existing, &app_name, &items, animate_new);
                existing
            } else {
                let grp = self.build_group_slot(&key, &app_name, &title_text, &items, animate_new);
                self.list_box.append(&grp.revealer);
                if animate_new {
                    let rev = grp.revealer.clone();
                    let card = grp.card.clone();
                    glib::idle_add_local_once(move || {
                        rev.set_reveal_child(true);
                        animate_opacity(&card, 0.0, 1.0, 170);
                    });
                }
                grp
            };

            // Keep DOM order matching recency order
            self.list_box
                .reorder_child_after(&group_rc.revealer, prev_widget.as_ref());
            prev_widget = Some(group_rc.revealer.clone().upcast());
            next_groups.push(group_rc);
        }

        *self.groups.borrow_mut() = next_groups;
        self.notify_height_if_changed();
    }

    fn build_group_slot(
        self: &Rc<Self>,
        app_key: &str,
        app_name: &str,
        title_text: &str,
        items: &[&NotificationEntry],
        animate_in: bool,
    ) -> Rc<GroupSlot> {
        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .css_classes(["notif-group-card"])
            .opacity(if animate_in { 0.0 } else { 1.0 })
            .build();

        let gh = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();
        let title_lbl = gtk4::Label::builder()
            .label(title_text)
            .css_classes(["tile-title"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .hexpand(true)
            .build();
        let dismiss_grp = gtk4::Button::builder()
            .label("×")
            .css_classes(["mini-chip"])
            .build();
        dismiss_grp.set_cursor_from_name(Some("pointer"));

        gh.append(&title_lbl);
        gh.append(&dismiss_grp);
        card.append(&gh);

        let items_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .build();
        card.append(&items_box);

        let revealer = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideDown)
            .transition_duration(230)
            .reveal_child(!animate_in)
            .child(&card)
            .build();

        let slot = Rc::new(GroupSlot {
            app_key: app_key.to_string(),
            revealer,
            card: card.clone(),
            title_lbl,
            items_box,
            rows: RefCell::new(Vec::new()),
            removing: Cell::new(false),
        });

        // Wire dismiss group button with smooth collapse animation
        {
            let v = Rc::clone(self);
            let s = Rc::clone(&slot);
            let name = app_name.to_string();
            dismiss_grp.connect_clicked(move |_| {
                v.animate_dismiss_group(name.clone(), Rc::clone(&s));
            });
        }

        // Right-click group header to dismiss group
        {
            let v = Rc::clone(self);
            let s = Rc::clone(&slot);
            let name = app_name.to_string();
            let rclick = gtk4::GestureClick::builder().button(3).build();
            rclick.connect_released(move |_, _, _, _| {
                v.animate_dismiss_group(name.clone(), Rc::clone(&s));
            });
            gh.add_controller(rclick);
        }

        // Populate initial rows without double-animating when the whole group fades in
        self.reconcile_group_rows(&slot, app_name, items, false);
        slot
    }

    fn reconcile_group_rows(
        self: &Rc<Self>,
        group: &Rc<GroupSlot>,
        app_name: &str,
        items: &[&NotificationEntry],
        animate_new: bool,
    ) {
        let visible_items: Vec<&NotificationEntry> = items.iter().copied().take(5).collect();
        let next_ids: HashSet<u32> = visible_items.iter().map(|e| e.id).collect();

        // Remove rows no longer present
        {
            let mut rows = group.rows.borrow_mut();
            let mut i = 0;
            while i < rows.len() {
                if !next_ids.contains(&rows[i].id) {
                    let removed = rows.remove(i);
                    group.items_box.remove(&removed.revealer);
                } else {
                    i += 1;
                }
            }
        }

        let mut existing: HashMap<u32, Rc<RowSlot>> = {
            let mut rows = group.rows.borrow_mut();
            rows.drain(..).map(|r| (r.id, r)).collect()
        };

        let mut next_rows: Vec<Rc<RowSlot>> = Vec::with_capacity(visible_items.len());
        let mut prev_widget: Option<gtk4::Widget> = None;

        for item in visible_items {
            let row_rc = if let Some(ex) = existing.remove(&item.id) {
                ex.removing.set(false);
                ex.revealer.set_reveal_child(true);
                if let Some(ch) = ex.revealer.child() {
                    ch.set_opacity(1.0);
                }
                ex
            } else {
                let row = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Vertical)
                    .spacing(2)
                    .css_classes(["notif-item-row"])
                    .opacity(if animate_new { 0.0 } else { 1.0 })
                    .build();

                let top = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Horizontal)
                    .spacing(6)
                    .build();
                let sum = gtk4::Label::builder()
                    .label(&item.summary)
                    .css_classes(["notif-summary"])
                    .halign(gtk4::Align::Start)
                    .ellipsize(gtk4::pango::EllipsizeMode::End)
                    .hexpand(true)
                    .build();
                let time = gtk4::Label::builder()
                    .label(&item.time_label)
                    .css_classes(["qs-sub"])
                    .build();
                let x_btn = gtk4::Button::builder()
                    .label("×")
                    .css_classes(["flat-icon"])
                    .build();
                x_btn.set_cursor_from_name(Some("pointer"));

                top.append(&sum);
                top.append(&time);
                top.append(&x_btn);
                row.append(&top);

                if !item.body.is_empty() {
                    let body = gtk4::Label::builder()
                        .label(&item.body)
                        .css_classes(["qs-sub"])
                        .halign(gtk4::Align::Start)
                        .wrap(true)
                        .xalign(0.0)
                        .lines(2)
                        .ellipsize(gtk4::pango::EllipsizeMode::End)
                        .build();
                    row.append(&body);
                }

                if !item.actions.is_empty() {
                    let act_row = gtk4::Box::builder()
                        .orientation(gtk4::Orientation::Horizontal)
                        .spacing(6)
                        .margin_top(4)
                        .build();
                    for act in &item.actions {
                        let ab = gtk4::Button::builder()
                            .label(&act.label)
                            .css_classes(["mini-chip"])
                            .build();
                        ab.set_cursor_from_name(Some("pointer"));
                        let h = Arc::clone(&self.handle);
                        let rt = self.rt.clone();
                        let id = item.id;
                        let key = act.id.clone();
                        ab.connect_clicked(move |_| {
                            let h = Arc::clone(&h);
                            let key = key.clone();
                            rt.spawn(async move {
                                h.invoke_action(id, &key).await;
                            });
                        });
                        act_row.append(&ab);
                    }
                    row.append(&act_row);
                }

                let revealer = gtk4::Revealer::builder()
                    .transition_type(gtk4::RevealerTransitionType::SlideDown)
                    .transition_duration(210)
                    .reveal_child(!animate_new)
                    .child(&row)
                    .build();

                let rs = Rc::new(RowSlot {
                    id: item.id,
                    revealer: revealer.clone(),
                    removing: Cell::new(false),
                });

                // Wire × button & right-click to smooth collapse dismiss
                {
                    let v = Rc::clone(self);
                    let r = Rc::clone(&rs);
                    let g = Rc::clone(group);
                    let name = app_name.to_string();
                    let id = item.id;
                    x_btn.connect_clicked(move |_| {
                        v.animate_dismiss_row(id, Rc::clone(&r), Rc::clone(&g), name.clone());
                    });
                }
                {
                    let v = Rc::clone(self);
                    let r = Rc::clone(&rs);
                    let g = Rc::clone(group);
                    let name = app_name.to_string();
                    let id = item.id;
                    let rclick = gtk4::GestureClick::builder().button(3).build();
                    rclick.connect_released(move |_, _, _, _| {
                        v.animate_dismiss_row(id, Rc::clone(&r), Rc::clone(&g), name.clone());
                    });
                    row.add_controller(rclick);
                }

                group.items_box.append(&revealer);
                if animate_new {
                    let rev = revealer.clone();
                    let r_w = row.clone();
                    glib::idle_add_local_once(move || {
                        rev.set_reveal_child(true);
                        animate_opacity(&r_w, 0.0, 1.0, 170);
                    });
                }
                rs
            };

            group
                .items_box
                .reorder_child_after(&row_rc.revealer, prev_widget.as_ref());
            prev_widget = Some(row_rc.revealer.clone().upcast());
            next_rows.push(row_rc);
        }

        *group.rows.borrow_mut() = next_rows;
    }
}

fn animate_opacity(widget: &impl IsA<gtk4::Widget>, from: f64, to: f64, duration_ms: u32) {
    let w = widget.clone().upcast::<gtk4::Widget>();
    let target = adw::CallbackAnimationTarget::new(move |v| {
        w.set_opacity(v.clamp(0.0, 1.0));
    });
    let anim = adw::TimedAnimation::new(widget, from, to, duration_ms, target);
    anim.set_easing(adw::Easing::EaseOutQuad);
    anim.play();
}
