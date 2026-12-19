use crate::cairo_helpers;
use crate::dock::DockMode;
use crate::launcher_view::LauncherView;
use crate::session_view::SessionView;
use crate::thumb_cache;
use crate::tooltip::FloatingTooltip;
use crate::wallpaper_view::WallpaperView;
use expressive_core::config::MotionConfig;
use expressive_core::theme::Palette;
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveBottom {
    None,
    Launcher,
    Wallpapers,
    Session,
}

#[derive(Debug, Clone, Copy)]
struct RectF {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Shared 3-way Bottom Morphing Window (`expressive-launcher`):
/// seamlessly springs `(x, y, w, h)` between `LauncherPopup` (680×540),
/// `WallpaperPicker` (720×490), and `SessionOverlay` (468×174) inside a single
/// resident GTK4 `WlrLayer::Overlay` surface.
pub struct BottomMorphWindow {
    pub window: gtk4::Window,
    fixed: gtk4::Fixed,
    card: gtk4::Box,
    stack: gtk4::Stack,
    tooltip: Rc<FloatingTooltip>,
    pub launcher_view: Rc<LauncherView>,
    pub wallpaper_view: Rc<WallpaperView>,
    pub session_view: Rc<SessionView>,
    active: Rc<Cell<ActiveBottom>>,
    cur_rect: Rc<Cell<RectF>>,
    anims: RefCell<Vec<adw::Animation>>,
    motion: MotionConfig,
    side_by_side: bool,
    dock_mode: Cell<DockMode>,
    on_state_change: RefCell<Option<Box<dyn Fn(ActiveBottom)>>>,
}

impl BottomMorphWindow {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app: &adw::Application,
        font_sans: &str,
        motion: MotionConfig,
        side_by_side: bool,
        initial_dock_mode: DockMode,
        launcher_view: Rc<LauncherView>,
        wallpaper_view: Rc<WallpaperView>,
        session_view: Rc<SessionView>,
    ) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .application(app)
            .decorated(false)
            .build();

        window.init_layer_shell();
        window.set_namespace(Some("expressive-launcher"));
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Bottom, true);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        window.set_margin(Edge::Top, if side_by_side { 0 } else { 34 });
        window.set_margin(
            Edge::Bottom,
            Self::compute_win_bottom_margin(side_by_side, initial_dock_mode),
        );
        // -1 ignores other layers' exclusive zones so explicit Top/Bottom margins match v1 exactly
        // without the compositor double-subtracting bar heights and clipping the bottom of Launcher.
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::None);

        let fixed = gtk4::Fixed::new();
        fixed.set_hexpand(true);
        fixed.set_vexpand(true);

        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .css_classes(["morph-card"])
            .overflow(gtk4::Overflow::Hidden)
            .build();

        let stack = gtk4::Stack::builder()
            .transition_type(gtk4::StackTransitionType::Crossfade)
            .transition_duration(180)
            .hhomogeneous(false)
            .vhomogeneous(false)
            .interpolate_size(false)
            .hexpand(true)
            .vexpand(true)
            .build();

        stack.add_named(&launcher_view.root, Some("launcher"));
        stack.add_named(&wallpaper_view.root, Some("wallpapers"));
        stack.add_named(&session_view.root, Some("session"));
        card.append(&stack);

        fixed.put(&card, 620.0, 480.0);

        let tooltip = FloatingTooltip::new(&fixed, font_sans, motion.clone());
        let clip_viewport = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .hexpand(true)
            .vexpand(true)
            .child(&fixed)
            .build();
        window.set_child(Some(&clip_viewport));
        window.set_visible(false);

        let this = Rc::new(Self {
            window,
            fixed,
            card,
            stack,
            tooltip,
            launcher_view,
            wallpaper_view,
            session_view,
            active: Rc::new(Cell::new(ActiveBottom::None)),
            cur_rect: Rc::new(Cell::new(RectF {
                x: 620.0,
                y: 480.0,
                w: 680.0,
                h: 540.0,
            })),
            anims: RefCell::new(Vec::new()),
            motion,
            side_by_side,
            dock_mode: Cell::new(initial_dock_mode),
            on_state_change: RefCell::new(None),
        });

        // Click outside card closes the bottom morphing shade
        let click = gtk4::GestureClick::builder().button(1).build();
        {
            let t = Rc::clone(&this);
            click.connect_pressed(move |_, _, x, y| {
                let r = t.cur_rect.get();
                let inside = x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;
                if !inside {
                    t.close();
                }
            });
        }
        this.fixed.add_controller(click);

        // Keyboard shortcuts: Escape closes, Session handles 1-4 / L-S-R-P
        let keys = gtk4::EventControllerKey::new();
        {
            let t = Rc::clone(&this);
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    t.close();
                    return glib::Propagation::Stop;
                }
                if t.active.get() == ActiveBottom::Session && t.session_view.handle_key(key) {
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }
        this.window.add_controller(keys);

        // Wire floating tooltip from WallpaperView
        {
            let tip = Rc::clone(&this.tooltip);
            let act = Rc::clone(&this.active);
            let win = this.window.clone();
            this.wallpaper_view.set_on_tooltip(move |req| {
                if act.get() == ActiveBottom::Wallpapers && win.is_visible() {
                    tip.handle_request(req);
                } else {
                    tip.hide_now();
                }
            });
        }

        this
    }

    pub fn set_on_state_change(&self, cb: impl Fn(ActiveBottom) + 'static) {
        *self.on_state_change.borrow_mut() = Some(Box::new(cb));
    }

    fn compute_win_bottom_margin(side_by_side: bool, mode: DockMode) -> i32 {
        let base = if side_by_side { 36 } else { 0 };
        let dock_h = match mode {
            DockMode::Off => 0,
            DockMode::Popup => 74,
            DockMode::Always => 54,
        };
        base + dock_h
    }

    pub fn set_dock_mode(&self, mode: DockMode) {
        self.dock_mode.set(mode);
        let bm = Self::compute_win_bottom_margin(self.side_by_side, mode);
        self.window.set_margin(Edge::Bottom, bm);
        let cur = self.active.get();
        if cur != ActiveBottom::None && self.window.is_visible() {
            let dst = self.target_rect(cur);
            self.cur_rect.set(dst);
            Self::apply_rect(&self.fixed, &self.card, dst);
        }
    }

    #[allow(dead_code)]
    pub fn active(&self) -> ActiveBottom {
        self.active.get()
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.launcher_view.update_palette(palette);
    }

    fn monitor_size(&self) -> (f64, f64) {
        if let Some(display) = gdk::Display::default()
            && let Some(mon) = display
                .monitors()
                .item(0)
                .and_then(|o| o.downcast::<gdk::Monitor>().ok())
        {
            let geo = mon.geometry();
            return (geo.width() as f64, geo.height() as f64);
        }
        (1920.0, 1080.0)
    }

    fn target_rect(&self, target: ActiveBottom) -> RectF {
        let (mon_w, mon_h) = self.monitor_size();
        let top_m = if self.side_by_side { 0.0 } else { 34.0 };
        let bot_m = Self::compute_win_bottom_margin(self.side_by_side, self.dock_mode.get()) as f64;
        let win_w = if self.window.width() > 200 {
            self.window.width() as f64
        } else {
            mon_w
        };
        let win_h = if self.window.height() > 200 {
            self.window.height() as f64
        } else {
            (mon_h - top_m - bot_m).max(200.0)
        };
        let card_bot_margin = if self.dock_mode.get() == DockMode::Off {
            18.0
        } else {
            12.0
        };
        let max_h = (win_h - card_bot_margin - 12.0).max(160.0);

        let (w, h) = match target {
            ActiveBottom::Launcher => (680.0_f64.min(win_w - 32.0), 540.0_f64.min(max_h)),
            ActiveBottom::Wallpapers => (720.0_f64.min(win_w - 32.0), 490.0_f64.min(max_h)),
            ActiveBottom::Session => (468.0_f64.min(win_w - 32.0), 174.0_f64.min(max_h)),
            ActiveBottom::None => return self.cur_rect.get(),
        };

        RectF {
            x: ((win_w - w) * 0.5).max(16.0),
            y: (win_h - card_bot_margin - h).max(8.0),
            w,
            h,
        }
    }

    fn apply_rect(fixed: &gtk4::Fixed, card: &gtk4::Box, r: RectF) {
        card.set_size_request(r.w.round().max(80.0) as i32, r.h.round().max(60.0) as i32);
        fixed.move_(card, r.x.round(), r.y.round());
    }

    fn apply_pop_transform(fixed: &gtk4::Fixed, card: &gtk4::Box, r: RectF, scale: f64, ty: f64) {
        let q = cairo_helpers::quantize_gpu_scale(scale, 0.84, 1.06);
        let x = r.x.round() as f32;
        let y = (r.y + ty).round() as f32;
        let px = (r.w * 0.5) as f32;
        let py = r.h as f32;
        // Note: GtkFixed::move_ shares the child's `transform` property, so we MUST compose
        // the `(x, y)` translation into `xf` rather than calling `set_child_transform(None)`.
        let xf = if (q - 1.0).abs() < 0.001 {
            gtk4::gsk::Transform::new().translate(&gtk4::graphene::Point::new(x, y))
        } else {
            gtk4::gsk::Transform::new()
                .translate(&gtk4::graphene::Point::new(x + px, y + py))
                .scale(q, q)
                .translate(&gtk4::graphene::Point::new(-px, -py))
        };
        fixed.set_child_transform(card, Some(&xf));
    }

    fn cancel_anims(&self) {
        for a in self.anims.borrow_mut().drain(..) {
            a.pause();
        }
    }

    pub fn toggle(self: &Rc<Self>, target: ActiveBottom) {
        if self.active.get() == target {
            self.close();
        } else {
            self.open_or_morph(target);
        }
    }

    pub fn open_or_morph(self: &Rc<Self>, target: ActiveBottom) {
        if target == ActiveBottom::None {
            self.close();
            return;
        }
        let prev = self.active.get();
        self.active.set(target);
        if let Some(cb) = self.on_state_change.borrow().as_ref() {
            cb(target);
        }

        if prev != target {
            self.tooltip.hide_now();
        }
        if prev == ActiveBottom::Wallpapers && target != ActiveBottom::Wallpapers {
            self.wallpaper_view.on_close();
        }
        if prev == ActiveBottom::Launcher && target != ActiveBottom::Launcher {
            self.launcher_view.on_close();
        }

        match target {
            ActiveBottom::Launcher => self.launcher_view.reset_on_open(),
            ActiveBottom::Wallpapers => self.wallpaper_view.on_open(),
            ActiveBottom::Session | ActiveBottom::None => {}
        }

        self.window.set_keyboard_mode(KeyboardMode::Exclusive);
        self.cancel_anims();
        let dst = self.target_rect(target);

        let page_name = match target {
            ActiveBottom::Launcher => "launcher",
            ActiveBottom::Wallpapers => "wallpapers",
            ActiveBottom::Session => "session",
            ActiveBottom::None => return,
        };

        let is_morph = prev != ActiveBottom::None && self.window.is_visible();
        if is_morph {
            let order = |s: ActiveBottom| match s {
                ActiveBottom::Launcher => 0,
                ActiveBottom::Wallpapers => 1,
                ActiveBottom::Session => 2,
                ActiveBottom::None => 0,
            };
            let trans = if order(target) >= order(prev) {
                gtk4::StackTransitionType::SlideLeft
            } else {
                gtk4::StackTransitionType::SlideRight
            };
            self.stack.set_transition_type(trans);
            self.stack.set_transition_duration(200);
        } else {
            self.stack
                .set_transition_type(gtk4::StackTransitionType::Crossfade);
            self.stack.set_transition_duration(120);
        }
        self.stack.set_visible_child_name(page_name);

        if is_morph {
            // Morphing between Launcher / Wallpapers / Session: spring `(x, y, w, h)` directly
            let src = self.cur_rect.get();
            Self::apply_rect(&self.fixed, &self.card, src);
            self.card.set_opacity(1.0);

            let spring_params = adw::SpringParams::new(
                self.motion.morph_damping_ratio,
                1.0,
                self.motion.morph_stiffness,
            );
            let fixed = self.fixed.clone();
            let card = self.card.clone();
            let cur_rect = Rc::clone(&self.cur_rect);
            let geom_target = adw::CallbackAnimationTarget::new(move |t| {
                let r = RectF {
                    x: src.x + (dst.x - src.x) * t,
                    y: src.y + (dst.y - src.y) * t,
                    w: src.w + (dst.w - src.w) * t,
                    h: src.h + (dst.h - src.h) * t,
                };
                cur_rect.set(r);
                Self::apply_rect(&fixed, &card, r);
            });
            let spring_anim =
                adw::SpringAnimation::new(&self.card, 0.0, 1.0, spring_params, geom_target);
            spring_anim.set_epsilon(0.002);
            spring_anim.play();
            self.anims.borrow_mut().push(spring_anim.upcast());
        } else {
            // Opening from closed: keep `(w, h)` fixed so Launcher grid NEVER reflows mid-spring!
            // Animate GPU-quantized scale (0.88 -> 1.0) + translateY (+18 -> 0) + opacity (0 -> 1).
            Self::apply_rect(&self.fixed, &self.card, dst);
            self.cur_rect.set(dst);
            Self::apply_pop_transform(&self.fixed, &self.card, dst, 0.88, 18.0);
            if !self.window.is_visible() {
                self.card.set_opacity(0.0);
                self.window.present();
            }

            let spring_params = adw::SpringParams::new(
                self.motion.pop_damping_ratio,
                1.0,
                self.motion.pop_stiffness,
            );
            let fixed = self.fixed.clone();
            let card = self.card.clone();
            let pop_target = adw::CallbackAnimationTarget::new(move |t| {
                let sc = 0.88 + 0.12 * t;
                let ty = 18.0 * (1.0 - t);
                Self::apply_pop_transform(&fixed, &card, dst, sc, ty);
            });
            let spring_anim =
                adw::SpringAnimation::new(&self.card, 0.0, 1.0, spring_params, pop_target);
            spring_anim.set_epsilon(0.002);
            {
                let fixed_c = self.fixed.clone();
                let card_c = self.card.clone();
                spring_anim.connect_done(move |_| {
                    Self::apply_rect(&fixed_c, &card_c, dst);
                });
            }
            spring_anim.play();

            let card_op = self.card.clone();
            let op_target = adw::CallbackAnimationTarget::new(move |v| {
                card_op.set_opacity(v.clamp(0.0, 1.0));
            });
            let op_anim = adw::TimedAnimation::new(&self.card, 0.0, 1.0, 65, op_target);
            op_anim.set_easing(adw::Easing::EaseOutQuad);
            op_anim.play();

            let mut anims = self.anims.borrow_mut();
            anims.push(spring_anim.upcast());
            anims.push(op_anim.upcast());
        }

        if target == ActiveBottom::Launcher {
            let ent = self.launcher_view.entry.clone();
            glib::idle_add_local_once(move || {
                ent.grab_focus();
            });
        }
    }

    pub fn close(self: &Rc<Self>) {
        self.tooltip.hide_now();
        let prev = self.active.get();
        if prev == ActiveBottom::None && !self.window.is_visible() {
            return;
        }
        self.active.set(ActiveBottom::None);
        self.window.set_keyboard_mode(KeyboardMode::None);
        if let Some(cb) = self.on_state_change.borrow().as_ref() {
            cb(ActiveBottom::None);
        }

        self.cancel_anims();
        let r = self.cur_rect.get();

        let fixed = self.fixed.clone();
        let card = self.card.clone();
        let close_target = adw::CallbackAnimationTarget::new(move |t| {
            let sc = 1.0 - 0.12 * t;
            let ty = 18.0 * t;
            Self::apply_pop_transform(&fixed, &card, r, sc, ty);
            card.set_opacity((1.0 - t).clamp(0.0, 1.0));
        });

        let close_anim = adw::TimedAnimation::new(&self.card, 0.0, 1.0, 130, close_target);
        close_anim.set_easing(adw::Easing::EaseInCubic);
        {
            let win = self.window.clone();
            let fixed_c = self.fixed.clone();
            let card_c = self.card.clone();
            let active = Rc::clone(&self.active);
            let wp_view = Rc::clone(&self.wallpaper_view);
            let ln_view = Rc::clone(&self.launcher_view);
            close_anim.connect_done(move |_| {
                if active.get() == ActiveBottom::None {
                    Self::apply_rect(&fixed_c, &card_c, r);
                    win.set_visible(false);
                    wp_view.on_close();
                    ln_view.on_close();
                    thumb_cache::trim_heap();
                    glib::timeout_add_local_once(std::time::Duration::from_millis(250), || {
                        thumb_cache::trim_heap();
                    });
                }
            });
        }
        close_anim.play();
        self.anims.borrow_mut().push(close_anim.upcast());
    }
}
