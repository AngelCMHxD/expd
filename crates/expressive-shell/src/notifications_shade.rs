use crate::icons::{self, VectorIcon};
use crate::tooltip::TooltipRequest;
use expressive_core::desktop::AppCatalog;
use expressive_core::notifications::{NotificationEntry, NotificationHandle, NotificationImage};
use expressive_core::theme::Rgb;
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::sync::Arc;

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn malloc_trim(pad: usize) -> i32;
}

fn trim_heap() {
    #[cfg(target_os = "linux")]
    unsafe {
        let _ = malloc_trim(0);
    }
}

const MAX_LIST_HEIGHT: f64 = 520.0;
const BOTTOM_BAR_AND_CHROME_H: f64 = 14.0 + 12.0 + 38.0 + 14.0; // 78px

/// Shared dynamic icon slot rendered in Cairo using live computed CSS foreground color.
fn make_vec_icon(icon: VectorIcon, box_size: i32, draw_size: f64) -> (gtk4::DrawingArea, Rc<RefCell<VectorIcon>>) {
    let state = Rc::new(RefCell::new(icon));
    let area = gtk4::DrawingArea::builder()
        .content_width(box_size)
        .content_height(box_size)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .build();
    let st = Rc::clone(&state);
    area.set_draw_func(move |w, cr, width, height| {
        let rgba = w.color();
        let fg = Rgb {
            r: rgba.red() as f64,
            g: rgba.green() as f64,
            b: rgba.blue() as f64,
        };
        let ic = st.borrow();
        icons::draw_icon(
            cr,
            &ic,
            width as f64 * 0.5,
            height as f64 * 0.5,
            draw_size,
            fg,
            fg,
            rgba.alpha() as f64,
        );
    });
    (area, state)
}

fn rgba_to_texture(img: &NotificationImage) -> gdk::Texture {
    let bytes = glib::Bytes::from_owned(img.rgba.clone());
    gdk::MemoryTexture::new(
        img.width,
        img.height,
        gdk::MemoryFormat::R8g8b8a8,
        &bytes,
        (img.width.max(1) as usize) * 4,
    )
    .upcast()
}

fn load_texture_from_path(raw: &str) -> Option<gdk::Texture> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = trimmed.strip_prefix("file://").unwrap_or(trimmed);
    if !path.starts_with('/') || !std::path::Path::new(path).exists() {
        return None;
    }
    gdk::Texture::from_filename(path).ok()
}

fn resolve_context_texture(entry: &NotificationEntry) -> Option<gdk::Texture> {
    if let Some(img) = entry.image_data.as_ref() {
        return Some(rgba_to_texture(img));
    }
    load_texture_from_path(&entry.image_path)
}

fn resolve_attachment_texture(entry: &NotificationEntry) -> Option<(gdk::Texture, bool)> {
    if let Some(tex) = load_texture_from_path(&entry.attachment_path) {
        return Some((tex, false));
    }
    if let Some(tex) = resolve_context_texture(entry) {
        return Some((tex, true));
    }
    None
}

#[derive(Clone)]
enum ResolvedIcon {
    File(String),
    Theme(String),
}

fn resolve_app_icon(
    catalog: &AppCatalog,
    app_icon: &str,
    desktop_entry: &str,
    app_name: &str,
) -> Option<ResolvedIcon> {
    let theme = gdk::Display::default().map(|d| gtk4::IconTheme::for_display(&d));
    let try_candidate = |raw: &str| -> Option<ResolvedIcon> {
        let t = raw.trim();
        if t.is_empty() {
            return None;
        }
        let p = t.strip_prefix("file://").unwrap_or(t);
        if p.starts_with('/') {
            if std::path::Path::new(p).exists() {
                return Some(ResolvedIcon::File(p.to_string()));
            }
            return None;
        }
        if let Some(th) = theme.as_ref()
            && th.has_icon(t)
        {
            return Some(ResolvedIcon::Theme(t.to_string()));
        }
        None
    };

    if let Some(found) = try_candidate(app_icon) {
        return Some(found);
    }
    if !desktop_entry.is_empty()
        && let Some(ic) = catalog.icon_for_app_id(desktop_entry)
        && let Some(found) = try_candidate(&ic)
    {
        return Some(found);
    }
    if !app_name.is_empty() {
        if let Some(ic) = catalog.icon_for_app_id(app_name)
            && let Some(found) = try_candidate(&ic)
        {
            return Some(found);
        }
        if let Some(found) = try_candidate(&app_name.to_lowercase()) {
            return Some(found);
        }
    }
    None
}

fn make_resolved_image(icon: &ResolvedIcon, pixel_size: i32) -> gtk4::Image {
    let img = match icon {
        ResolvedIcon::File(path) => gtk4::Image::from_file(path),
        ResolvedIcon::Theme(name) => gtk4::Image::from_icon_name(name),
    };
    img.set_pixel_size(pixel_size);
    img.set_halign(gtk4::Align::Center);
    img.set_valign(gtk4::Align::Center);
    img
}

/// 36×36 circular app icon badge (tinted `@primary_container` circle with inset app icon or bell).
fn make_app_circle(icon: Option<&ResolvedIcon>) -> gtk4::Box {
    let circle = gtk4::Box::builder()
        .css_classes(["notif-app-circle"])
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Start)
        .overflow(gtk4::Overflow::Hidden)
        .build();
    circle.set_size_request(36, 36);
    if let Some(ic) = icon {
        let img = make_resolved_image(ic, 26);
        img.set_hexpand(true);
        img.set_vexpand(true);
        circle.append(&img);
    } else {
        let (bell, _) = make_vec_icon(
            VectorIcon::Bell {
                dnd: false,
                unread: false,
            },
            36,
            16.0,
        );
        bell.set_hexpand(true);
        bell.set_vexpand(true);
        circle.append(&bell);
    }
    circle
}

/// 36×36 circular sender avatar using `adw::Avatar` (GPU center-cropped circle, zero layout bloat).
fn make_context_avatar(tex: &gdk::Texture, size: i32) -> adw::Avatar {
    let av = adw::Avatar::new(size, None, false);
    av.set_custom_image(Some(tex));
    av.set_halign(gtk4::Align::Center);
    av.set_valign(gtk4::Align::Start);
    av
}

/// 38×38 left icon rail for single notifications: context avatar + optional 16×16 app corner badge,
/// or 36×36 circular app icon.
fn make_single_avatar(entry: &NotificationEntry, app_icon: Option<&ResolvedIcon>) -> gtk4::Widget {
    if let Some(ctx_tex) = resolve_context_texture(entry) {
        let ov = gtk4::Overlay::new();
        ov.set_size_request(38, 38);
        ov.set_halign(gtk4::Align::Start);
        ov.set_valign(gtk4::Align::Start);

        let av = make_context_avatar(&ctx_tex, 36);
        av.set_halign(gtk4::Align::Center);
        av.set_valign(gtk4::Align::Center);
        ov.set_child(Some(&av));

        if let Some(ic) = app_icon {
            let badge = gtk4::Box::builder()
                .css_classes(["notif-corner-badge"])
                .halign(gtk4::Align::End)
                .valign(gtk4::Align::End)
                .build();
            badge.set_size_request(16, 16);
            let bimg = make_resolved_image(ic, 11);
            bimg.set_hexpand(true);
            bimg.set_vexpand(true);
            badge.append(&bimg);
            ov.add_overlay(&badge);
        }
        ov.upcast()
    } else {
        let wrap = gtk4::Box::builder()
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Start)
            .build();
        wrap.set_size_request(38, 38);
        let c = make_app_circle(app_icon);
        c.set_halign(gtk4::Align::Center);
        c.set_valign(gtk4::Align::Center);
        c.set_hexpand(true);
        c.set_vexpand(true);
        wrap.append(&c);
        wrap.upcast()
    }
}

/// Populate optional BigPicture attachment preview + M3 text actions lazily on expand.
fn populate_extra_section(
    col: &gtk4::Box,
    entry: &NotificationEntry,
    handle: &Arc<NotificationHandle>,
    rt: &tokio::runtime::Handle,
) -> f64 {
    while let Some(ch) = col.first_child() {
        col.remove(&ch);
    }
    let mut est_h = 0.0;

    if let Some((tex, only_if_large)) = resolve_attachment_texture(entry) {
        let qualifies = !only_if_large || tex.width() >= 100 || tex.height() >= 100;
        if qualifies {
            let aspect = if tex.width() > 0 && tex.height() > 0 {
                tex.height() as f64 / tex.width() as f64
            } else {
                0.56
            };
            let target_h = ((292.0 * aspect).round() as i32).clamp(88, 168);

            let pic = gtk4::Picture::for_paintable(&tex);
            pic.set_can_shrink(true);
            pic.set_content_fit(gtk4::ContentFit::Cover);

            let clip = gtk4::ScrolledWindow::builder()
                .hscrollbar_policy(gtk4::PolicyType::External)
                .vscrollbar_policy(gtk4::PolicyType::External)
                .propagate_natural_width(false)
                .propagate_natural_height(false)
                .min_content_height(target_h)
                .max_content_height(target_h)
                .margin_top(6)
                .css_classes(["notif-big-img"])
                .overflow(gtk4::Overflow::Hidden)
                .child(&pic)
                .build();
            col.append(&clip);
            est_h += target_h as f64 + 6.0;
        }
    }

    if !entry.actions.is_empty() {
        let act_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(14)
            .margin_top(6)
            .build();
        for act in &entry.actions {
            let btn = gtk4::Button::builder()
                .label(&act.label)
                .css_classes(["notif-action-link"])
                .build();
            btn.set_cursor_from_name(Some("pointer"));
            let h = Arc::clone(handle);
            let rt_c = rt.clone();
            let id = entry.id;
            let key = act.id.clone();
            btn.connect_clicked(move |_| {
                let h = Arc::clone(&h);
                let key = key.clone();
                rt_c.spawn(async move {
                    h.invoke_action(id, &key).await;
                });
            });
            act_row.append(&btn);
        }
        col.append(&act_row);
        est_h += 28.0;
    }

    est_h
}

struct ChildRowSlot {
    entry: NotificationEntry,
    revealer: gtk4::Revealer,
    expanded: Cell<bool>,
    removing: Cell<bool>,
    extra_est_h: Cell<f64>,
}

struct GroupSlot {
    app_key: String,
    app_name: RefCell<String>,
    app_icon: RefCell<Option<ResolvedIcon>>,
    revealer: gtk4::Revealer,
    card: gtk4::Box,
    body_container: gtk4::Box,
    expanded: Cell<bool>,
    removing: Cell<bool>,
    is_group: Cell<bool>,
    items_snapshot: RefCell<Vec<NotificationEntry>>,
    child_rows: RefCell<Vec<Rc<ChildRowSlot>>>,
    single_extra_est_h: Cell<f64>,
}

impl GroupSlot {
    fn estimated_height(&self) -> f64 {
        if self.removing.get() {
            return 0.0;
        }
        let items = self.items_snapshot.borrow();
        if items.is_empty() {
            return 0.0;
        }
        if items.len() == 1 {
            let e = &items[0];
            let has_body = !e.body.is_empty();
            if self.expanded.get() {
                let body_lines = if has_body {
                    ((e.body.len() as f64 / 38.0).ceil()).clamp(1.0, 6.0)
                } else {
                    0.0
                };
                let app_hdr = if e.summary != e.app_name { 16.0 } else { 0.0 };
                24.0 + 20.0 + app_hdr + body_lines * 16.0 + self.single_extra_est_h.get() + 4.0
            } else {
                24.0 + if has_body { 40.0 } else { 36.0 }
            }
        } else if !self.expanded.get() {
            let previews = items.len().min(2) as f64;
            24.0 + 22.0 + previews * 21.0 + 4.0
        } else {
            let rows = self.child_rows.borrow();
            let mut h = 56.0;
            for r in rows.iter() {
                if r.removing.get() {
                    continue;
                }
                let has_body = !r.entry.body.is_empty();
                if r.expanded.get() {
                    let body_lines = if has_body {
                        ((r.entry.body.len() as f64 / 36.0).ceil()).clamp(1.0, 6.0)
                    } else {
                        0.0
                    };
                    h += 23.0 + 20.0 + body_lines * 16.0 + r.extra_est_h.get() + 4.0;
                } else {
                    h += 23.0 + if has_body { 38.0 } else { 36.0 };
                }
            }
            h
        }
    }
}

/// Android 17 / Material 3 Expressive Notifications Shade:
/// - Borderless segmented group stack (`22px` outer / `6px` inner radii, `3px` gaps)
/// - Collapsible app groups with `[ N ⌄ ]` / `[ N ⌃ ]` count pills & 2-line previews
/// - Expanded hairline-divided conversation rows with circular avatars, BigPicture, and actions
/// - Hover-revealed dismiss `×` buttons (steady slot, zero text reflow) + right-click dismiss
/// - Live overflow shelf pill with hidden group icons when scrolled
/// - Bottom Android action bar: `[DND]` `[ Clear all ]` `[Quick Settings]` with floating tooltips
pub struct NotificationsShadeView {
    pub root: gtk4::Box,
    stack_clip: gtk4::Overlay,
    scroll: gtk4::ScrolledWindow,
    list_box: gtk4::Box,
    shelf_revealer: gtk4::Revealer,
    shelf_icons_box: gtk4::Box,
    empty_card: gtk4::Box,
    empty_title: gtk4::Label,
    empty_sub: gtk4::Label,
    dnd_btn: gtk4::Button,
    dnd_icon_state: Rc<RefCell<VectorIcon>>,
    dnd_icon_area: gtk4::DrawingArea,
    clear_btn: gtk4::Button,
    handle: Arc<NotificationHandle>,
    catalog: Rc<AppCatalog>,
    rt: tokio::runtime::Handle,
    groups: RefCell<Vec<Rc<GroupSlot>>>,
    clearing_all: Cell<bool>,
    on_height_change: RefCell<Option<Box<dyn Fn(f64)>>>,
    on_tooltip: Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>>,
    on_open_notif: Rc<Box<dyn Fn(&NotificationEntry)>>,
    last_reported_h: Cell<f64>,
    last_count: Cell<usize>,
    last_shelf_keys: RefCell<Vec<String>>,
}

impl NotificationsShadeView {
    pub fn new(
        handle: Arc<NotificationHandle>,
        catalog: Rc<AppCatalog>,
        rt: tokio::runtime::Handle,
        on_dnd_changed: impl Fn(bool) + 'static,
        on_open_qs: impl Fn() + 'static,
        on_open_notif: impl Fn(&NotificationEntry) + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(12)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(14)
            .margin_end(14)
            .hexpand(true)
            .vexpand(true)
            .build();

        // 1. Empty state card (92px tall, 22px radius)
        let empty_card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .valign(gtk4::Align::Center)
            .halign(gtk4::Align::Fill)
            .css_classes(["notif-empty-card"])
            .build();
        empty_card.set_size_request(-1, 92);

        let empty_inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .valign(gtk4::Align::Center)
            .halign(gtk4::Align::Center)
            .vexpand(true)
            .build();
        let empty_title = gtk4::Label::builder()
            .label("No notifications")
            .css_classes(["notif-empty-title"])
            .build();
        let empty_sub = gtk4::Label::builder()
            .label("You're all caught up")
            .css_classes(["notif-empty-sub"])
            .build();
        empty_inner.append(&empty_title);
        empty_inner.append(&empty_sub);
        empty_card.append(&empty_inner);

        // 2. Scrollable 22px-clipped group stack + bottom overflow shelf
        let list_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(3)
            .build();

        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .propagate_natural_height(false)
            .vexpand(true)
            .child(&list_box)
            .build();

        let shelf_icons_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Center)
            .margin_start(16)
            .margin_end(16)
            .build();

        let shelf_pill = gtk4::Button::builder()
            .css_classes(["notif-overflow-pill"])
            .child(&shelf_icons_box)
            .hexpand(true)
            .build();
        shelf_pill.set_size_request(-1, 40);
        shelf_pill.set_cursor_from_name(Some("pointer"));

        let shelf_lip = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .css_classes(["notif-overflow-lip"])
            .build();
        shelf_lip.append(&shelf_pill);

        let shelf_revealer = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideUp)
            .transition_duration(180)
            .reveal_child(false)
            .valign(gtk4::Align::End)
            .halign(gtk4::Align::Fill)
            .child(&shelf_lip)
            .build();

        let stack_clip = gtk4::Overlay::new();
        stack_clip.add_css_class("notif-stack-clip");
        stack_clip.set_overflow(gtk4::Overflow::Hidden);
        stack_clip.set_vexpand(true);
        stack_clip.set_visible(false);
        stack_clip.set_child(Some(&scroll));
        stack_clip.add_overlay(&shelf_revealer);

        // Smooth scroll on overflow shelf click
        {
            let sc = scroll.clone();
            shelf_pill.connect_clicked(move |_| {
                let adj = sc.vadjustment();
                let max_y = (adj.upper() - adj.page_size()).max(0.0);
                let from = adj.value();
                let to = (from + 200.0).min(max_y);
                if (to - from).abs() < 1.0 {
                    return;
                }
                let adj_c = adj.clone();
                let target = adw::CallbackAnimationTarget::new(move |v| {
                    adj_c.set_value(v);
                });
                let anim = adw::TimedAnimation::new(&sc, from, to, 280, target);
                anim.set_easing(adw::Easing::EaseOutCubic);
                anim.play();
            });
        }

        // 3. Bottom Android 17 Action Bar: [ DND ] [  Clear all  ] [ Settings ]
        let bottom_bar = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();

        let (dnd_icon_area, dnd_icon_state) = make_vec_icon(
            VectorIcon::Bell {
                dnd: handle.dnd(),
                unread: false,
            },
            20,
            16.0,
        );
        let dnd_btn = gtk4::Button::builder()
            .css_classes(["notif-bar-circle"])
            .child(&dnd_icon_area)
            .build();
        dnd_btn.set_size_request(48, 38);
        dnd_btn.set_cursor_from_name(Some("pointer"));
        if handle.dnd() {
            dnd_btn.add_css_class("active");
        }

        let clear_btn = gtk4::Button::builder()
            .label("Clear all")
            .css_classes(["notif-clear-pill"])
            .hexpand(true)
            .sensitive(false)
            .opacity(0.55)
            .build();
        clear_btn.set_size_request(-1, 38);
        clear_btn.set_cursor_from_name(Some("pointer"));

        let (qs_icon_area, _) = make_vec_icon(VectorIcon::Settings, 20, 16.0);
        let qs_btn = gtk4::Button::builder()
            .css_classes(["notif-bar-circle"])
            .child(&qs_icon_area)
            .build();
        qs_btn.set_size_request(48, 38);
        qs_btn.set_cursor_from_name(Some("pointer"));
        qs_btn.connect_clicked(move |_| on_open_qs());

        bottom_bar.append(&dnd_btn);
        bottom_bar.append(&clear_btn);
        bottom_bar.append(&qs_btn);

        root.append(&empty_card);
        root.append(&stack_clip);
        root.append(&bottom_bar);

        let on_tooltip: Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>> =
            Rc::new(RefCell::new(None));

        // Attach floating tooltips to DND and Quick Settings bottom buttons
        {
            let h = Arc::clone(&handle);
            let cb_ref = Rc::clone(&on_tooltip);
            attach_tooltip(&dnd_btn, cb_ref, move || {
                if h.dnd() {
                    "Turn off Do Not Disturb".to_string()
                } else {
                    "Do Not Disturb".to_string()
                }
            });
        }
        attach_tooltip(&qs_btn, Rc::clone(&on_tooltip), || {
            "Quick Settings".to_string()
        });

        let view = Rc::new(Self {
            root,
            stack_clip,
            scroll,
            list_box,
            shelf_revealer,
            shelf_icons_box,
            empty_card,
            empty_title,
            empty_sub,
            dnd_btn,
            dnd_icon_state,
            dnd_icon_area,
            clear_btn,
            handle,
            catalog,
            rt,
            groups: RefCell::new(Vec::new()),
            clearing_all: Cell::new(false),
            on_height_change: RefCell::new(None),
            on_tooltip,
            on_open_notif: Rc::new(Box::new(on_open_notif)),
            last_reported_h: Cell::new(170.0),
            last_count: Cell::new(0),
            last_shelf_keys: RefCell::new(Vec::new()),
        });

        // Wire DND button click
        {
            let v = Rc::clone(&view);
            view.dnd_btn.connect_clicked(move |_| {
                let next = !v.handle.dnd();
                v.handle.set_dnd(next);
                v.set_dnd_visual(next);
                on_dnd_changed(next);
            });
        }

        // Wire Clear all cascade
        {
            let v = Rc::clone(&view);
            view.clear_btn.connect_clicked(move |_| {
                v.animate_clear_all();
            });
        }

        // Wire scroll adjustment -> live overflow shelf icon updates
        {
            let adj = view.scroll.vadjustment();
            let v1 = Rc::clone(&view);
            adj.connect_value_changed(move |_| v1.refresh_overflow_shelf());
            let v2 = Rc::clone(&view);
            adj.connect_changed(move |_| v2.refresh_overflow_shelf());
        }

        view
    }

    pub fn set_on_height_change(&self, cb: impl Fn(f64) + 'static) {
        *self.on_height_change.borrow_mut() = Some(Box::new(cb));
    }

    pub fn set_on_tooltip(&self, cb: impl Fn(TooltipRequest) + 'static) {
        *self.on_tooltip.borrow_mut() = Some(Box::new(cb));
    }

    pub fn preferred_height(&self) -> f64 {
        let groups = self.groups.borrow();
        let active: Vec<_> = groups.iter().filter(|g| !g.removing.get()).collect();
        if active.is_empty() {
            return 92.0 + BOTTOM_BAR_AND_CHROME_H; // 170px
        }
        let mut list_h = 0.0;
        for (idx, g) in active.iter().enumerate() {
            list_h += g.estimated_height();
            if idx + 1 < active.len() {
                list_h += 3.0;
            }
        }
        (list_h.min(MAX_LIST_HEIGHT) + BOTTOM_BAR_AND_CHROME_H).clamp(170.0, 598.0)
    }

    fn notify_height_if_changed(self: &Rc<Self>) {
        let h = self.preferred_height();
        if (h - self.last_reported_h.get()).abs() > 1.0 {
            self.last_reported_h.set(h);
            if let Some(cb) = self.on_height_change.borrow().as_ref() {
                cb(h);
            }
        }
        let v = Rc::clone(self);
        glib::idle_add_local_once(move || v.refresh_overflow_shelf());
    }

    pub fn set_dnd_visual(&self, active: bool) {
        if active {
            self.dnd_btn.add_css_class("active");
            self.empty_title.set_label("Do Not Disturb is active");
            self.empty_sub.set_label("Notifications are silenced");
        } else {
            self.dnd_btn.remove_css_class("active");
            self.empty_title.set_label("No notifications");
            self.empty_sub.set_label("You're all caught up");
        }
        *self.dnd_icon_state.borrow_mut() = VectorIcon::Bell {
            dnd: active,
            unread: false,
        };
        self.dnd_icon_area.queue_draw();
    }

    fn refresh_segment_classes(&self) {
        let groups = self.groups.borrow();
        let active_indices: Vec<usize> = groups
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.removing.get())
            .map(|(i, _)| i)
            .collect();
        let first = active_indices.first().copied();
        let last = active_indices.last().copied();
        for (i, g) in groups.iter().enumerate() {
            if Some(i) == first {
                g.card.add_css_class("first");
            } else {
                g.card.remove_css_class("first");
            }
            if Some(i) == last {
                g.card.add_css_class("last");
            } else {
                g.card.remove_css_class("last");
            }
        }
    }

    fn refresh_overflow_shelf(&self) {
        let adj = self.scroll.vadjustment();
        let upper = adj.upper();
        let page = adj.page_size();
        let val = adj.value();
        let has_overflow = upper > page + 6.0 && val < (upper - page - 6.0);
        if !has_overflow {
            self.shelf_revealer.set_reveal_child(false);
            self.last_shelf_keys.borrow_mut().clear();
            return;
        }

        let cutoff = val + page - 34.0;
        let groups = self.groups.borrow();
        let mut hidden: Vec<(String, Option<ResolvedIcon>)> = Vec::new();
        for g in groups.iter() {
            if g.removing.get() {
                continue;
            }
            if let Some(bounds) = g.revealer.compute_bounds(&self.list_box) {
                let bottom = bounds.y() as f64 + bounds.height() as f64;
                if bottom > cutoff {
                    hidden.push((g.app_key.clone(), g.app_icon.borrow().clone()));
                }
            }
        }

        if hidden.is_empty() {
            self.shelf_revealer.set_reveal_child(false);
            self.last_shelf_keys.borrow_mut().clear();
            return;
        }

        let new_keys: Vec<String> = hidden.iter().map(|(k, _)| k.clone()).collect();
        if *self.last_shelf_keys.borrow() != new_keys {
            while let Some(ch) = self.shelf_icons_box.first_child() {
                self.shelf_icons_box.remove(&ch);
            }
            for (_, icon) in hidden.into_iter().take(10) {
                if let Some(ic) = icon {
                    let img = make_resolved_image(&ic, 18);
                    self.shelf_icons_box.append(&img);
                } else {
                    let (bell, _) = make_vec_icon(
                        VectorIcon::Bell {
                            dnd: false,
                            unread: false,
                        },
                        18,
                        14.0,
                    );
                    bell.add_css_class("notif-shelf-fallback");
                    self.shelf_icons_box.append(&bell);
                }
            }
            *self.last_shelf_keys.borrow_mut() = new_keys;
        }
        self.shelf_revealer.set_reveal_child(true);
    }

    fn animate_clear_all(self: &Rc<Self>) {
        if self.clearing_all.get() || self.groups.borrow().is_empty() {
            return;
        }
        self.clearing_all.set(true);
        self.shelf_revealer.set_reveal_child(false);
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
        self.refresh_segment_classes();
        self.notify_height_if_changed();

        let h = Arc::clone(&self.handle);
        let rt = self.rt.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(235), move || {
            rt.spawn(async move {
                h.dismiss_app(&app_name).await;
            });
        });
    }

    fn animate_dismiss_child(
        self: &Rc<Self>,
        id: u32,
        row: Rc<ChildRowSlot>,
        group: Rc<GroupSlot>,
    ) {
        if row.removing.get() || group.removing.get() {
            return;
        }
        let remaining = group
            .child_rows
            .borrow()
            .iter()
            .filter(|r| !r.removing.get())
            .count();
        if remaining <= 1 {
            let name = group.app_name.borrow().clone();
            self.animate_dismiss_group(name, group);
            return;
        }
        row.removing.set(true);
        row.revealer.set_reveal_child(false);
        if let Some(ch) = row.revealer.child() {
            animate_opacity(&ch, 1.0, 0.0, 140);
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
        let has_any = !entries.is_empty();
        self.empty_card.set_visible(!has_any);
        self.stack_clip.set_visible(has_any);
        self.clear_btn.set_sensitive(has_any);
        self.clear_btn.set_opacity(if has_any { 1.0 } else { 0.55 });
        if !has_any {
            self.shelf_revealer.set_reveal_child(false);
            self.last_shelf_keys.borrow_mut().clear();
        }

        // Group notifications by lowercase app_name ordered by recency
        let mut order: Vec<String> = Vec::new();
        let mut by_key: HashMap<String, (String, Vec<NotificationEntry>)> = HashMap::new();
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
                list.push(entry.clone());
            }
        }

        let next_keys: HashSet<&String> = order.iter().collect();

        // 1. Remove departed groups
        let mut removed_any = false;
        {
            let mut groups = self.groups.borrow_mut();
            let mut i = 0;
            while i < groups.len() {
                if !next_keys.contains(&groups[i].app_key) {
                    let removed = groups.remove(i);
                    self.list_box.remove(&removed.revealer);
                    removed_any = true;
                } else {
                    i += 1;
                }
            }
        }

        // 2. Insert or update groups preserving expanded state & recency order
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
            let resolved_icon = items.iter().find_map(|e| {
                resolve_app_icon(&self.catalog, &e.app_icon, &e.desktop_entry, &app_name)
            });

            let group_rc = if let Some(existing) = existing_map.remove(&key) {
                *existing.app_name.borrow_mut() = app_name;
                *existing.app_icon.borrow_mut() = resolved_icon;
                existing.removing.set(false);
                existing.revealer.set_reveal_child(true);
                existing.card.set_opacity(1.0);
                let changed = *existing.items_snapshot.borrow() != items;
                if changed {
                    *existing.items_snapshot.borrow_mut() = items;
                    self.rebuild_group_contents(&existing);
                }
                existing
            } else {
                let grp = self.create_group_slot(&key, app_name, resolved_icon, items, animate_new);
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

            self.list_box
                .reorder_child_after(&group_rc.revealer, prev_widget.as_ref());
            prev_widget = Some(group_rc.revealer.clone().upcast());
            next_groups.push(group_rc);
        }

        *self.groups.borrow_mut() = next_groups;
        self.refresh_segment_classes();
        self.notify_height_if_changed();
        if removed_any || entries.is_empty() {
            glib::idle_add_local_once(trim_heap);
        }
    }

    fn create_group_slot(
        self: &Rc<Self>,
        app_key: &str,
        app_name: String,
        app_icon: Option<ResolvedIcon>,
        items: Vec<NotificationEntry>,
        animate_in: bool,
    ) -> Rc<GroupSlot> {
        let is_group = items.len() > 1;
        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(0)
            .css_classes(["notif-card"])
            .overflow(gtk4::Overflow::Hidden)
            .opacity(if animate_in { 0.0 } else { 1.0 })
            .build();

        let body_container = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(0)
            .build();
        card.append(&body_container);

        let revealer = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideDown)
            .transition_duration(230)
            .reveal_child(!animate_in)
            .child(&card)
            .build();

        let slot = Rc::new(GroupSlot {
            app_key: app_key.to_string(),
            app_name: RefCell::new(app_name),
            app_icon: RefCell::new(app_icon),
            revealer,
            card,
            body_container,
            expanded: Cell::new(false),
            removing: Cell::new(false),
            is_group: Cell::new(is_group),
            items_snapshot: RefCell::new(items),
            child_rows: RefCell::new(Vec::new()),
            single_extra_est_h: Cell::new(0.0),
        });

        self.rebuild_group_contents(&slot);
        slot
    }

    fn rebuild_group_contents(self: &Rc<Self>, slot: &Rc<GroupSlot>) {
        while let Some(ch) = slot.body_container.first_child() {
            slot.body_container.remove(&ch);
        }
        slot.child_rows.borrow_mut().clear();

        let items = slot.items_snapshot.borrow().clone();
        if items.is_empty() {
            return;
        }
        let is_group = items.len() > 1;
        slot.is_group.set(is_group);

        if !is_group {
            slot.card.remove_css_class("expanded");
            self.populate_single_notification(slot, &items[0]);
        } else {
            if slot.expanded.get() {
                slot.card.add_css_class("expanded");
            } else {
                slot.card.remove_css_class("expanded");
            }
            self.populate_multi_group(slot, &items);
        }
    }

    /// Single-notification card layout (`SingleNotificationRow.qml`)
    fn populate_single_notification(
        self: &Rc<Self>,
        slot: &Rc<GroupSlot>,
        entry: &NotificationEntry,
    ) {
        let app_icon = slot.app_icon.borrow().clone();
        let expanded = slot.expanded.get();

        let outer = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .css_classes(["notif-single-row"])
            .build();
        outer.set_cursor_from_name(Some("pointer"));

        let avatar = make_single_avatar(entry, app_icon.as_ref());
        outer.append(&avatar);

        let text_col = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .hexpand(true)
            .build();

        // Top row: text titles + hover × + expand chevron
        let top_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();

        let title_stack = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .hexpand(true)
            .build();

        let app_hdr_lbl = gtk4::Label::builder()
            .label(format!("{}  ·  {}", entry.app_name, entry.time_label))
            .css_classes(["notif-meta"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .visible(expanded && entry.summary != entry.app_name)
            .build();
        title_stack.append(&app_hdr_lbl);

        let sum_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(5)
            .build();
        let sum_lbl = gtk4::Label::builder()
            .label(if entry.summary.is_empty() {
                &entry.app_name
            } else {
                &entry.summary
            })
            .css_classes(["notif-summary"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        let time_inline = gtk4::Label::builder()
            .label(format!("·  {}", entry.time_label))
            .css_classes(["notif-meta"])
            .halign(gtk4::Align::Start)
            .visible(!expanded || entry.summary == entry.app_name)
            .build();
        sum_row.append(&sum_lbl);
        sum_row.append(&time_inline);
        title_stack.append(&sum_row);

        // Hover-revealed 24×24 × dismiss button
        let (x_ic, _) = make_vec_icon(VectorIcon::Close, 14, 11.0);
        let dismiss_btn = gtk4::Button::builder()
            .css_classes(["notif-icon-pill", "notif-hover-x"])
            .valign(gtk4::Align::Start)
            .child(&x_ic)
            .build();
        dismiss_btn.set_size_request(24, 24);
        dismiss_btn.set_cursor_from_name(Some("pointer"));
        {
            let v: Weak<Self> = Rc::downgrade(self);
            let s: Weak<GroupSlot> = Rc::downgrade(slot);
            let name = entry.app_name.clone();
            dismiss_btn.connect_clicked(move |_| {
                if let (Some(v), Some(s)) = (v.upgrade(), s.upgrade()) {
                    v.animate_dismiss_group(name.clone(), s);
                }
            });
        }

        // Dedicated 24×24 expand/collapse chevron
        let (chev_area, chev_state) = make_vec_icon(
            if expanded {
                VectorIcon::ChevronUp
            } else {
                VectorIcon::ChevronDown
            },
            14,
            11.0,
        );
        let exp_btn = gtk4::Button::builder()
            .css_classes(["notif-icon-pill"])
            .valign(gtk4::Align::Start)
            .child(&chev_area)
            .build();
        exp_btn.set_size_request(24, 24);
        exp_btn.set_cursor_from_name(Some("pointer"));

        top_row.append(&title_stack);
        top_row.append(&dismiss_btn);
        top_row.append(&exp_btn);
        text_col.append(&top_row);

        let body_lbl = if !entry.body.is_empty() {
            let lbl = gtk4::Label::builder()
                .label(&entry.body)
                .css_classes(["notif-body"])
                .halign(gtk4::Align::Start)
                .xalign(0.0)
                .wrap(expanded)
                .lines(if expanded { 12 } else { 1 })
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .build();
            text_col.append(&lbl);
            Some(lbl)
        } else {
            None
        };

        // Lazy extra section (BigPicture + Actions only built when expanded!)
        let extra_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .build();
        if expanded {
            let est = populate_extra_section(&extra_box, entry, &self.handle, &self.rt);
            slot.single_extra_est_h.set(est);
        } else {
            slot.single_extra_est_h.set(0.0);
        }
        let extra_rev = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideDown)
            .transition_duration(220)
            .reveal_child(expanded)
            .child(&extra_box)
            .build();
        text_col.append(&extra_rev);

        outer.append(&text_col);
        slot.body_container.append(&outer);

        // Wire expand chevron toggle (smoothly expands/collapses in place, weak refs!)
        {
            let v: Weak<Self> = Rc::downgrade(self);
            let s: Weak<GroupSlot> = Rc::downgrade(slot);
            let entry_c = entry.clone();
            let same_title = entry.summary == entry.app_name;
            let app_hdr_c = app_hdr_lbl.clone();
            let time_in_c = time_inline.clone();
            let body_c = body_lbl.clone();
            let extra_box_c = extra_box.clone();
            let extra_c = extra_rev.clone();
            let chev_st = Rc::clone(&chev_state);
            let chev_ar = chev_area.clone();
            exp_btn.connect_clicked(move |_| {
                let (Some(v), Some(s)) = (v.upgrade(), s.upgrade()) else {
                    return;
                };
                let next = !s.expanded.get();
                s.expanded.set(next);
                if next {
                    let est = populate_extra_section(&extra_box_c, &entry_c, &v.handle, &v.rt);
                    s.single_extra_est_h.set(est);
                } else {
                    s.single_extra_est_h.set(0.0);
                    let s_w = Rc::downgrade(&s);
                    let eb = extra_box_c.clone();
                    glib::timeout_add_local_once(std::time::Duration::from_millis(230), move || {
                        if s_w.upgrade().is_some_and(|st| !st.expanded.get()) {
                            while let Some(ch) = eb.first_child() {
                                eb.remove(&ch);
                            }
                            trim_heap();
                        }
                    });
                }
                app_hdr_c.set_visible(next && !same_title);
                time_in_c.set_visible(!next || same_title);
                if let Some(b) = body_c.as_ref() {
                    b.set_wrap(next);
                    b.set_lines(if next { 12 } else { 1 });
                }
                extra_c.set_reveal_child(next);
                *chev_st.borrow_mut() = if next {
                    VectorIcon::ChevronUp
                } else {
                    VectorIcon::ChevronDown
                };
                chev_ar.queue_draw();
                v.notify_height_if_changed();
            });
        }

        // Left-click card to open notification; right-click to dismiss
        {
            let open_cb = Rc::clone(&self.on_open_notif);
            let entry_c = entry.clone();
            let lclick = gtk4::GestureClick::builder().button(1).build();
            lclick.connect_released(move |_, _, _, _| {
                open_cb(&entry_c);
            });
            outer.add_controller(lclick);
        }
        {
            let v: Weak<Self> = Rc::downgrade(self);
            let s: Weak<GroupSlot> = Rc::downgrade(slot);
            let name = entry.app_name.clone();
            let rclick = gtk4::GestureClick::builder().button(3).build();
            rclick.connect_released(move |_, _, _, _| {
                if let (Some(v), Some(s)) = (v.upgrade(), s.upgrade()) {
                    v.animate_dismiss_group(name.clone(), s);
                }
            });
            outer.add_controller(rclick);
        }
    }

    /// Multi-notification app group (`CollapsedGroupRow.qml` <-> `ExpandedGroupView.qml`)
    fn populate_multi_group(
        self: &Rc<Self>,
        slot: &Rc<GroupSlot>,
        items: &[NotificationEntry],
    ) {
        let app_name = slot.app_name.borrow().clone();
        let app_icon = slot.app_icon.borrow().clone();
        let latest_time = items
            .first()
            .map(|e| e.time_label.as_str())
            .unwrap_or("");
        let count = items.len();
        let expanded = slot.expanded.get();

        // Unified Header Row (stays anchored in place as previews fold & children unfold!)
        let hdr = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .css_classes(["notif-grp-hdr"])
            .build();
        hdr.set_cursor_from_name(Some("pointer"));

        let app_circle = make_app_circle(app_icon.as_ref());
        hdr.append(&app_circle);

        let right_col = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .hexpand(true)
            .valign(gtk4::Align::Center)
            .build();

        let top_line = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();

        let app_lbl = gtk4::Label::builder()
            .label(format!("{app_name}  ·  {latest_time}"))
            .css_classes(["notif-grp-title"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .hexpand(true)
            .build();

        // Hover-revealed 22×22 × dismiss button for entire group
        let (x_ic, _) = make_vec_icon(VectorIcon::Close, 12, 10.0);
        let dismiss_grp = gtk4::Button::builder()
            .css_classes(["notif-icon-pill-sm", "notif-hover-x"])
            .valign(gtk4::Align::Center)
            .child(&x_ic)
            .build();
        dismiss_grp.set_size_request(22, 22);
        dismiss_grp.set_cursor_from_name(Some("pointer"));
        {
            let v: Weak<Self> = Rc::downgrade(self);
            let s: Weak<GroupSlot> = Rc::downgrade(slot);
            let name = app_name.clone();
            dismiss_grp.connect_clicked(move |_| {
                if let (Some(v), Some(s)) = (v.upgrade(), s.upgrade()) {
                    v.animate_dismiss_group(name.clone(), s);
                }
            });
        }

        // Android `[ N ⌄ ]` / `[ N ⌃ ]` count toggle pill
        let pill_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(3)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        let count_lbl = gtk4::Label::builder()
            .label(count.to_string())
            .css_classes(["notif-count-num"])
            .build();
        let (pill_chev_area, pill_chev_state) = make_vec_icon(
            if expanded {
                VectorIcon::ChevronUp
            } else {
                VectorIcon::ChevronDown
            },
            12,
            9.5,
        );
        pill_box.append(&count_lbl);
        pill_box.append(&pill_chev_area);

        let count_pill = gtk4::Button::builder()
            .css_classes(["notif-count-pill"])
            .valign(gtk4::Align::Center)
            .child(&pill_box)
            .build();
        count_pill.set_cursor_from_name(Some("pointer"));

        top_line.append(&app_lbl);
        top_line.append(&dismiss_grp);
        top_line.append(&count_pill);
        right_col.append(&top_line);

        // Compact 2-line collapsed previews (smoothly collapses when group expands)
        let previews_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(3)
            .build();
        for item in items.iter().take(2) {
            let p_row = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(6)
                .build();
            if let Some(ctx_tex) = resolve_context_texture(item) {
                let mini_av = make_context_avatar(&ctx_tex, 16);
                mini_av.set_valign(gtk4::Align::Center);
                p_row.append(&mini_av);
            }
            let title = if item.summary.is_empty() {
                &app_name
            } else {
                &item.summary
            };
            let title_esc = glib::markup_escape_text(title);
            let body_esc = glib::markup_escape_text(&item.body);
            let markup = if body_esc.is_empty() {
                format!("<b>{title_esc}</b>")
            } else {
                format!("<b>{title_esc}</b>  <span alpha='78%'>{body_esc}</span>")
            };
            let p_lbl = gtk4::Label::builder()
                .use_markup(true)
                .label(&markup)
                .css_classes(["notif-preview-line"])
                .halign(gtk4::Align::Start)
                .xalign(0.0)
                .hexpand(true)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .lines(1)
                .build();
            p_row.append(&p_lbl);
            previews_box.append(&p_row);
        }

        let previews_rev = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideDown)
            .transition_duration(200)
            .reveal_child(!expanded)
            .child(&previews_box)
            .build();
        right_col.append(&previews_rev);

        hdr.append(&right_col);
        slot.body_container.append(&hdr);

        // Lazy expanded hairline-divided child list (empty until actually expanded!)
        let children_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(0)
            .build();

        if expanded {
            self.populate_group_children(slot, &children_box);
        }

        let children_rev = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideDown)
            .transition_duration(230)
            .reveal_child(expanded)
            .child(&children_box)
            .build();
        slot.body_container.append(&children_rev);

        // Shared expand/collapse toggle closure (weak refs — zero cycles!)
        let toggle_expand: Rc<dyn Fn()> = {
            let v: Weak<Self> = Rc::downgrade(self);
            let s: Weak<GroupSlot> = Rc::downgrade(slot);
            let p_rev = previews_rev.clone();
            let c_box = children_box.clone();
            let c_rev = children_rev.clone();
            let chev_st = Rc::clone(&pill_chev_state);
            let chev_ar = pill_chev_area.clone();
            Rc::new(move || {
                let (Some(v), Some(s)) = (v.upgrade(), s.upgrade()) else {
                    return;
                };
                let next = !s.expanded.get();
                s.expanded.set(next);
                if next {
                    s.card.add_css_class("expanded");
                    if c_box.first_child().is_none() {
                        v.populate_group_children(&s, &c_box);
                    }
                } else {
                    s.card.remove_css_class("expanded");
                    let s_w = Rc::downgrade(&s);
                    let cb = c_box.clone();
                    glib::timeout_add_local_once(std::time::Duration::from_millis(245), move || {
                        if let Some(st) = s_w.upgrade()
                            && !st.expanded.get()
                        {
                            while let Some(ch) = cb.first_child() {
                                cb.remove(&ch);
                            }
                            st.child_rows.borrow_mut().clear();
                            trim_heap();
                        }
                    });
                }
                p_rev.set_reveal_child(!next);
                c_rev.set_reveal_child(next);
                *chev_st.borrow_mut() = if next {
                    VectorIcon::ChevronUp
                } else {
                    VectorIcon::ChevronDown
                };
                chev_ar.queue_draw();
                v.notify_height_if_changed();
            })
        };

        {
            let tog = Rc::clone(&toggle_expand);
            count_pill.connect_clicked(move |_| tog());
        }
        {
            let tog = Rc::clone(&toggle_expand);
            let lclick = gtk4::GestureClick::builder().button(1).build();
            lclick.connect_released(move |_, _, _, _| tog());
            hdr.add_controller(lclick);
        }
        {
            let v: Weak<Self> = Rc::downgrade(self);
            let s: Weak<GroupSlot> = Rc::downgrade(slot);
            let name = app_name;
            let rclick = gtk4::GestureClick::builder().button(3).build();
            rclick.connect_released(move |_, _, _, _| {
                if let (Some(v), Some(s)) = (v.upgrade(), s.upgrade()) {
                    v.animate_dismiss_group(name.clone(), s);
                }
            });
            hdr.add_controller(rclick);
        }
    }

    fn populate_group_children(self: &Rc<Self>, slot: &Rc<GroupSlot>, children_box: &gtk4::Box) {
        while let Some(ch) = children_box.first_child() {
            children_box.remove(&ch);
        }
        let items = slot.items_snapshot.borrow().clone();
        let mut child_slots = Vec::with_capacity(items.len().min(20));
        for item in items.iter().take(20) {
            let child_rc = self.build_child_row(slot, item);
            children_box.append(&child_rc.revealer);
            child_slots.push(child_rc);
        }
        *slot.child_rows.borrow_mut() = child_slots;
    }

    /// Individual hairline-divided child row inside an expanded app group (`ExpandedGroupView.qml`)
    fn build_child_row(
        self: &Rc<Self>,
        group: &Rc<GroupSlot>,
        entry: &NotificationEntry,
    ) -> Rc<ChildRowSlot> {
        let wrap = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(0)
            .build();

        let hairline = gtk4::Box::builder()
            .css_classes(["notif-hairline"])
            .build();
        hairline.set_size_request(-1, 1);
        wrap.append(&hairline);

        let row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .css_classes(["notif-child-row"])
            .build();
        row.set_cursor_from_name(Some("pointer"));

        // Exact 36×36 left rail: circular context avatar (WhatsApp / Discord pfp) or clean spacer
        let rail = gtk4::Box::builder()
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Start)
            .build();
        rail.set_size_request(36, 36);
        if let Some(ctx_tex) = resolve_context_texture(entry) {
            let av = make_context_avatar(&ctx_tex, 36);
            rail.append(&av);
        }
        row.append(&rail);

        let mid = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .hexpand(true)
            .build();

        let sum_line = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(5)
            .build();
        let sum_lbl = gtk4::Label::builder()
            .label(if entry.summary.is_empty() {
                &entry.app_name
            } else {
                &entry.summary
            })
            .css_classes(["notif-summary"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        let time_lbl = gtk4::Label::builder()
            .label(format!("·  {}", entry.time_label))
            .css_classes(["notif-meta"])
            .halign(gtk4::Align::Start)
            .build();
        sum_line.append(&sum_lbl);
        sum_line.append(&time_lbl);
        mid.append(&sum_line);

        let body_lbl = if !entry.body.is_empty() {
            let lbl = gtk4::Label::builder()
                .label(&entry.body)
                .css_classes(["notif-body"])
                .halign(gtk4::Align::Start)
                .xalign(0.0)
                .wrap(false)
                .lines(1)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .build();
            mid.append(&lbl);
            Some(lbl)
        } else {
            None
        };

        // Lazy extra section (BigPicture + Actions only built when row expands!)
        let extra_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .build();
        let extra_rev = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideDown)
            .transition_duration(220)
            .reveal_child(false)
            .child(&extra_box)
            .build();
        mid.append(&extra_rev);

        // Hover-revealed 24×24 × dismiss button
        let (x_ic, _) = make_vec_icon(VectorIcon::Close, 14, 11.0);
        let dismiss_btn = gtk4::Button::builder()
            .css_classes(["notif-icon-pill", "notif-hover-x"])
            .valign(gtk4::Align::Start)
            .child(&x_ic)
            .build();
        dismiss_btn.set_size_request(24, 24);
        dismiss_btn.set_cursor_from_name(Some("pointer"));

        // Always-visible 24×24 expand chevron
        let (chev_area, chev_state) = make_vec_icon(VectorIcon::ChevronDown, 14, 11.0);
        let exp_btn = gtk4::Button::builder()
            .css_classes(["notif-icon-pill"])
            .valign(gtk4::Align::Start)
            .child(&chev_area)
            .build();
        exp_btn.set_size_request(24, 24);
        exp_btn.set_cursor_from_name(Some("pointer"));

        row.append(&mid);
        row.append(&dismiss_btn);
        row.append(&exp_btn);
        wrap.append(&row);

        let revealer = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideDown)
            .transition_duration(210)
            .reveal_child(true)
            .child(&wrap)
            .build();

        let child_slot = Rc::new(ChildRowSlot {
            entry: entry.clone(),
            revealer,
            expanded: Cell::new(false),
            removing: Cell::new(false),
            extra_est_h: Cell::new(0.0),
        });

        // Wire expand toggle (weak refs — zero cycles!)
        {
            let v: Weak<Self> = Rc::downgrade(self);
            let cs: Weak<ChildRowSlot> = Rc::downgrade(&child_slot);
            let body_c = body_lbl.clone();
            let extra_box_c = extra_box.clone();
            let extra_c = extra_rev.clone();
            let chev_st = Rc::clone(&chev_state);
            let chev_ar = chev_area.clone();
            exp_btn.connect_clicked(move |_| {
                let (Some(v), Some(cs)) = (v.upgrade(), cs.upgrade()) else {
                    return;
                };
                let next = !cs.expanded.get();
                cs.expanded.set(next);
                if next {
                    let est = populate_extra_section(&extra_box_c, &cs.entry, &v.handle, &v.rt);
                    cs.extra_est_h.set(est);
                } else {
                    cs.extra_est_h.set(0.0);
                    let cs_w = Rc::downgrade(&cs);
                    let eb = extra_box_c.clone();
                    glib::timeout_add_local_once(std::time::Duration::from_millis(230), move || {
                        if cs_w.upgrade().is_some_and(|r| !r.expanded.get()) {
                            while let Some(ch) = eb.first_child() {
                                eb.remove(&ch);
                            }
                            trim_heap();
                        }
                    });
                }
                if let Some(b) = body_c.as_ref() {
                    b.set_wrap(next);
                    b.set_lines(if next { 12 } else { 1 });
                }
                extra_c.set_reveal_child(next);
                *chev_st.borrow_mut() = if next {
                    VectorIcon::ChevronUp
                } else {
                    VectorIcon::ChevronDown
                };
                chev_ar.queue_draw();
                v.notify_height_if_changed();
            });
        }

        // Wire dismiss button & right-click (weak refs — zero cycles!)
        {
            let v: Weak<Self> = Rc::downgrade(self);
            let cs: Weak<ChildRowSlot> = Rc::downgrade(&child_slot);
            let g: Weak<GroupSlot> = Rc::downgrade(group);
            let id = entry.id;
            dismiss_btn.connect_clicked(move |_| {
                if let (Some(v), Some(cs), Some(g)) = (v.upgrade(), cs.upgrade(), g.upgrade()) {
                    v.animate_dismiss_child(id, cs, g);
                }
            });
        }
        {
            let v: Weak<Self> = Rc::downgrade(self);
            let cs: Weak<ChildRowSlot> = Rc::downgrade(&child_slot);
            let g: Weak<GroupSlot> = Rc::downgrade(group);
            let id = entry.id;
            let rclick = gtk4::GestureClick::builder().button(3).build();
            rclick.connect_released(move |_, _, _, _| {
                if let (Some(v), Some(cs), Some(g)) = (v.upgrade(), cs.upgrade(), g.upgrade()) {
                    v.animate_dismiss_child(id, cs, g);
                }
            });
            row.add_controller(rclick);
        }

        // Left-click child row to open notification
        {
            let open_cb = Rc::clone(&self.on_open_notif);
            let entry_c = entry.clone();
            let lclick = gtk4::GestureClick::builder().button(1).build();
            lclick.connect_released(move |_, _, _, _| {
                open_cb(&entry_c);
            });
            row.add_controller(lclick);
        }

        child_slot
    }
}

fn attach_tooltip(
    btn: &gtk4::Button,
    cb_ref: Rc<RefCell<Option<Box<dyn Fn(TooltipRequest)>>>>,
    label_fn: impl Fn() -> String + 'static,
) {
    let label_fn = Rc::new(label_fn);
    let motion = gtk4::EventControllerMotion::new();
    {
        let cb = Rc::clone(&cb_ref);
        let w = btn.clone().upcast::<gtk4::Widget>();
        let lf = Rc::clone(&label_fn);
        motion.connect_enter(move |_, _, _| {
            if let Some(f) = cb.borrow().as_ref() {
                f(TooltipRequest::Show {
                    target: w.clone(),
                    text: lf(),
                });
            }
        });
    }
    {
        let cb = Rc::clone(&cb_ref);
        let w = btn.clone().upcast::<gtk4::Widget>();
        motion.connect_leave(move |_| {
            if let Some(f) = cb.borrow().as_ref() {
                f(TooltipRequest::Hide {
                    target: Some(w.clone()),
                    immediate: false,
                });
            }
        });
    }
    btn.add_controller(motion);
    {
        let cb = Rc::clone(&cb_ref);
        btn.connect_clicked(move |_| {
            if let Some(f) = cb.borrow().as_ref() {
                f(TooltipRequest::Hide {
                    target: None,
                    immediate: true,
                });
            }
        });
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
