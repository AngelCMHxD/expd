use expressive_core::config::MotionConfig;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

/// Visual emphasis tone for a context menu action row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum MenuItemTone {
    Normal,
    Accent,
    Danger,
    DangerOutlined,
}

/// Optional leading icon for a context menu row.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum MenuIcon {
    None,
    Glyph(String),
    IconName(String),
}

/// A single entry in a reusable M3 Expressive context menu.
#[derive(Clone)]
pub enum ContextMenuItem {
    Separator,
    Action {
        label: String,
        icon: MenuIcon,
        enabled: bool,
        checked: bool,
        trailing_check: bool,
        tone: MenuItemTone,
        submenu: Vec<ContextMenuItem>,
        on_activate: Option<Rc<dyn Fn()>>,
    },
}

/// Anchor strategy controlling screen placement, clamping, and spring transform origin.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub enum ContextMenuAnchor {
    /// Anchored beneath the top bar centered at `x` (origin = Top).
    TopCenter { x: f64, top_margin: f64 },
    /// Anchored above the bottom edge / dock centered at `x` (origin = Bottom).
    BottomCenter { x: f64, bottom_margin: f64 },
    /// Anchored at cursor `(x, y)` with automatic flip to stay on-screen.
    AtCursor { x: f64, y: f64 },
}

/// Full specification passed to `ContextMenuWindow::open(...)`.
pub struct ContextMenuSpec {
    /// Optional caller-defined key (e.g. tray item key / app id). Re-opening the same key
    /// while open toggles the menu closed; opening a different key morphs smoothly to it.
    pub source_key: Option<String>,
    pub width: f64,
    pub row_height: i32,
    pub anchor: ContextMenuAnchor,
    pub items: Vec<ContextMenuItem>,
}

#[derive(Debug, Clone, Copy)]
struct Spring {
    val: f64,
    vel: f64,
    target: f64,
}

impl Spring {
    fn new(v: f64) -> Self {
        Self {
            val: v,
            vel: 0.0,
            target: v,
        }
    }

    fn snap(&mut self, v: f64) {
        self.val = v;
        self.vel = 0.0;
        self.target = v;
    }

    fn step(&mut self, dt: f64, stiffness: f64, damping_ratio: f64, eps: f64) -> bool {
        let diff = self.target - self.val;
        if diff.abs() < eps && self.vel.abs() < eps * 3.0 {
            self.val = self.target;
            self.vel = 0.0;
            return false;
        }
        let damping = 2.0 * damping_ratio * stiffness.sqrt();
        let steps = ((dt / 0.004).ceil() as usize).clamp(1, 8);
        let h = dt / steps as f64;
        for _ in 0..steps {
            let acc = stiffness * (self.target - self.val) - damping * self.vel;
            self.vel += acc * h;
            self.val += self.vel * h;
        }
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuPhase {
    Closed,
    Open,
    Closing,
}

#[derive(Clone, Copy)]
enum Origin {
    TopCenter,
    BottomCenter,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

struct MenuAnimState {
    phase: MenuPhase,
    open_elapsed: f64,
    close_elapsed: f64,

    // Card pop-in/out & dynamic geometry springs (for submenu navigation & menu-to-menu morphs)
    scale: Spring,
    ty: Spring,
    card_x: Spring,
    card_y: Spring,
    card_w: Spring,
    card_h: Spring,
    anchor: ContextMenuAnchor,
    origin: Origin,
    row_height: i32,
    max_height: f64,
    source_key: Option<String>,

    // Submenu horizontal slide + fade (`±22px -> 0` 190ms OutCubic, opacity 150ms OutQuad)
    sub_anim_active: bool,
    sub_elapsed: f64,
    sub_dir: f64,

    // Navigation stack (index 0 = root menu, subsequent entries = pushed submenus)
    stack: Vec<Vec<ContextMenuItem>>,

    motion: MotionConfig,
    last_us: Option<i64>,
    tick_running: bool,
}

/// Shared reusable M3 Expressive right-click context menu overlay.
///
/// Designed to be reused across System Tray (`DBusMenu`), BottomDock, Launcher, Desktop icons,
/// and TopBar menus—supporting top/bottom/cursor anchoring, spring pop-in/pop-out, nested
/// submenus with directional horizontal slide + height morphing, icons/checkmarks, separators,
/// and semantic tones (Normal, Accent, Danger, DangerOutlined).
pub struct ContextMenuWindow {
    pub window: gtk4::Window,
    fixed: gtk4::Fixed,
    card: gtk4::Box,
    scroll: gtk4::ScrolledWindow,
    content_fixed: gtk4::Fixed,
    items_box: gtk4::Box,
    st: Rc<RefCell<MenuAnimState>>,
}

impl ContextMenuWindow {
    pub fn new(app: &adw::Application, motion: MotionConfig, side_by_side_bottom: bool) -> Rc<Self> {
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
        if side_by_side_bottom {
            window.set_margin(Edge::Bottom, 34);
        } else {
            window.set_margin(Edge::Top, 34);
        }
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::OnDemand);

        // Fullscreen Fixed wrapped in isolating ScrolledWindow so transformed card never shifts surface
        let fixed = gtk4::Fixed::new();
        fixed.set_hexpand(true);
        fixed.set_vexpand(true);

        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .css_classes(["ctx-menu-card"])
            .overflow(gtk4::Overflow::Hidden)
            .opacity(0.0)
            .build();

        let items_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .build();

        // Isolate submenu horizontal slide inside a Fixed + External-policy ScrolledWindow
        let content_fixed = gtk4::Fixed::new();
        content_fixed.put(&items_box, 0.0, 0.0);

        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .hexpand(true)
            .vexpand(true)
            .child(&content_fixed)
            .build();

        card.append(&scroll);
        fixed.put(&card, 0.0, 0.0);

        let root_clip = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .hexpand(true)
            .vexpand(true)
            .child(&fixed)
            .build();
        window.set_child(Some(&root_clip));

        let st = Rc::new(RefCell::new(MenuAnimState {
            phase: MenuPhase::Closed,
            open_elapsed: 0.0,
            close_elapsed: 0.0,
            scale: Spring::new(0.88),
            ty: Spring::new(-8.0),
            card_x: Spring::new(10.0),
            card_y: Spring::new(6.0),
            card_w: Spring::new(224.0),
            card_h: Spring::new(48.0),
            anchor: ContextMenuAnchor::TopCenter {
                x: 200.0,
                top_margin: 6.0,
            },
            origin: Origin::TopCenter,
            row_height: 34,
            max_height: 600.0,
            source_key: None,
            sub_anim_active: false,
            sub_elapsed: 0.0,
            sub_dir: 1.0,
            stack: Vec::new(),
            motion,
            last_us: None,
            tick_running: false,
        }));

        let this = Rc::new(Self {
            window,
            fixed,
            card,
            scroll,
            content_fixed,
            items_box,
            st,
        });

        // Click outside (left OR right click) closes smoothly
        for btn_num in [1u32, 3u32] {
            let t = Rc::clone(&this);
            let click = gtk4::GestureClick::builder().button(btn_num).build();
            click.connect_pressed(move |_, _, x, y| {
                let inside = {
                    let s = t.st.borrow();
                    x >= s.card_x.val
                        && x <= s.card_x.val + s.card_w.val
                        && y >= s.card_y.val
                        && y <= s.card_y.val + s.card_h.val
                };
                if !inside {
                    t.close();
                }
            });
            this.fixed.add_controller(click);
        }

        // Escape pops submenu first, or closes menu on root level
        {
            let t = Rc::clone(&this);
            let keys = gtk4::EventControllerKey::new();
            keys.connect_key_pressed(move |_, k, _, _| {
                if k == gtk4::gdk::Key::Escape {
                    let has_sub = t.st.borrow().stack.len() > 1;
                    if has_sub {
                        t.pop_submenu();
                    } else {
                        t.close();
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            this.window.add_controller(keys);
        }

        this
    }

    pub fn open(self: &Rc<Self>, spec: ContextMenuSpec) {
        if spec.items.is_empty() {
            return;
        }

        // Toggle closed if re-clicking the exact same source while already open
        {
            let s = self.st.borrow();
            if s.phase == MenuPhase::Open
                && self.window.is_visible()
                && spec.source_key.is_some()
                && s.source_key == spec.source_key
            {
                drop(s);
                self.close();
                return;
            }
        }

        let (mon_w, mon_h) = self.monitor_size();
        let avail_h = (mon_h - 34.0).max(200.0);
        let max_h = (avail_h - 24.0).max(120.0);
        let width = spec.width.max(140.0);
        let row_h = spec.row_height.max(28);
        let target_h = estimate_menu_height(&spec.items, false, row_h).min(max_h);

        let (x, y, origin, start_ty) =
            compute_placement(spec.anchor, width, target_h, mon_w, avail_h);

        let (is_morph, morph_dir) = {
            let mut s = self.st.borrow_mut();
            let is_morph = s.phase == MenuPhase::Open && self.window.is_visible();
            let dir = if x >= s.card_x.val { 1.0 } else { -1.0 };

            s.stack.clear();
            s.stack.push(spec.items);
            s.source_key = spec.source_key;
            s.row_height = row_h;
            s.max_height = max_h;
            s.anchor = spec.anchor;
            s.origin = origin;
            s.close_elapsed = 0.0;
            s.phase = MenuPhase::Open;

            if is_morph {
                // Seamlessly spring-morph the existing card onto the newly right-clicked item
                s.card_x.target = x;
                s.card_y.target = y;
                s.card_w.target = width;
                s.card_h.target = target_h;
                s.scale.target = 1.0;
                s.ty.target = 0.0;
                s.open_elapsed = 1.0; // Stay fully opaque
                s.sub_dir = dir;
                s.sub_anim_active = true;
                s.sub_elapsed = 0.0;
            } else {
                s.card_x.snap(x);
                s.card_y.snap(y);
                s.card_w.snap(width);
                s.card_h.snap(target_h);
                s.scale.snap(0.88);
                s.scale.target = 1.0;
                s.ty.snap(start_ty);
                s.ty.target = 0.0;
                s.open_elapsed = 0.0;
                s.sub_anim_active = false;
            }
            (is_morph, dir)
        };

        self.items_box
            .set_width_request((width - 14.0).max(100.0) as i32);
        self.render_current_level();

        if is_morph {
            self.apply_sub_transform(morph_dir * 22.0, 0.0);
        } else {
            self.apply_sub_transform(0.0, 1.0);
            self.apply_card_geometry(x, y, width, target_h, 0.88, start_ty, 0.0);
            self.window.present();
        }
        self.ensure_tick();
    }

    pub fn close(self: &Rc<Self>) {
        let should_anim = {
            let mut s = self.st.borrow_mut();
            if s.phase == MenuPhase::Closed || s.phase == MenuPhase::Closing {
                false
            } else {
                s.phase = MenuPhase::Closing;
                s.close_elapsed = 0.0;
                true
            }
        };
        if should_anim {
            self.ensure_tick();
        }
    }

    fn push_submenu(self: &Rc<Self>, children: Vec<ContextMenuItem>) {
        if children.is_empty() {
            return;
        }
        let (mon_w, mon_h) = self.monitor_size();
        let avail_h = (mon_h - 34.0).max(200.0);
        {
            let mut s = self.st.borrow_mut();
            s.stack.push(children);
            let target_h =
                estimate_menu_height(s.stack.last().unwrap(), s.stack.len() > 1, s.row_height)
                    .min(s.max_height);
            s.card_h.target = target_h;
            let (x, y, origin, _) =
                compute_placement(s.anchor, s.card_w.target, target_h, mon_w, avail_h);
            s.card_x.target = x;
            s.card_y.target = y;
            s.origin = origin;
            s.sub_dir = 1.0;
            s.sub_anim_active = true;
            s.sub_elapsed = 0.0;
        }
        self.render_current_level();
        self.apply_sub_transform(22.0, 0.0);
        self.ensure_tick();
    }

    fn pop_submenu(self: &Rc<Self>) {
        let (mon_w, mon_h) = self.monitor_size();
        let avail_h = (mon_h - 34.0).max(200.0);
        let popped = {
            let mut s = self.st.borrow_mut();
            if s.stack.len() <= 1 {
                false
            } else {
                s.stack.pop();
                let target_h = estimate_menu_height(
                    s.stack.last().unwrap(),
                    s.stack.len() > 1,
                    s.row_height,
                )
                .min(s.max_height);
                s.card_h.target = target_h;
                let (x, y, origin, _) =
                    compute_placement(s.anchor, s.card_w.target, target_h, mon_w, avail_h);
                s.card_x.target = x;
                s.card_y.target = y;
                s.origin = origin;
                s.sub_dir = -1.0;
                s.sub_anim_active = true;
                s.sub_elapsed = 0.0;
                true
            }
        };
        if popped {
            self.render_current_level();
            self.apply_sub_transform(-22.0, 0.0);
            self.ensure_tick();
        }
    }

    fn render_current_level(self: &Rc<Self>) {
        while let Some(ch) = self.items_box.first_child() {
            self.items_box.remove(&ch);
        }

        let (entries, depth, row_h, card_w, max_h) = {
            let s = self.st.borrow();
            let Some(top) = s.stack.last() else {
                return;
            };
            (
                top.clone(),
                s.stack.len(),
                s.row_height,
                s.card_w.target,
                s.max_height,
            )
        };

        let inner_w = (card_w - 14.0).max(100.0) as i32;
        self.items_box.set_width_request(inner_w);

        let est_h = estimate_menu_height(&entries, depth > 1, row_h);
        if est_h > max_h {
            self.scroll
                .set_vscrollbar_policy(gtk4::PolicyType::Automatic);
        } else {
            self.scroll.set_vscrollbar_policy(gtk4::PolicyType::Never);
        }

        // Back button when inside a submenu (matches `TrayContextMenu.qml` L178)
        if depth > 1 {
            let row = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(8)
                .css_classes(["ctx-menu-row", "ctx-menu-back"])
                .height_request(row_h)
                .build();
            row.set_cursor_from_name(Some("pointer"));

            let arrow = gtk4::Label::builder()
                .label("󰁍")
                .css_classes(["mono", "ctx-menu-back-glyph"])
                .build();
            let lbl = gtk4::Label::builder()
                .label("Back")
                .css_classes(["ctx-menu-back-label"])
                .xalign(0.0)
                .hexpand(true)
                .build();
            row.append(&arrow);
            row.append(&lbl);

            let t = Rc::clone(self);
            let click = gtk4::GestureClick::builder().button(1).build();
            click.connect_released(move |_, _, _, _| t.pop_submenu());
            row.add_controller(click);
            self.items_box.append(&row);
        }

        for entry in entries {
            match entry {
                ContextMenuItem::Separator => {
                    let sep_wrap = gtk4::Box::builder()
                        .orientation(gtk4::Orientation::Vertical)
                        .height_request(9)
                        .valign(gtk4::Align::Center)
                        .build();
                    let line = gtk4::Box::builder()
                        .css_classes(["ctx-menu-sep"])
                        .height_request(1)
                        .margin_start(10)
                        .margin_end(10)
                        .margin_top(4)
                        .margin_bottom(4)
                        .build();
                    sep_wrap.append(&line);
                    self.items_box.append(&sep_wrap);
                }
                ContextMenuItem::Action {
                    label,
                    icon,
                    enabled,
                    checked,
                    trailing_check,
                    tone,
                    submenu,
                    on_activate,
                } => {
                    let mut classes = vec!["ctx-menu-row"];
                    if !enabled {
                        classes.push("disabled");
                    }
                    match tone {
                        MenuItemTone::Normal => {}
                        MenuItemTone::Accent => classes.push("accent"),
                        MenuItemTone::Danger => classes.push("danger"),
                        MenuItemTone::DangerOutlined => classes.push("danger-outlined"),
                    }

                    let row = gtk4::Box::builder()
                        .orientation(gtk4::Orientation::Horizontal)
                        .spacing(8)
                        .css_classes(classes)
                        .height_request(row_h)
                        .sensitive(enabled)
                        .build();
                    if enabled {
                        row.set_cursor_from_name(Some("pointer"));
                    }

                    // Leading 16x16 slot: checked checkmark OR glyph OR FreeDesktop icon
                    let has_leading_check = checked && !trailing_check;
                    let has_icon = !matches!(icon, MenuIcon::None);
                    if has_leading_check || has_icon {
                        if has_leading_check {
                            let chk = gtk4::Label::builder()
                                .label("󰄬")
                                .css_classes(["mono", "ctx-menu-check"])
                                .width_request(16)
                                .halign(gtk4::Align::Center)
                                .build();
                            row.append(&chk);
                        } else {
                            match &icon {
                                MenuIcon::Glyph(g) => {
                                    let gl = gtk4::Label::builder()
                                        .label(g)
                                        .css_classes(["mono", "ctx-menu-icon"])
                                        .width_request(16)
                                        .halign(gtk4::Align::Center)
                                        .build();
                                    row.append(&gl);
                                }
                                MenuIcon::IconName(name) => {
                                    let img = gtk4::Image::builder()
                                        .pixel_size(14)
                                        .width_request(16)
                                        .height_request(16)
                                        .build();
                                    if name.starts_with('/') {
                                        img.set_from_file(Some(name));
                                    } else {
                                        img.set_icon_name(Some(name));
                                    }
                                    row.append(&img);
                                }
                                MenuIcon::None => {}
                            }
                        }
                    }

                    let lbl = gtk4::Label::builder()
                        .label(&label)
                        .css_classes(["ctx-menu-label"])
                        .xalign(0.0)
                        .ellipsize(gtk4::pango::EllipsizeMode::End)
                        .hexpand(true)
                        .build();
                    row.append(&lbl);

                    if !submenu.is_empty() {
                        let chev = gtk4::Label::builder()
                            .label("󰅂")
                            .css_classes(["mono", "ctx-menu-chevron"])
                            .build();
                        row.append(&chev);
                    } else if trailing_check && checked {
                        let chk = gtk4::Label::builder()
                            .label("󰄬")
                            .css_classes(["mono", "ctx-menu-check"])
                            .build();
                        row.append(&chk);
                    }

                    if enabled {
                        let t = Rc::clone(self);
                        let click = gtk4::GestureClick::builder().button(1).build();
                        if !submenu.is_empty() {
                            click.connect_released(move |_, _, _, _| {
                                t.push_submenu(submenu.clone());
                            });
                        } else {
                            click.connect_released(move |_, _, _, _| {
                                if let Some(cb) = &on_activate {
                                    cb();
                                }
                                t.close();
                            });
                        }
                        row.add_controller(click);
                    }

                    self.items_box.append(&row);
                }
            }
        }
    }

    fn apply_sub_transform(&self, tx: f64, opacity: f64) {
        let xf = gtk4::gsk::Transform::new()
            .translate(&gtk4::graphene::Point::new(tx as f32, 0.0));
        self.content_fixed
            .set_child_transform(&self.items_box, Some(&xf));
        self.items_box.set_opacity(opacity.clamp(0.0, 1.0));
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_card_geometry(
        &self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        scale: f64,
        ty: f64,
        opacity: f64,
    ) {
        self.card
            .set_size_request(w.round().max(120.0) as i32, h.round().max(32.0) as i32);

        let sc = crate::cairo_helpers::quantize_gpu_scale(scale, 0.75, 1.10);
        let wf = w as f32;
        let hf = h as f32;
        let (ox, oy) = match self.st.borrow().origin {
            Origin::TopCenter => (wf * 0.5, 0.0),
            Origin::BottomCenter => (wf * 0.5, hf),
            Origin::TopLeft => (0.0, 0.0),
            Origin::TopRight => (wf, 0.0),
            Origin::BottomLeft => (0.0, hf),
            Origin::BottomRight => (wf, hf),
        };

        let xf = gtk4::gsk::Transform::new()
            .translate(&gtk4::graphene::Point::new(
                x as f32 + ox,
                y as f32 + oy + ty as f32,
            ))
            .scale(sc, sc)
            .translate(&gtk4::graphene::Point::new(-ox, -oy));

        self.fixed.set_child_transform(&self.card, Some(&xf));
        self.card.set_opacity(opacity.clamp(0.0, 1.0));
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

    fn ensure_tick(self: &Rc<Self>) {
        {
            let mut s = self.st.borrow_mut();
            if s.tick_running {
                return;
            }
            s.tick_running = true;
            s.last_us = None;
        }
        let t = Rc::clone(self);
        self.fixed.add_tick_callback(move |_, clock| {
            let now_us = clock.frame_time();
            let mut hide_now = false;
            let mut sub_xf: Option<(f64, f64)> = None;
            let (x, y, w, h, sc, ty, op, keep_going) = {
                let mut s = t.st.borrow_mut();
                let dt = match s.last_us {
                    Some(prev) => ((now_us - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                s.last_us = Some(now_us);

                let morph_k = s.motion.morph_stiffness;
                let morph_d = s.motion.morph_damping_ratio;
                let pop_d = s.motion.pop_damping_ratio;

                let x_moving = s.card_x.step(dt, morph_k, morph_d, 0.25);
                let y_moving = s.card_y.step(dt, morph_k, morph_d, 0.25);
                let w_moving = s.card_w.step(dt, morph_k, morph_d, 0.25);
                let h_moving = s.card_h.step(dt, morph_k, morph_d, 0.25);
                let geom_moving = x_moving || y_moving || w_moving || h_moving;

                // Submenu / morph-switch horizontal slide (`190ms OutCubic`, opacity `150ms OutQuad`)
                let mut sub_moving = false;
                if s.sub_anim_active {
                    s.sub_elapsed += dt;
                    let px = (s.sub_elapsed / 0.19).clamp(0.0, 1.0);
                    let po = (s.sub_elapsed / 0.15).clamp(0.0, 1.0);
                    let ease_x = 1.0 - (1.0 - px).powi(3);
                    let ease_o = 1.0 - (1.0 - po).powi(2);
                    sub_xf = Some((s.sub_dir * 22.0 * (1.0 - ease_x), ease_o));
                    if s.sub_elapsed >= 0.19 {
                        s.sub_anim_active = false;
                        sub_xf = Some((0.0, 1.0));
                    } else {
                        sub_moving = true;
                    }
                }

                // Keep bottom edge locked tightly to dock/bottom bar during height morphs
                let cur_x = s.card_x.val;
                let cur_w = s.card_w.val;
                let cur_h = s.card_h.val;
                let cur_y = match s.anchor {
                    ContextMenuAnchor::BottomCenter { bottom_margin, .. } => {
                        let (_, mon_h) = t.monitor_size();
                        let avail_h = (mon_h - 34.0).max(200.0);
                        let by = (avail_h - cur_h - bottom_margin).max(10.0);
                        s.card_y.snap(by);
                        by
                    }
                    _ => s.card_y.val,
                };

                match s.phase {
                    MenuPhase::Closed => {
                        s.tick_running = false;
                        (cur_x, cur_y, cur_w, cur_h, 0.88, -8.0, 0.0, false)
                    }
                    MenuPhase::Open => {
                        s.open_elapsed += dt;
                        let po = (s.open_elapsed / 0.045).clamp(0.0, 1.0);
                        let op = 1.0 - (1.0 - po) * (1.0 - po); // 45ms OutQuad
                        let sc_m = s.scale.step(dt, morph_k, pop_d, 0.0004);
                        let ty_m = s.ty.step(dt, morph_k, pop_d, 0.02);
                        let moving = sc_m || ty_m || geom_moving || sub_moving || po < 1.0;
                        if !moving {
                            s.tick_running = false;
                        }
                        (cur_x, cur_y, cur_w, cur_h, s.scale.val, s.ty.val, op, moving)
                    }
                    MenuPhase::Closing => {
                        s.close_elapsed += dt;
                        let pt = (s.close_elapsed / 0.11).clamp(0.0, 1.0);
                        let po = (s.close_elapsed / 0.10).clamp(0.0, 1.0);
                        let ease_in = pt * pt * pt; // 110ms InCubic
                        let ease_op = 1.0 - (1.0 - po) * (1.0 - po); // 100ms OutQuad
                        let end_ty = match s.origin {
                            Origin::BottomCenter | Origin::BottomLeft | Origin::BottomRight => 8.0,
                            _ => -8.0,
                        };
                        let sc = 1.0 + (0.88 - 1.0) * ease_in;
                        let ty = end_ty * ease_in;
                        let op = (1.0 - ease_op).clamp(0.0, 1.0);
                        if s.close_elapsed >= 0.11 {
                            s.phase = MenuPhase::Closed;
                            s.tick_running = false;
                            s.stack.clear();
                            s.source_key = None;
                            hide_now = true;
                            (cur_x, cur_y, cur_w, cur_h, 0.88, end_ty, 0.0, false)
                        } else {
                            (cur_x, cur_y, cur_w, cur_h, sc, ty, op, true)
                        }
                    }
                }
            };

            if let Some((sx, so)) = sub_xf {
                t.apply_sub_transform(sx, so);
            }
            t.apply_card_geometry(x, y, w, h, sc, ty, op);
            if hide_now {
                t.window.set_visible(false);
            }

            if keep_going {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }
}

fn estimate_menu_height(items: &[ContextMenuItem], has_back: bool, row_h: i32) -> f64 {
    let mut count = 0usize;
    let mut total = 14.0; // 6px top + 6px bottom padding + 2px border
    if has_back {
        total += row_h as f64;
        count += 1;
    }
    for it in items {
        if count > 0 {
            total += 2.0; // row spacing
        }
        match it {
            ContextMenuItem::Separator => total += 9.0,
            ContextMenuItem::Action { .. } => total += row_h as f64,
        }
        count += 1;
    }
    total
}

fn compute_placement(
    anchor: ContextMenuAnchor,
    width: f64,
    height: f64,
    mon_w: f64,
    avail_h: f64,
) -> (f64, f64, Origin, f64) {
    match anchor {
        ContextMenuAnchor::TopCenter { x, top_margin } => {
            let cx = (x - width * 0.5).clamp(10.0, (mon_w - width - 10.0).max(10.0));
            let cy = top_margin.clamp(4.0, (avail_h - height - 10.0).max(4.0));
            (cx, cy, Origin::TopCenter, -8.0)
        }
        ContextMenuAnchor::BottomCenter { x, bottom_margin } => {
            let cx = (x - width * 0.5).clamp(10.0, (mon_w - width - 10.0).max(10.0));
            let cy = (avail_h - height - bottom_margin).max(10.0);
            (cx, cy, Origin::BottomCenter, 8.0)
        }
        ContextMenuAnchor::AtCursor { x, y } => {
            let open_left = (x + width + 10.0) > mon_w;
            let open_up = (y + height + 10.0) > avail_h;
            let cx = if open_left {
                (x - width).max(10.0)
            } else {
                x.min((mon_w - width - 10.0).max(10.0))
            };
            let cy = if open_up {
                (y - height).max(10.0)
            } else {
                y.min((avail_h - height - 10.0).max(10.0))
            };
            let origin = match (open_left, open_up) {
                (true, true) => Origin::BottomRight,
                (true, false) => Origin::TopRight,
                (false, true) => Origin::BottomLeft,
                (false, false) => Origin::TopLeft,
            };
            let start_ty = if open_up { 8.0 } else { -8.0 };
            (cx, cy, origin, start_ty)
        }
    }
}
