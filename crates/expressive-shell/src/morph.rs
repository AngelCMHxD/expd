use crate::media_shade::MediaShadeView;
use crate::mini_qs::MiniQsView;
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
    Media,
    QuickSettings,
}

#[derive(Debug, Clone, Copy)]
struct RectF {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Shared Morphing Shade Overlay (`expressive-shade`).
///
/// One single `gtk4-layer-shell` window hosts a `.morph-card` positioned inside a `gtk4::Fixed`.
/// Switching between `MediaShade` and `MiniQuickSettings` smoothly springs `x`, `y`, `width`,
/// and `height` of the EXACT same card via `adw::SpringAnimation` at full monitor refresh rate,
/// preserving Umbriel's `[[layer_rule]]` frosted backdrop blur continuously with zero handoff flicker.
pub struct MorphShadeWindow {
    pub window: gtk4::Window,
    fixed: gtk4::Fixed,
    card: gtk4::Box,
    stack: gtk4::Stack,
    pub media_view: Rc<MediaShadeView>,
    pub qs_view: Rc<MiniQsView>,
    active: Rc<Cell<ActiveShade>>,
    cur_rect: Rc<Cell<RectF>>,
    motion: MotionConfig,
    side_by_side_bottom: bool,
    // Keep active animations alive until finished/replaced
    anims: RefCell<Vec<adw::Animation>>,
    on_state_change: RefCell<Option<Box<dyn Fn(ActiveShade)>>>,
}

impl MorphShadeWindow {
    pub fn new(
        app: &adw::Application,
        motion: MotionConfig,
        side_by_side_bottom: bool,
        media_view: Rc<MediaShadeView>,
        qs_view: Rc<MiniQsView>,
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
        // Leave the 34px bar uncovered so clicking TopBar pills morphs directly between shades!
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

        stack.add_named(&media_view.root, Some("media"));
        stack.add_named(&qs_view.root, Some("qs"));

        // External-policy ScrolledWindow decouples `card`'s animated size from children's min-size,
        // so `adw::SpringAnimation` can shrink/overshoot smoothly down to 204px (MediaShade)
        // and expand up to 336px (QuickSettings) with clean rounded-corner clipping!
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
        window.set_child(Some(&fixed));

        let this = Rc::new(Self {
            window,
            fixed,
            card,
            stack,
            media_view,
            qs_view,
            active: Rc::new(Cell::new(ActiveShade::None)),
            cur_rect: Rc::new(Cell::new(RectF {
                x: 1400.0,
                y: 42.0,
                w: 364.0,
                h: 204.0,
            })),
            motion,
            side_by_side_bottom,
            anims: RefCell::new(Vec::new()),
            on_state_change: RefCell::new(None),
        });

        // Click outside the morph card -> close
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

        // Escape key -> close
        let keys = gtk4::EventControllerKey::new();
        {
            let t = Rc::clone(&this);
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk4::gdk::Key::Escape {
                    t.close();
                    return gtk4::glib::Propagation::Stop;
                }
                gtk4::glib::Propagation::Proceed
            });
        }
        this.window.add_controller(keys);

        this
    }

    pub fn set_on_state_change(&self, cb: impl Fn(ActiveShade) + 'static) {
        *self.on_state_change.borrow_mut() = Some(Box::new(cb));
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
        let avail_h = (mon_h - 34.0).max(200.0);
        match shade {
            ActiveShade::Media => {
                let w = 368.0;
                let h = 204.0;
                // Positioned right above/below TopBarMediaPill
                let x = (mon_w - w - 168.0).max(16.0);
                let y = if self.side_by_side_bottom {
                    (avail_h - h - 10.0).max(8.0)
                } else {
                    8.0
                };
                RectF { x, y, w, h }
            }
            ActiveShade::QuickSettings => {
                let w = 404.0;
                let h = 336.0;
                // Positioned right-aligned above/below TopBar Status Pill
                let x = (mon_w - w - 12.0).max(16.0);
                let y = if self.side_by_side_bottom {
                    (avail_h - h - 10.0).max(8.0)
                } else {
                    8.0
                };
                RectF { x, y, w, h }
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

        if target == ActiveShade::QuickSettings {
            self.qs_view.refresh_stats();
        }

        self.cancel_anims();
        let dst = self.target_rect(target);

        match target {
            ActiveShade::Media => self.stack.set_visible_child_name("media"),
            ActiveShade::QuickSettings => self.stack.set_visible_child_name("qs"),
            ActiveShade::None => {}
        }

        let is_morph = prev != ActiveShade::None && self.window.is_visible();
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

        // Single coupled spring interpolation (0.0 -> 1.0 with real M3E overshoot!)
        // drives x, y, width, and height in lockstep on every Wayland frame callback.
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

    pub fn close(self: &Rc<Self>) {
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

    pub fn update_palette(&self, palette: &Palette) {
        self.media_view.set_primary(palette.primary_rgb);
        self.qs_view.update_palette(palette);
    }

    pub fn update_media(&self, state: &MediaState) {
        self.media_view.update(state);
    }
}
