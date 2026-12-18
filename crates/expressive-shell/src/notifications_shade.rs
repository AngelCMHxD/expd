use expressive_core::notifications::{NotificationEntry, NotificationHandle};
use gtk4::prelude::*;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

pub struct NotificationsShadeView {
    pub root: gtk4::Box,
    list_box: gtk4::Box,
    count_label: gtk4::Label,
    dnd_btn: gtk4::Button,
    handle: Arc<NotificationHandle>,
    rt: tokio::runtime::Handle,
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
            .build();
        {
            let h = Arc::clone(&handle);
            let rt_c = rt.clone();
            clear_btn.connect_clicked(move |_| {
                let h = Arc::clone(&h);
                rt_c.spawn(async move {
                    h.clear_all().await;
                });
            });
        }

        header.append(&count_label);
        header.append(&test_btn);
        header.append(&dnd_btn);
        header.append(&clear_btn);

        let list_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .build();
        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .child(&list_box)
            .build();

        root.append(&header);
        root.append(&scroll);

        let view = Rc::new(Self {
            root,
            list_box,
            count_label,
            dnd_btn,
            handle,
            rt,
        });
        view.update(&[]);
        view
    }

    pub fn set_dnd_visual(&self, active: bool) {
        if active {
            self.dnd_btn.add_css_class("active");
        } else {
            self.dnd_btn.remove_css_class("active");
        }
    }

    pub fn update(&self, entries: &[NotificationEntry]) {
        if entries.is_empty() {
            self.count_label.set_label("Notifications");
        } else {
            self.count_label
                .set_label(&format!("Notifications · {}", entries.len()));
        }

        while let Some(child) = self.list_box.first_child() {
            self.list_box.remove(&child);
        }

        if entries.is_empty() {
            let empty = gtk4::Label::builder()
                .label("All caught up — no notifications")
                .css_classes(["qs-sub"])
                .margin_top(28)
                .halign(gtk4::Align::Center)
                .build();
            self.list_box.append(&empty);
            return;
        }

        // Group notifications by app_name (preserving order via insertion map)
        let mut groups: BTreeMap<String, Vec<&NotificationEntry>> = BTreeMap::new();
        for entry in entries {
            groups
                .entry(entry.app_name.clone())
                .or_default()
                .push(entry);
        }

        for (app_name, items) in groups {
            let card = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(6)
                .css_classes(["notif-group-card"])
                .build();

            // Group header row
            let gh = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(6)
                .build();
            let app_lbl = gtk4::Label::builder()
                .label(&format!(
                    "{}{}",
                    app_name,
                    if items.len() > 1 {
                        format!(" ({})", items.len())
                    } else {
                        String::new()
                    }
                ))
                .css_classes(["tile-title"])
                .halign(gtk4::Align::Start)
                .hexpand(true)
                .build();
            let dismiss_grp = gtk4::Button::builder()
                .label("×")
                .css_classes(["mini-chip"])
                .build();
            {
                let h = Arc::clone(&self.handle);
                let rt = self.rt.clone();
                let name = app_name.clone();
                dismiss_grp.connect_clicked(move |_| {
                    let h = Arc::clone(&h);
                    let name = name.clone();
                    rt.spawn(async move {
                        h.dismiss_app(&name).await;
                    });
                });
            }
            gh.append(&app_lbl);
            gh.append(&dismiss_grp);
            card.append(&gh);

            for item in items.iter().take(5) {
                let row = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Vertical)
                    .spacing(2)
                    .css_classes(["notif-item-row"])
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
                {
                    let h = Arc::clone(&self.handle);
                    let rt = self.rt.clone();
                    let id = item.id;
                    x_btn.connect_clicked(move |_| {
                        let h = Arc::clone(&h);
                        rt.spawn(async move { h.dismiss(id).await });
                    });
                }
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

                card.append(&row);
            }

            self.list_box.append(&card);
        }
    }
}
