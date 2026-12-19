use crate::cairo_helpers;
use crate::context_menu::{
    ContextMenuAnchor, ContextMenuItem, ContextMenuSpec, ContextMenuWindow, MenuIcon, MenuItemTone,
};
use crate::icons::{self, VectorIcon};
use crate::thumb_cache;
use expressive_core::config::{MotionConfig, ShellConfig};
use expressive_core::desktop::{self, AppCatalog};
use expressive_core::theme::Rgb;
use expressive_core::umbriel::{self, UmbrielState, WindowInfo};
use gtk4::cairo;
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const DOCK_POPUP_H: i32 = 74;
const DOCK_FIXED_H: i32 = 54;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockMode {
    Popup,
    Always,
    Off,
}

impl DockMode {
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "always" | "fixed" => Self::Always,
            "off" | "hidden" => Self::Off,
            _ => Self::Popup,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Popup => "popup",
            Self::Always => "always",
            Self::Off => "off",
        }
    }
}

#[derive(Clone, Copy)]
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

    fn step(&mut self, dt: f64, k: f64, zeta: f64, eps: f64) -> bool {
        let diff = self.target - self.val;
        if diff.abs() < eps && self.vel.abs() < eps * 3.0 {
            self.val = self.target;
            self.vel = 0.0;
            return false;
        }
        let d = 2.0 * zeta * k.sqrt();
        let steps = ((dt / 0.004).ceil() as usize).clamp(1, 8);
        let h = dt / steps as f64;
        for _ in 0..steps {
            let acc = k * (self.target - self.val) - d * self.vel;
            self.vel += acc * h;
            self.val += self.vel * h;
        }
        true
    }
}

struct DockAnimState {
    mode: DockMode,
    hovered: bool,
    bottom_overlay_open: bool,
    top_shade_suppressed: bool,
    fullscreen: bool,
    revealed: bool,
    hide_timer: Option<glib::SourceId>,
    ty: Spring,
    scale: Spring,
    last_frame_us: Option<i64>,
    tick_running: bool,
    motion: MotionConfig,
}

/// M3 Expressive Bottom Dock (`expressive-dock`):
/// - Supports `popup` (floating 27px-radius M3E pill with bottom-edge hover reveal & dynamic input region),
///   `always` (full-width 54px bar with `exclusive_zone`), and `off`.
/// - Accent pill Launcher button + Pinned apps + Unpinned running apps from `UmbrielState`.
/// - Multi-window count badges, 1–3 active/running indicator pills, shared right-click `ContextMenuWindow`,
///   and native GTK4 Wayland Drag-and-Drop (`DragSource` / `DropTarget`) for pinning & reordering!
pub struct BottomDockWindow {
    pub window: gtk4::Window,
    surface_card: gtk4::Box,
    pinned_box: gtk4::Box,
    unpinned_divider: gtk4::Box,
    unpinned_box: gtk4::Box,
    drop_indicator: gtk4::Box,

    cfg: Rc<RefCell<ShellConfig>>,
    catalog: Rc<AppCatalog>,
    ctx_menu: Rc<ContextMenuWindow>,
    rt: tokio::runtime::Handle,
    side_by_side_bottom: bool,

    umbriel_state: RefCell<UmbrielState>,
    unpinned_order: RefCell<Vec<String>>,
    last_cycled: RefCell<HashMap<String, String>>,
    pinned_widgets: RefCell<Vec<(String, gtk4::Widget)>>,
    st: Rc<RefCell<DockAnimState>>,
    last_input_rect: Cell<Option<(i32, i32, i32, i32)>>,
    on_mode_change: RefCell<Option<Box<dyn Fn(DockMode)>>>,
}

impl BottomDockWindow {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app: &adw::Application,
        motion: MotionConfig,
        cfg: Rc<RefCell<ShellConfig>>,
        catalog: Rc<AppCatalog>,
        ctx_menu: Rc<ContextMenuWindow>,
        rt: tokio::runtime::Handle,
        side_by_side_bottom: bool,
        on_toggle_launcher: impl Fn() + 'static,
    ) -> Rc<Self> {
        let initial_mode = DockMode::from_str(&cfg.borrow().dock.mode);
        let init_h = if initial_mode == DockMode::Popup {
            DOCK_POPUP_H
        } else {
            DOCK_FIXED_H
        };

        let window = gtk4::Window::builder()
            .application(app)
            .decorated(false)
            .default_height(init_h)
            .build();

        window.init_layer_shell();
        window.set_namespace(Some("expressive-dock"));
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Bottom, true);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        window.set_margin(Edge::Bottom, if side_by_side_bottom { 34 } else { 0 });
        window.set_exclusive_zone(if !side_by_side_bottom && initial_mode == DockMode::Always {
            DOCK_FIXED_H
        } else {
            -1
        });
        window.set_keyboard_mode(KeyboardMode::None);

        let root_clip = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .hexpand(true)
            .vexpand(true)
            .build();

        // Full-width vertical container so `surface_card` centers cleanly in Popup mode
        // (`halign = Center`) and spans full width in Always mode (`halign = Fill`).
        let holder = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .hexpand(true)
            .vexpand(true)
            .halign(gtk4::Align::Fill)
            .valign(gtk4::Align::Fill)
            .overflow(gtk4::Overflow::Hidden)
            .build();

        let surface_card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .css_classes(if initial_mode == DockMode::Popup {
                vec!["dock-surface", "popup"]
            } else {
                vec!["dock-surface", "fixed"]
            })
            .halign(if initial_mode == DockMode::Popup {
                gtk4::Align::Center
            } else {
                gtk4::Align::Fill
            })
            .hexpand(true)
            .valign(gtk4::Align::Start)
            .margin_top(if initial_mode == DockMode::Popup { 10 } else { 0 })
            .build();
        surface_card.set_size_request(-1, 54);

        let dock_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .margin_start(14)
            .margin_end(14)
            .build();

        // 1. Accent Pill Launcher Button (46×34)
        let apps_ic = gtk4::DrawingArea::builder()
            .content_width(20)
            .content_height(20)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        apps_ic.set_draw_func(|w, cr, width, height| {
            let rgba = w.color();
            let fg = Rgb {
                r: rgba.red() as f64,
                g: rgba.green() as f64,
                b: rgba.blue() as f64,
            };
            icons::draw_icon(
                cr,
                &VectorIcon::Apps,
                width as f64 * 0.5,
                height as f64 * 0.5,
                16.0,
                fg,
                fg,
                rgba.alpha() as f64,
            );
        });
        let launcher_btn = gtk4::Button::builder()
            .css_classes(["dock-launcher-btn"])
            .child(&apps_ic)
            .valign(gtk4::Align::Center)
            .tooltip_text("Apps Launcher")
            .build();
        launcher_btn.set_size_request(46, 34);
        launcher_btn.set_cursor_from_name(Some("pointer"));
        launcher_btn.connect_clicked(move |_| on_toggle_launcher());

        let div1 = gtk4::Box::builder()
            .css_classes(["dock-divider"])
            .valign(gtk4::Align::Center)
            .build();
        div1.set_size_request(1, 22);

        let pinned_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .build();

        let unpinned_divider = gtk4::Box::builder()
            .css_classes(["dock-divider"])
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();
        unpinned_divider.set_size_request(1, 22);

        let unpinned_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .build();

        dock_row.append(&launcher_btn);
        dock_row.append(&div1);
        dock_row.append(&pinned_box);
        dock_row.append(&unpinned_divider);
        dock_row.append(&unpinned_box);

        // Wrap dock_row in an Overlay so the glowing M3 DND insertion indicator floats cleanly
        let surf_ov = gtk4::Overlay::new();
        surf_ov.set_hexpand(true);
        surf_ov.set_child(Some(&dock_row));

        let drop_indicator = gtk4::Box::builder()
            .css_classes(["dock-drop-indicator"])
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();
        drop_indicator.set_size_request(4, 28);
        surf_ov.add_overlay(&drop_indicator);

        surface_card.append(&surf_ov);

        holder.append(&surface_card);
        root_clip.set_child(Some(&holder));

        window.set_child(Some(&root_clip));

        let start_revealed = initial_mode == DockMode::Always;
        let st = Rc::new(RefCell::new(DockAnimState {
            mode: initial_mode,
            hovered: false,
            bottom_overlay_open: false,
            top_shade_suppressed: false,
            fullscreen: false,
            revealed: start_revealed,
            hide_timer: None,
            ty: Spring::new(if start_revealed { 0.0 } else { 74.0 }),
            scale: Spring::new(if start_revealed { 1.0 } else { 0.84 }),
            last_frame_us: None,
            tick_running: false,
            motion,
        }));

        let this = Rc::new(Self {
            window,
            surface_card,
            pinned_box,
            unpinned_divider,
            unpinned_box,
            drop_indicator,
            cfg,
            catalog,
            ctx_menu,
            rt,
            side_by_side_bottom,
            umbriel_state: RefCell::new(UmbrielState::default()),
            unpinned_order: RefCell::new(Vec::new()),
            last_cycled: RefCell::new(HashMap::new()),
            pinned_widgets: RefCell::new(Vec::new()),
            st,
            last_input_rect: Cell::new(None),
            on_mode_change: RefCell::new(None),
        });

        // Hover auto-reveal / auto-hide in Popup mode
        {
            let hover = gtk4::EventControllerMotion::new();
            let weak_in = Rc::downgrade(&this);
            hover.connect_enter(move |_, _, _| {
                if let Some(d) = weak_in.upgrade() {
                    let mut s = d.st.borrow_mut();
                    if let Some(id) = s.hide_timer.take() {
                        id.remove();
                    }
                    s.hovered = true;
                    drop(s);
                    d.sync_reveal();
                }
            });
            let weak_out = Rc::downgrade(&this);
            hover.connect_leave(move |_| {
                if let Some(d) = weak_out.upgrade() {
                    let mut s = d.st.borrow_mut();
                    if let Some(id) = s.hide_timer.take() {
                        id.remove();
                    }
                    let w2 = Rc::downgrade(&d);
                    s.hide_timer = Some(glib::timeout_add_local_once(
                        std::time::Duration::from_millis(320),
                        move || {
                            if let Some(d) = w2.upgrade() {
                                {
                                    let mut s = d.st.borrow_mut();
                                    s.hide_timer = None;
                                    s.hovered = false;
                                }
                                d.sync_reveal();
                            }
                        },
                    ));
                }
            });
            this.window.add_controller(hover);
        }

        // Native Wayland DropTarget on dock surface for pinning from Launcher or reordering pinned apps
        {
            let drop_target = gtk4::DropTarget::new(
                glib::Type::STRING,
                gdk::DragAction::COPY | gdk::DragAction::MOVE | gdk::DragAction::LINK,
            );
            let weak_m = Rc::downgrade(&this);
            drop_target.connect_motion(move |_, x, _y| {
                if let Some(d) = weak_m.upgrade() {
                    let (_, ind_x) = d.compute_insert_slot(x);
                    d.drop_indicator.set_margin_start(ind_x.max(8.0) as i32);
                    d.drop_indicator.set_visible(true);
                    d.surface_card.add_css_class("drop-active");
                }
                gdk::DragAction::COPY
            });
            let weak_l = Rc::downgrade(&this);
            drop_target.connect_leave(move |_| {
                if let Some(d) = weak_l.upgrade() {
                    d.drop_indicator.set_visible(false);
                    d.surface_card.remove_css_class("drop-active");
                }
            });
            let weak_d = Rc::downgrade(&this);
            drop_target.connect_drop(move |_, val, x, _y| {
                let Some(d) = weak_d.upgrade() else {
                    return false;
                };
                d.drop_indicator.set_visible(false);
                d.surface_card.remove_css_class("drop-active");

                if let Ok(raw) = val.get::<String>() {
                    let trimmed = raw.trim();
                    if let Some(app_id) = trimmed.strip_prefix("expressive-app:") {
                        let (idx, _) = d.compute_insert_slot(x);
                        d.pin_app_at(app_id.trim(), idx);
                        return true;
                    }
                }
                false
            });
            this.surface_card.add_controller(drop_target);
        }

        // Connect `map` & surface `layout` BEFORE `apply_mode_visuals` presents the window,
        // so the Wayland input region is installed and committed after the compositor's configure.
        {
            let weak = Rc::downgrade(&this);
            this.window.connect_map(move |win| {
                if let Some(d) = weak.upgrade() {
                    if let Some(surf) = win.surface() {
                        let w_lay = Rc::downgrade(&d);
                        surf.connect_layout(move |_, _, _| {
                            let w_idle = w_lay.clone();
                            glib::idle_add_local_once(move || {
                                if let Some(d) = w_idle.upgrade() {
                                    d.update_input_region();
                                }
                            });
                        });
                    }
                    let w2 = Rc::downgrade(&d);
                    glib::idle_add_local_once(move || {
                        if let Some(d) = w2.upgrade() {
                            d.update_input_region();
                        }
                    });
                }
            });
        }

        this.rebuild_items();
        this.apply_mode_visuals(initial_mode);
        this
    }

    pub fn set_on_mode_change(&self, cb: impl Fn(DockMode) + 'static) {
        *self.on_mode_change.borrow_mut() = Some(Box::new(cb));
    }

    pub fn mode(&self) -> DockMode {
        self.st.borrow().mode
    }

    pub fn bottom_clearance(&self) -> f64 {
        let base = if self.side_by_side_bottom { 42.0 } else { 0.0 };
        match self.st.borrow().mode {
            DockMode::Off => base + 18.0,
            DockMode::Always => base + 66.0,
            DockMode::Popup => base + 82.0,
        }
    }

    pub fn set_mode(self: &Rc<Self>, mode: DockMode) {
        {
            let mut s = self.st.borrow_mut();
            s.mode = mode;
        }
        {
            let mut c = self.cfg.borrow_mut();
            c.dock.mode = mode.as_str().to_string();
            let _ = c.save();
        }
        self.apply_mode_visuals(mode);
        self.sync_reveal();
        if let Some(cb) = self.on_mode_change.borrow().as_ref() {
            cb(mode);
        }
    }

    pub fn cycle_mode(self: &Rc<Self>) -> DockMode {
        let next = match self.mode() {
            DockMode::Popup => DockMode::Always,
            DockMode::Always => DockMode::Off,
            DockMode::Off => DockMode::Popup,
        };
        self.set_mode(next);
        next
    }

    pub fn set_bottom_overlay_open(self: &Rc<Self>, open: bool) {
        self.st.borrow_mut().bottom_overlay_open = open;
        self.sync_reveal();
    }

    /// In `--side-by-side` mode, hide the popup dock while a bottom-anchored top shade is open
    /// so QuickSettings/Calendar/Media/Notifications never collide with the floating dock pill.
    pub fn set_top_shade_suppressed(self: &Rc<Self>, suppressed: bool) {
        if !self.side_by_side_bottom {
            return;
        }
        self.st.borrow_mut().top_shade_suppressed = suppressed;
        self.sync_reveal();
    }

    fn apply_mode_visuals(self: &Rc<Self>, mode: DockMode) {
        match mode {
            DockMode::Off => {
                self.window.set_exclusive_zone(-1);
                self.window.set_visible(false);
            }
            DockMode::Always => {
                self.window.set_default_height(DOCK_FIXED_H);
                self.window.set_exclusive_zone(if self.side_by_side_bottom {
                    -1
                } else {
                    DOCK_FIXED_H
                });
                self.surface_card.remove_css_class("popup");
                self.surface_card.add_css_class("fixed");
                self.surface_card.set_halign(gtk4::Align::Fill);
                let ty = self.st.borrow().ty.val;
                self.surface_card.set_margin_top(ty.max(0.0).round() as i32);
                self.surface_card
                    .set_opacity((1.0 - (ty / 68.0)).clamp(0.0, 1.0));
                self.window.present();
                self.update_input_region();
            }
            DockMode::Popup => {
                self.window.set_default_height(DOCK_POPUP_H);
                self.window.set_exclusive_zone(-1);
                self.surface_card.remove_css_class("fixed");
                self.surface_card.add_css_class("popup");
                self.surface_card.set_halign(gtk4::Align::Center);
                let ty = self.st.borrow().ty.val;
                self.surface_card
                    .set_margin_top((10.0 + ty).max(0.0).round() as i32);
                self.surface_card
                    .set_opacity((1.0 - (ty / 68.0)).clamp(0.0, 1.0));
                self.window.present();
                self.update_input_region();
            }
        }
    }

    fn sync_reveal(self: &Rc<Self>) {
        let (mode, should_reveal) = {
            let mut s = self.st.borrow_mut();
            let rev = match s.mode {
                DockMode::Off => false,
                DockMode::Always => !s.fullscreen || s.bottom_overlay_open,
                DockMode::Popup => {
                    (!s.top_shade_suppressed && s.hovered && !s.fullscreen)
                        || s.bottom_overlay_open
                }
            };
            s.revealed = rev;
            s.ty.target = if rev {
                0.0
            } else if s.mode == DockMode::Popup {
                74.0
            } else {
                56.0
            };
            s.scale.target = if rev {
                1.0
            } else if s.mode == DockMode::Popup {
                0.84
            } else {
                1.0
            };
            (s.mode, rev)
        };

        if mode != DockMode::Off && !self.window.is_visible() {
            self.window.present();
        }
        let _ = should_reveal;
        self.update_input_region();
        self.ensure_tick();
    }

    fn monitor_width(&self) -> i32 {
        if let Some(display) = gdk::Display::default()
            && let Some(mon) = display
                .monitors()
                .item(0)
                .and_then(|o| o.downcast::<gdk::Monitor>().ok())
        {
            return mon.geometry().width().max(320);
        }
        1920
    }

    fn update_input_region(&self) {
        let Some(surface) = self.window.surface() else {
            return;
        };
        let (mode, revealed, fullscreen) = {
            let s = self.st.borrow();
            (s.mode, s.revealed, s.fullscreen)
        };
        if mode == DockMode::Always && !fullscreen {
            if self.last_input_rect.replace(Some((-1, -1, -1, -1))) != Some((-1, -1, -1, -1)) {
                surface.set_input_region(None);
                self.window.queue_draw();
            }
            return;
        }
        let win_w = if self.window.width() > 200 {
            self.window.width()
        } else {
            self.monitor_width()
        };
        let win_h = self.window.height().max(DOCK_POPUP_H);
        if mode == DockMode::Off || (fullscreen && !revealed) {
            if self.last_input_rect.replace(Some((0, 0, 0, 0))) != Some((0, 0, 0, 0)) {
                let empty = cairo::Region::create();
                surface.set_input_region(Some(&empty));
                self.window.queue_draw();
            }
            return;
        }
        let next_rect = if revealed {
            // Stationary centered footprint covering the floating pill cleanly
            let card_w = self.surface_card.width().max(260) + 20;
            let x = ((win_w - card_w) / 2).max(0);
            (x, 0, card_w.min(win_w), win_h)
        } else {
            // Bottom trigger strip so pointer reveals dock without blocking apps above
            let strip_h = if self.side_by_side_bottom { 10 } else { 6 };
            (0, (win_h - strip_h).max(0), win_w, strip_h)
        };
        if self.last_input_rect.replace(Some(next_rect)) != Some(next_rect) {
            let rect = cairo::RectangleInt::new(next_rect.0, next_rect.1, next_rect.2, next_rect.3);
            let reg = cairo::Region::create_rectangle(&rect);
            surface.set_input_region(Some(&reg));
            self.window.queue_draw();
        }
    }

    fn ensure_tick(self: &Rc<Self>) {
        {
            let mut s = self.st.borrow_mut();
            if s.tick_running {
                return;
            }
            s.tick_running = true;
            s.last_frame_us = None;
        }
        let weak = Rc::downgrade(self);
        self.surface_card.add_tick_callback(move |card, clock| {
            let Some(this) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let now_us = clock.frame_time();
            let (ty, sc, keep) = {
                let mut s = this.st.borrow_mut();
                let dt = match s.last_frame_us {
                    Some(prev) => ((now_us - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                s.last_frame_us = Some(now_us);
                let k = s.motion.pop_stiffness;
                let d = s.motion.pop_damping_ratio;
                let a = s.ty.step(dt, k, d, 0.15);
                let b = s.scale.step(dt, k, d, 0.002);
                let keep = a || b;
                if !keep {
                    s.tick_running = false;
                }
                (
                    s.ty.val,
                    cairo_helpers::quantize_gpu_scale(s.scale.val, 0.78, 1.08),
                    keep,
                )
            };

            let _ = (cairo_helpers::quantize_gpu_scale(sc as f64, 0.78, 1.08), card.width());
            card.set_margin_top(if this.mode() == DockMode::Popup {
                (10.0 + ty).max(0.0).round() as i32
            } else {
                ty.max(0.0).round() as i32
            });
            card.set_opacity((1.0 - (ty / 68.0)).clamp(0.0, 1.0));

            if keep {
                glib::ControlFlow::Continue
            } else {
                this.update_input_region();
                glib::ControlFlow::Break
            }
        });
    }

    pub fn update_umbriel(self: &Rc<Self>, state: &UmbrielState) {
        let has_fs = state.windows.iter().any(|w| w.fullscreen && w.visible);
        {
            let mut s = self.st.borrow_mut();
            s.fullscreen = has_fs;
        }
        // Track last active window per app_id for smooth cycling
        {
            let mut map = self.last_cycled.borrow_mut();
            for w in &state.windows {
                if w.active && !w.app_id.is_empty() && w.scratchpad.is_empty() {
                    map.insert(w.app_id.clone(), w.id.clone());
                }
            }
        }
        *self.umbriel_state.borrow_mut() = state.clone();
        self.sync_unpinned_order();
        self.rebuild_items();
        self.sync_reveal();
    }

    pub fn refresh_pins(self: &Rc<Self>) {
        self.sync_unpinned_order();
        self.rebuild_items();
        self.update_input_region();
    }

    fn sync_unpinned_order(&self) {
        let pinned: HashSet<String> = self
            .cfg
            .borrow()
            .dock
            .pinned_apps
            .iter()
            .map(|s| s.to_lowercase())
            .collect();
        let st = self.umbriel_state.borrow();
        let mut present: Vec<String> = Vec::new();
        for w in &st.windows {
            if !w.app_id.is_empty()
                && w.scratchpad.is_empty()
                && !pinned.contains(&w.app_id.to_lowercase())
                && !present.iter().any(|p| p.eq_ignore_ascii_case(&w.app_id))
            {
                present.push(w.app_id.clone());
            }
        }
        let mut order = self.unpinned_order.borrow_mut();
        order.retain(|id| present.iter().any(|p| p.eq_ignore_ascii_case(id)));
        for id in present {
            if !order.iter().any(|o| o.eq_ignore_ascii_case(&id)) {
                order.push(id);
            }
        }
    }

    fn app_windows(&self, app_id: &str) -> Vec<WindowInfo> {
        let st = self.umbriel_state.borrow();
        let mut wins: Vec<WindowInfo> = st
            .windows
            .iter()
            .filter(|w| w.scratchpad.is_empty() && w.app_id.eq_ignore_ascii_case(app_id))
            .cloned()
            .collect();
        wins.sort_by(|a, b| a.id.cmp(&b.id));
        wins
    }

    fn compute_insert_slot(&self, surface_x: f64) -> (usize, f64) {
        let widgets = self.pinned_widgets.borrow();
        if widgets.is_empty() {
            return (0, 68.0);
        }
        for (i, (_, w)) in widgets.iter().enumerate() {
            if let Some(bounds) = w.compute_bounds(&self.surface_card) {
                let cx = bounds.x() as f64 + bounds.width() as f64 * 0.5;
                if surface_x < cx {
                    return (i, (bounds.x() as f64 - 4.0).max(8.0));
                }
            }
        }
        if let Some((_, last)) = widgets.last()
            && let Some(bounds) = last.compute_bounds(&self.surface_card)
        {
            return (widgets.len(), bounds.x() as f64 + bounds.width() as f64 + 2.0);
        }
        (widgets.len(), surface_x)
    }

    fn pin_app_at(self: &Rc<Self>, app_id: &str, mut idx: usize) {
        if app_id.is_empty() {
            return;
        }
        {
            let mut c = self.cfg.borrow_mut();
            if let Some(old) = c
                .dock
                .pinned_apps
                .iter()
                .position(|p| p.eq_ignore_ascii_case(app_id))
            {
                c.dock.pinned_apps.remove(old);
                if old < idx {
                    idx = idx.saturating_sub(1);
                }
            }
            let target = idx.min(c.dock.pinned_apps.len());
            c.dock.pinned_apps.insert(target, app_id.to_string());
            let _ = c.save();
        }
        self.refresh_pins();
    }

    fn unpin_app(self: &Rc<Self>, app_id: &str) {
        {
            let mut c = self.cfg.borrow_mut();
            c.dock
                .pinned_apps
                .retain(|p| !p.eq_ignore_ascii_case(app_id));
            let _ = c.save();
        }
        self.refresh_pins();
    }

    fn rebuild_items(self: &Rc<Self>) {
        while let Some(ch) = self.pinned_box.first_child() {
            self.pinned_box.remove(&ch);
        }
        while let Some(ch) = self.unpinned_box.first_child() {
            self.unpinned_box.remove(&ch);
        }
        self.pinned_widgets.borrow_mut().clear();

        let pinned: Vec<String> = self.cfg.borrow().dock.pinned_apps.clone();
        for app_id in &pinned {
            let item = self.build_dock_item(app_id, true);
            self.pinned_box.append(&item);
            self.pinned_widgets
                .borrow_mut()
                .push((app_id.clone(), item.upcast()));
        }

        let unpinned = self.unpinned_order.borrow().clone();
        self.unpinned_divider.set_visible(!unpinned.is_empty());
        for app_id in &unpinned {
            let item = self.build_dock_item(app_id, false);
            self.unpinned_box.append(&item);
        }
    }

    fn build_dock_item(self: &Rc<Self>, app_id: &str, is_pinned: bool) -> gtk4::Box {
        let wins = self.app_windows(app_id);
        let win_count = wins.len();
        let focused = wins.iter().any(|w| w.active);

        let slot = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        slot.set_size_request(40, 42);

        let ov = gtk4::Overlay::new();
        ov.set_halign(gtk4::Align::Center);
        ov.set_valign(gtk4::Align::Center);

        let icon_w = self.make_dock_icon(app_id);
        let btn = gtk4::Button::builder()
            .css_classes(if focused {
                vec!["dock-app-btn", "focused"]
            } else {
                vec!["dock-app-btn"]
            })
            .child(&icon_w)
            .tooltip_text(self.display_name_for(app_id))
            .build();
        btn.set_size_request(34, 34);
        btn.set_cursor_from_name(Some("pointer"));
        ov.set_child(Some(&btn));

        // Multi-window count badge (top-right when > 1 window)
        if win_count > 1 {
            let txt = if win_count > 9 {
                "9+".to_string()
            } else {
                win_count.to_string()
            };
            let badge = gtk4::Label::builder()
                .label(&txt)
                .css_classes(if focused {
                    vec!["dock-count-badge", "focused"]
                } else {
                    vec!["dock-count-badge"]
                })
                .halign(gtk4::Align::End)
                .valign(gtk4::Align::Start)
                .build();
            ov.add_overlay(&badge);
        }

        // Running / focused indicator pills below icon
        let dots_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(2)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::End)
            .build();
        dots_row.set_size_request(-1, 4);

        let active_dot = wins
            .iter()
            .position(|w| w.active)
            .unwrap_or(0)
            .min(2);
        for i in 0..win_count.min(3) {
            let dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            let is_active = i == active_dot;
            let (dw, cls) = if win_count > 1 {
                if is_active {
                    (if focused { 12 } else { 8 }, "dock-dot-active")
                } else {
                    (4, "dock-dot-dim")
                }
            } else if focused {
                (16, "dock-dot-active")
            } else {
                (6, "dock-dot-dim")
            };
            dot.add_css_class("dock-dot");
            dot.add_css_class(cls);
            dot.set_size_request(dw, 3);
            dots_row.append(&dot);
        }

        slot.append(&ov);
        slot.append(&dots_row);

        // Left-click -> cycle/focus window if running, otherwise launch app!
        {
            let weak = Rc::downgrade(self);
            let id = app_id.to_string();
            btn.connect_clicked(move |_| {
                if let Some(d) = weak.upgrade() {
                    d.activate_app(&id);
                }
            });
        }

        // Right-click -> Shared Morphing ContextMenuWindow (`New Window`, `Pin/Unpin`, `Close`)
        {
            let weak = Rc::downgrade(self);
            let id = app_id.to_string();
            let btn_c = btn.clone();
            let rclick = gtk4::GestureClick::builder().button(3).build();
            rclick.connect_released(move |_, _, _, _| {
                let Some(d) = weak.upgrade() else { return };
                let wins = d.app_windows(&id);
                let mut items = Vec::new();
                items.push(ContextMenuItem::Action {
                    label: if wins.is_empty() {
                        "Launch".to_string()
                    } else {
                        "New Window".to_string()
                    },
                    icon: MenuIcon::Glyph("󰐊".to_string()),
                    enabled: true,
                    checked: false,
                    trailing_check: false,
                    tone: MenuItemTone::Normal,
                    submenu: Vec::new(),
                    on_activate: Some(Rc::new({
                        let w = Rc::downgrade(&d);
                        let aid = id.clone();
                        move || {
                            if let Some(d) = w.upgrade() {
                                d.launch_new_instance(&aid);
                            }
                        }
                    })),
                });
                items.push(ContextMenuItem::Action {
                    label: if is_pinned {
                        "Unpin from Dock".to_string()
                    } else {
                        "Pin to Dock".to_string()
                    },
                    icon: MenuIcon::Glyph(if is_pinned { "󰐄" } else { "󰐃" }.to_string()),
                    enabled: true,
                    checked: false,
                    trailing_check: false,
                    tone: MenuItemTone::Normal,
                    submenu: Vec::new(),
                    on_activate: Some(Rc::new({
                        let w = Rc::downgrade(&d);
                        let aid = id.clone();
                        move || {
                            if let Some(d) = w.upgrade() {
                                if is_pinned {
                                    d.unpin_app(&aid);
                                } else {
                                    let len = d.cfg.borrow().dock.pinned_apps.len();
                                    d.pin_app_at(&aid, len);
                                }
                            }
                        }
                    })),
                });
                if !wins.is_empty() {
                    items.push(ContextMenuItem::Separator);
                    let label = if wins.len() > 1 {
                        format!("Close All ({})", wins.len())
                    } else {
                        "Close".to_string()
                    };
                    let win_ids: Vec<String> = wins.into_iter().map(|w| w.id).collect();
                    let rt_c = d.rt.clone();
                    items.push(ContextMenuItem::Action {
                        label,
                        icon: MenuIcon::Glyph("󰅖".to_string()),
                        enabled: true,
                        checked: false,
                        trailing_check: false,
                        tone: MenuItemTone::Danger,
                        submenu: Vec::new(),
                        on_activate: Some(Rc::new(move || {
                            let ids = win_ids.clone();
                            rt_c.spawn(async move {
                                for wid in ids {
                                    let _ = umbriel::close_window(&wid).await;
                                }
                            });
                        })),
                    });
                }

                let anchor_x = if let Some(pt) = btn_c
                    .compute_point(&d.window, &gtk4::graphene::Point::new(17.0, 0.0))
                {
                    pt.x() as f64
                } else {
                    960.0
                };
                d.ctx_menu.open(ContextMenuSpec {
                    source_key: Some(format!("dock:{id}")),
                    width: 204.0,
                    row_height: 34,
                    anchor: ContextMenuAnchor::BottomCenter {
                        x: anchor_x,
                        bottom_margin: d.bottom_clearance() - 10.0,
                    },
                    items,
                });
            });
            btn.add_controller(rclick);
        }

        // Native Wayland DragSource on pinned/running dock icons for reordering or pinning
        {
            let drag = gtk4::DragSource::new();
            drag.set_actions(gdk::DragAction::COPY | gdk::DragAction::MOVE);
            let aid = app_id.to_string();
            drag.connect_prepare(move |_, _, _| {
                let payload = format!("expressive-app:{aid}");
                let bytes = glib::Bytes::from_owned(payload.into_bytes());
                Some(gdk::ContentProvider::for_bytes("text/plain", &bytes))
            });
            btn.add_controller(drag);
        }

        slot
    }

    fn display_name_for(&self, app_id: &str) -> String {
        if let Some(app) = self.catalog.lookup(app_id) {
            return app.name.clone();
        }
        let wins = self.app_windows(app_id);
        if let Some(first) = wins.first()
            && !first.title.is_empty()
        {
            return first.title.clone();
        }
        app_id.to_string()
    }

    fn make_dock_icon(&self, app_id: &str) -> gtk4::Widget {
        let theme = gdk::Display::default().map(|d| gtk4::IconTheme::for_display(&d));
        if let Some(ic) = self.catalog.icon_for_app_id(app_id) {
            if ic.starts_with('/') && std::path::Path::new(&ic).exists() {
                let img = gtk4::Image::new();
                img.set_pixel_size(24);
                thumb_cache::populate_image_async(&img, ic, 48, 48, &self.rt);
                return img.upcast();
            }
            if theme.as_ref().is_some_and(|th| th.has_icon(&ic)) {
                let img = gtk4::Image::from_icon_name(&ic);
                img.set_pixel_size(24);
                return img.upcast();
            }
        }
        let initial = self
            .display_name_for(app_id)
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        let lbl = gtk4::Label::builder()
            .label(&initial)
            .css_classes(["dock-monogram"])
            .build();
        lbl.set_size_request(24, 24);
        lbl.upcast()
    }

    fn activate_app(&self, app_id: &str) {
        let wins = self.app_windows(app_id);
        if !wins.is_empty() {
            let cur_idx = wins.iter().position(|w| w.active).or_else(|| {
                let last = self.last_cycled.borrow().get(app_id).cloned()?;
                wins.iter().position(|w| w.id == last)
            });
            let next_idx = cur_idx.map(|i| (i + 1) % wins.len()).unwrap_or(0);
            let target_id = wins[next_idx].id.clone();
            self.last_cycled
                .borrow_mut()
                .insert(app_id.to_string(), target_id.clone());
            self.rt.spawn(async move {
                let _ = umbriel::focus_window(&target_id).await;
            });
        } else {
            self.launch_new_instance(app_id);
        }
    }

    fn launch_new_instance(&self, app_id: &str) {
        if let Some(app) = self.catalog.lookup(app_id) {
            desktop::launch_desktop_app(app, &[]);
        } else {
            desktop::launch_shell_command(app_id);
        }
    }
}
