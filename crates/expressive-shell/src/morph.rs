use crate::calendar_shade::CalendarShadeView;
use crate::keyboard_shade::KeyboardShadeView;
use crate::media_shade::MediaShadeView;
use crate::notifications_shade::NotificationsShadeView;
use crate::quick_settings::QuickSettingsView;
use crate::tooltip::FloatingTooltip;
use expressive_core::config::MotionConfig;
use expressive_core::mpris::MediaState;
use expressive_core::theme::Palette;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveShade {
    None,
    Calendar,
    Media,
    Keyboard,
    Notifications,
    QuickSettings,
}

#[derive(Debug, Clone, Copy)]
struct RectF {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// 5-Way Shared Morphing Top Shade (`expressive-shade`).
///
/// Seamlessly springs `x`, `y`, `width`, and `height` of ONE frosted glass card between:
/// `Calendar` ↔ `Media` ↔ `Keyboard` ↔ `Notifications` ↔ `QuickSettings`
/// at full monitor refresh rate under Umbriel's `[[layer_rule]]` blur!
pub struct MorphShadeWindow {
    pub window: gtk4::Window,
    fixed: gtk4::Fixed,
    card: gtk4::Box,
    stack: gtk4::Stack,
    pub calendar_view: Rc<CalendarShadeView>,
    pub media_view: Rc<MediaShadeView>,
    pub keyboard_view: Rc<KeyboardShadeView>,
    pub notifications_view: Rc<NotificationsShadeView>,
    pub qs_view: Rc<QuickSettingsView>,
    tooltip: Rc<FloatingTooltip>,
    active: Rc<Cell<ActiveShade>>,
    cur_rect: Rc<Cell<RectF>>,
    motion: MotionConfig,
    side_by_side_bottom: bool,
    bottom_margin: Cell<i32>,
    anims: RefCell<Vec<adw::Animation>>,
    on_state_change: RefCell<Option<Box<dyn Fn(ActiveShade)>>>,
}

impl MorphShadeWindow {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app: &adw::Application,
        font_sans: &str,
        motion: MotionConfig,
        side_by_side_bottom: bool,
        calendar_view: Rc<CalendarShadeView>,
        media_view: Rc<MediaShadeView>,
        keyboard_view: Rc<KeyboardShadeView>,
        notifications_view: Rc<NotificationsShadeView>,
        qs_view: Rc<QuickSettingsView>,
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
        if side_by_side_bottom {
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

        stack.add_named(&calendar_view.root, Some("calendar"));
        stack.add_named(&media_view.root, Some("media"));
        stack.add_named(&keyboard_view.root, Some("keyboard"));
        stack.add_named(&notifications_view.root, Some("notifications"));
        stack.add_named(&qs_view.root, Some("qs"));

        let clip_viewport = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .hexpand(true)
            .vexpand(true)
            .child(&stack)
            .build();
        card.append(&clip_viewport);

        fixed.put(&card, 0.0, 0.0);
        let tooltip = FloatingTooltip::new(&fixed, font_sans, motion.clone());
        window.set_child(Some(&fixed));

        let this = Rc::new(Self {
            window,
            fixed,
            card,
            stack,
            calendar_view,
            media_view,
            keyboard_view,
            notifications_view,
            qs_view,
            tooltip,
            active: Rc::new(Cell::new(ActiveShade::None)),
            cur_rect: Rc::new(Cell::new(RectF {
                x: 0.0,
                y: 8.0,
                w: 368.0,
                h: 204.0,
            })),
            motion,
            side_by_side_bottom,
            bottom_margin: Cell::new(34),
            anims: RefCell::new(Vec::new()),
            on_state_change: RefCell::new(None),
        });

        let click = gtk4::GestureClick::new();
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

        let keys = gtk4::EventControllerKey::new();
        {
            let t = Rc::clone(&this);
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk4::gdk::Key::Escape {
                    if t.active.get() == ActiveShade::QuickSettings
                        && t.qs_view.go_back_if_subpage()
                    {
                        return gtk4::glib::Propagation::Stop;
                    }
                    t.close();
                    return gtk4::glib::Propagation::Stop;
                }
                if t.active.get() == ActiveShade::Calendar {
                    if key == gtk4::gdk::Key::Left {
                        t.calendar_view.step_month(-1);
                        return gtk4::glib::Propagation::Stop;
                    } else if key == gtk4::gdk::Key::Right {
                        t.calendar_view.step_month(1);
                        return gtk4::glib::Propagation::Stop;
                    }
                } else if t.active.get() == ActiveShade::Media
                    && key == gtk4::gdk::Key::space
                {
                    t.media_view.toggle_play_with_ripple();
                    return gtk4::glib::Propagation::Stop;
                }
                gtk4::glib::Propagation::Proceed
            });
        }
        this.window.add_controller(keys);

        // Smoothly spring the card height whenever Calendar, Keyboard, or Notifications resizes
        {
            let t = Rc::clone(&this);
            this.calendar_view.set_on_height_change(move |_| {
                if t.active.get() == ActiveShade::Calendar && t.window.is_visible() {
                    t.spring_to_current_target();
                }
            });
        }
        {
            let t = Rc::clone(&this);
            this.keyboard_view.set_on_height_change(move |_| {
                if t.active.get() == ActiveShade::Keyboard && t.window.is_visible() {
                    t.spring_to_current_target();
                }
            });
        }
        {
            let t = Rc::clone(&this);
            this.notifications_view.set_on_height_change(move |_| {
                if t.active.get() == ActiveShade::Notifications && t.window.is_visible() {
                    t.spring_to_current_target();
                }
            });
        }
        {
            let t = Rc::clone(&this);
            this.qs_view.set_on_height_change(move |_| {
                if t.active.get() == ActiveShade::QuickSettings && t.window.is_visible() {
                    t.spring_to_current_target();
                }
            });
        }
        {
            let tip = Rc::clone(&this.tooltip);
            let act = Rc::clone(&this.active);
            let win = this.window.clone();
            this.qs_view.set_on_tooltip(move |req| {
                if act.get() == ActiveShade::QuickSettings && win.is_visible() {
                    tip.handle_request(req);
                } else {
                    tip.hide_now();
                }
            });
        }
        {
            let tip = Rc::clone(&this.tooltip);
            let act = Rc::clone(&this.active);
            let win = this.window.clone();
            this.notifications_view.set_on_tooltip(move |req| {
                if act.get() == ActiveShade::Notifications && win.is_visible() {
                    tip.handle_request(req);
                } else {
                    tip.hide_now();
                }
            });
        }

        this
    }

    pub fn set_on_state_change(&self, cb: impl Fn(ActiveShade) + 'static) {
        *self.on_state_change.borrow_mut() = Some(Box::new(cb));
    }

    /// In `--side-by-side` mode, keep top shades clear above the fixed Dock when `DockMode::Always`.
    pub fn set_side_by_side_bottom_margin(&self, margin_px: i32) {
        if self.side_by_side_bottom {
            let m = margin_px.max(34);
            self.bottom_margin.set(m);
            self.window.set_margin(Edge::Bottom, m);
        }
    }

    pub fn active(&self) -> ActiveShade {
        self.active.get()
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

    fn target_rect(&self, shade: ActiveShade) -> RectF {
        let (mon_w, mon_h) = self.monitor_size();
        let edge_m = if self.side_by_side_bottom {
            self.bottom_margin.get() as f64
        } else {
            34.0
        };
        let avail_h = (mon_h - edge_m).max(200.0);
        let y_for = |h: f64| {
            if self.side_by_side_bottom {
                (avail_h - h - 10.0).max(8.0)
            } else {
                8.0
            }
        };

        match shade {
            ActiveShade::Calendar => {
                let w = 324.0;
                let h = self.calendar_view.preferred_height().clamp(260.0, avail_h - 24.0);
                RectF {
                    x: 12.0,
                    y: y_for(h),
                    w,
                    h,
                }
            }
            ActiveShade::Media => {
                let (w, h) = (396.0, 194.0);
                RectF {
                    x: (mon_w - w - 72.0).max(16.0),
                    y: y_for(h),
                    w,
                    h,
                }
            }
            ActiveShade::Keyboard => {
                let w = 312.0;
                let h = self
                    .keyboard_view
                    .preferred_height()
                    .clamp(120.0, avail_h - 24.0);
                RectF {
                    x: (mon_w - w - 12.0).max(16.0),
                    y: y_for(h),
                    w,
                    h,
                }
            }
            ActiveShade::Notifications => {
                let w = 388.0;
                let h = self
                    .notifications_view
                    .preferred_height()
                    .clamp(170.0, (avail_h - 24.0).min(598.0));
                RectF {
                    x: (mon_w - w - 12.0).max(16.0),
                    y: y_for(h),
                    w,
                    h,
                }
            }
            ActiveShade::QuickSettings => {
                let w = 372.0;
                let h = self
                    .qs_view
                    .preferred_height()
                    .clamp(320.0, avail_h - 24.0);
                RectF {
                    x: (mon_w - w - 12.0).max(16.0),
                    y: y_for(h),
                    w,
                    h,
                }
            }
            ActiveShade::None => self.cur_rect.get(),
        }
    }

    fn apply_rect(fixed: &gtk4::Fixed, card: &gtk4::Box, r: RectF) {
        card.set_size_request(r.w.round().max(80.0) as i32, r.h.round().max(60.0) as i32);
        fixed.move_(card, r.x.round(), r.y.round());
    }

    fn cancel_anims(&self) {
        let mut list = self.anims.borrow_mut();
        for a in list.drain(..) {
            a.pause();
        }
    }

    pub fn toggle(self: &Rc<Self>, target: ActiveShade) {
        if self.active.get() == target {
            self.close();
        } else {
            self.open_or_morph(target);
        }
    }

    pub fn open_or_morph(self: &Rc<Self>, target: ActiveShade) {
        if target == ActiveShade::None {
            self.close();
            return;
        }
        let prev = self.active.get();
        self.active.set(target);
        if let Some(cb) = self.on_state_change.borrow().as_ref() {
            cb(target);
        }

        if prev == ActiveShade::Media && target != ActiveShade::Media {
            self.media_view.set_menu_open(false);
        }
        if prev != target {
            self.tooltip.hide_now();
        }

        if target == ActiveShade::QuickSettings {
            self.qs_view.reset_to_main();
            self.qs_view.refresh_stats();
        } else if target == ActiveShade::Calendar {
            self.calendar_view.reset_on_open();
        }

        self.cancel_anims();
        let dst = self.target_rect(target);

        let page_name = match target {
            ActiveShade::Calendar => "calendar",
            ActiveShade::Media => "media",
            ActiveShade::Keyboard => "keyboard",
            ActiveShade::Notifications => "notifications",
            ActiveShade::QuickSettings => "qs",
            ActiveShade::None => return,
        };
        let is_morph = prev != ActiveShade::None && self.window.is_visible();
        if is_morph {
            let order = |s: ActiveShade| match s {
                ActiveShade::Calendar => 0,
                ActiveShade::Media => 1,
                ActiveShade::Keyboard => 2,
                ActiveShade::Notifications => 3,
                ActiveShade::QuickSettings => 4,
                ActiveShade::None => 0,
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
            self.stack.set_transition_duration(140);
        }
        self.stack.set_visible_child_name(page_name);
        let src = if is_morph {
            self.cur_rect.get()
        } else {
            let y_offset = if self.side_by_side_bottom { 18.0 } else { -18.0 };
            RectF {
                x: dst.x + dst.w * 0.06,
                y: dst.y + y_offset,
                w: dst.w * 0.88,
                h: dst.h * 0.88,
            }
        };

        if !self.window.is_visible() {
            self.card.set_opacity(0.0);
            Self::apply_rect(&self.fixed, &self.card, src);
            self.cur_rect.set(src);
            self.window.present();
        }

        let spring_params = if is_morph {
            adw::SpringParams::new(
                self.motion.morph_damping_ratio,
                1.0,
                self.motion.morph_stiffness,
            )
        } else {
            adw::SpringParams::new(
                self.motion.pop_damping_ratio,
                1.0,
                self.motion.pop_stiffness,
            )
        };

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

        let mut anims = self.anims.borrow_mut();
        anims.push(spring_anim.upcast());

        if !is_morph {
            let card_op = self.card.clone();
            let op_target = adw::CallbackAnimationTarget::new(move |v| {
                card_op.set_opacity(v.clamp(0.0, 1.0));
            });
            let op_anim = adw::TimedAnimation::new(&self.card, 0.0, 1.0, 95, op_target);
            op_anim.set_easing(adw::Easing::EaseOutQuad);
            op_anim.play();
            anims.push(op_anim.upcast());
        } else {
            self.card.set_opacity(1.0);
        }
    }

    pub fn open_qs_audio(self: &Rc<Self>) {
        self.open_or_morph(ActiveShade::QuickSettings);
        self.qs_view.open_audio_page();
    }

    pub fn close(self: &Rc<Self>) {
        self.tooltip.hide_now();
        self.media_view.set_menu_open(false);
        if self.active.get() == ActiveShade::None && !self.window.is_visible() {
            return;
        }
        self.active.set(ActiveShade::None);
        if let Some(cb) = self.on_state_change.borrow().as_ref() {
            cb(ActiveShade::None);
        }

        self.cancel_anims();
        let src = self.cur_rect.get();
        let y_offset = if self.side_by_side_bottom { 14.0 } else { -14.0 };
        let dst = RectF {
            x: src.x + src.w * 0.05,
            y: src.y + y_offset,
            w: src.w * 0.90,
            h: src.h * 0.90,
        };

        let fixed = self.fixed.clone();
        let card = self.card.clone();
        let cur_rect = Rc::clone(&self.cur_rect);
        let close_target = adw::CallbackAnimationTarget::new(move |t| {
            let r = RectF {
                x: src.x + (dst.x - src.x) * t,
                y: src.y + (dst.y - src.y) * t,
                w: src.w + (dst.w - src.w) * t,
                h: src.h + (dst.h - src.h) * t,
            };
            cur_rect.set(r);
            Self::apply_rect(&fixed, &card, r);
            card.set_opacity((1.0 - t).clamp(0.0, 1.0));
        });

        let close_anim = adw::TimedAnimation::new(&self.card, 0.0, 1.0, 135, close_target);
        close_anim.set_easing(adw::Easing::EaseInCubic);
        {
            let win = self.window.clone();
            let active = Rc::clone(&self.active);
            close_anim.connect_done(move |_| {
                if active.get() == ActiveShade::None {
                    win.set_visible(false);
                }
            });
        }
        close_anim.play();
        self.anims.borrow_mut().push(close_anim.upcast());
    }

    /// Smoothly spring the card's geometry to the current active shade's updated target rect
    /// (e.g., when Calendar changes between 5/6 week rows or 0..5 agenda events).
    fn spring_to_current_target(&self) {
        let target = self.active.get();
        if target == ActiveShade::None || !self.window.is_visible() {
            return;
        }
        self.cancel_anims();
        let src = self.cur_rect.get();
        let dst = self.target_rect(target);
        if (src.x - dst.x).abs() < 0.5
            && (src.y - dst.y).abs() < 0.5
            && (src.w - dst.w).abs() < 0.5
            && (src.h - dst.h).abs() < 0.5
        {
            return;
        }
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
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.calendar_view.update_palette(palette);
        self.keyboard_view.update_palette(palette);
        self.media_view.update_palette(palette);
        self.qs_view.update_palette(palette);
    }

    pub fn update_media(&self, state: &MediaState) {
        self.media_view.update(state);
    }
}
