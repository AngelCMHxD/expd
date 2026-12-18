use expressive_core::umbriel::{self, UmbrielState};
use gtk4::prelude::*;
use std::rc::Rc;

pub struct KeyboardShadeView {
    pub root: gtk4::Box,
    list_box: gtk4::Box,
    rt: tokio::runtime::Handle,
}

impl KeyboardShadeView {
    pub fn new(rt: tokio::runtime::Handle) -> Rc<Self> {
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

        let title = gtk4::Label::builder()
            .label("Keyboard Layout")
            .css_classes(["qs-title"])
            .halign(gtk4::Align::Start)
            .build();

        let list_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .build();

        root.append(&title);
        root.append(&list_box);

        Rc::new(Self { root, list_box, rt })
    }

    pub fn update(&self, state: &UmbrielState) {
        while let Some(child) = self.list_box.first_child() {
            self.list_box.remove(&child);
        }

        if state.keyboard_layouts.is_empty() {
            let empty = gtk4::Label::builder()
                .label("Single system keyboard layout active")
                .css_classes(["qs-sub"])
                .halign(gtk4::Align::Start)
                .build();
            self.list_box.append(&empty);
            return;
        }

        let cur = state.current_keyboard_layout_index;
        let total = state.keyboard_layouts.len();

        for (idx, name) in state.keyboard_layouts.iter().enumerate() {
            let code = umbriel::layout_short_code(name, &state.keyboard_layouts);
            let is_active = idx == cur;
            let btn = gtk4::Button::builder()
                .label(&format!("{code}   ·   {name}"))
                .css_classes(if is_active {
                    vec!["list-row", "active"]
                } else {
                    vec!["list-row"]
                })
                .build();
            let rt = self.rt.clone();
            btn.connect_clicked(move |_| {
                rt.spawn(async move {
                    umbriel::select_keyboard_layout(cur, idx, total).await;
                });
            });
            self.list_box.append(&btn);
        }
    }
}
