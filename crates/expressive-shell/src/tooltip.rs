use expressive_core::config::MotionConfig;
use gtk4::cairo;
use gtk4::glib;
use gtk4::graphene::Point;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Requests emitted by child views (such as `QuickSettingsView`) to the shared floating tooltip host.
#[derive(Clone)]
pub enum TooltipRequest {
    Show {
        target: gtk4::Widget,
        text: String,
    },
    Hide {
        target: Option<gtk4::Widget>,
        immediate: bool,
    },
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

    fn snap(&mut self, v: f64) {
        self.val = v;
        self.vel = 0.0;
        self.target = v;
    }

    fn set_target(&mut self, t: f64) {
        self.target = t;
    }

    fn step(&mut self, dt: f64, stiffness: f64, damping_ratio: f64, eps: f64) -> bool {
        let damping = 2.0 * damping_ratio * stiffness.sqrt();
        let diff = self.val - self.target;
        let acc = -stiffness * diff - damping * self.vel;
        self.vel += acc * dt;
        self.val += self.vel * dt;
        if (self.val - self.target).abs() < eps && self.vel.abs() < eps * 8.0 {
            self.val = self.target;
            self.vel = 0.0;
            false
        } else {
            true
        }
    }
}

struct TooltipState {
    active_target: Option<gtk4::Widget>,
    displayed_text: String,
    shown: bool,
    font_sans: String,
    motion: MotionConfig,

    x: Spring,
    y: Spring,
    w: Spring,
    scale: Spring,
    slide_y: Spring,
    opacity: f64,

    hide_timer: Option<glib::SourceId>,
    ticking: bool,
    last_frame_us: Option<i64>,
}

/// Floating gliding M3E tooltip pill rendered in a fullscreen `GtkFixed` layer above shade cards
/// so tooltips never clip at card edges and smoothly morph/slide between adjacent icon buttons.
pub struct FloatingTooltip {
    fixed: gtk4::Fixed,
    pill: gtk4::Box,
    area: gtk4::DrawingArea,
    state: Rc<RefCell<TooltipState>>,
}

impl FloatingTooltip {
    pub fn new(fixed: &gtk4::Fixed, font_sans: &str, motion: MotionConfig) -> Rc<Self> {
        let state = Rc::new(RefCell::new(TooltipState {
            active_target: None,
            displayed_text: String::new(),
            shown: false,
            font_sans: font_sans.to_string(),
            motion,
            x: Spring::new(0.0),
            y: Spring::new(0.0),
            w: Spring::new(40.0),
            scale: Spring::new(0.86),
            slide_y: Spring::new(-5.0),
            opacity: 0.0,
            hide_timer: None,
            ticking: false,
            last_frame_us: None,
        }));

        let area = gtk4::DrawingArea::builder()
            .content_width(0)
            .content_height(20)
            .hexpand(true)
            .vexpand(true)
            .can_target(false)
            .build();
        {
            let st = Rc::clone(&state);
            area.set_draw_func(move |a, cr, w, h| {
                let s = st.borrow();
                if s.displayed_text.is_empty() {
                    return;
                }
                let col = a.color();
                cr.set_source_rgba(
                    col.red() as f64,
                    col.green() as f64,
                    col.blue() as f64,
                    col.alpha() as f64,
                );
                cr.select_font_face(
                    &s.font_sans,
                    cairo::FontSlant::Normal,
                    cairo::FontWeight::Normal,
                );
                cr.set_font_size(10.5);
                if let Ok(ext) = cr.text_extents(&s.displayed_text) {
                    let tx = (w as f64 - ext.width()) * 0.5 - ext.x_bearing();
                    let ty = (h as f64 - ext.height()) * 0.5 - ext.y_bearing();
                    cr.move_to(tx, ty);
                    let _ = cr.show_text(&s.displayed_text);
                }
            });
        }

        let pill = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .css_classes(["floating-tooltip"])
            .overflow(gtk4::Overflow::Hidden)
            .can_target(false)
            .visible(false)
            .build();
        pill.append(&area);

        fixed.put(&pill, 0.0, 0.0);

        Rc::new(Self {
            fixed: fixed.clone(),
            pill,
            area,
            state,
        })
    }

    pub fn handle_request(self: &Rc<Self>, req: TooltipRequest) {
        match req {
            TooltipRequest::Show { target, text } => self.show(&target, &text),
            TooltipRequest::Hide { target, immediate } => {
                self.hide(target.as_ref(), immediate);
            }
        }
    }

    pub fn show(self: &Rc<Self>, target: &gtk4::Widget, text: &str) {
        if text.is_empty() {
            self.hide(Some(target), true);
            return;
        }

        let tw = target.width() as f64;
        let th = target.height() as f64;
        if tw <= 0.0 || th <= 0.0 {
            return;
        }

        let Some(pt) = target.compute_point(
            &self.fixed,
            &Point::new((tw * 0.5) as f32, th as f32),
        ) else {
            return;
        };

        let container_w = self.fixed.width().max(320) as f64;
        let container_h = self.fixed.height().max(240) as f64;

        let target_w = {
            let s = self.state.borrow();
            measure_text_width(&s.font_sans, text) + 14.0
        }
        .max(28.0);

        let target_x = (pt.x() as f64 - target_w * 0.5)
            .clamp(8.0, (container_w - target_w - 8.0).max(8.0));
        let mut target_y = pt.y() as f64 + 6.0;
        if target_y + 26.0 > container_h {
            target_y = (pt.y() as f64 - th - 28.0).max(8.0);
        }

        {
            let mut s = self.state.borrow_mut();
            if let Some(id) = s.hide_timer.take() {
                id.remove();
            }

            let already_visible = s.opacity > 0.15;
            s.active_target = Some(target.clone());
            s.displayed_text = text.to_string();
            s.shown = true;

            if already_visible {
                s.x.set_target(target_x);
                s.y.set_target(target_y);
                s.w.set_target(target_w);
            } else {
                s.x.snap(target_x);
                s.y.snap(target_y);
                s.w.snap(target_w);
                s.scale.snap(0.86);
                s.slide_y.snap(-5.0);
            }
            s.scale.set_target(1.0);
            s.slide_y.set_target(0.0);
        }

        self.pill.set_visible(true);
        self.apply_now();
        self.area.queue_draw();
        self.ensure_tick();
    }

    pub fn hide(self: &Rc<Self>, target: Option<&gtk4::Widget>, immediate: bool) {
        let should_dismiss = {
            let s = self.state.borrow();
            match (target, s.active_target.as_ref()) {
                (None, _) => true,
                (Some(t), Some(cur)) => t == cur,
                (Some(_), None) => false,
            }
        };
        if !should_dismiss {
            return;
        }

        if immediate {
            let mut s = self.state.borrow_mut();
            if let Some(id) = s.hide_timer.take() {
                id.remove();
            }
            s.active_target = None;
            s.shown = false;
            s.scale.set_target(0.86);
            s.slide_y.set_target(-5.0);
            drop(s);
            self.ensure_tick();
        } else {
            let mut s = self.state.borrow_mut();
            if let Some(id) = s.hide_timer.take() {
                id.remove();
            }
            let this = Rc::clone(self);
            let id = glib::timeout_add_local_once(Duration::from_millis(90), move || {
                {
                    let mut st = this.state.borrow_mut();
                    st.hide_timer = None;
                    st.active_target = None;
                    st.shown = false;
                    st.scale.set_target(0.86);
                    st.slide_y.set_target(-5.0);
                }
                this.ensure_tick();
            });
            s.hide_timer = Some(id);
        }
    }

    pub fn hide_now(&self) {
        let mut s = self.state.borrow_mut();
        if let Some(id) = s.hide_timer.take() {
            id.remove();
        }
        s.active_target = None;
        s.shown = false;
        s.opacity = 0.0;
        s.scale.snap(0.86);
        s.slide_y.snap(-5.0);
        drop(s);
        self.pill.set_opacity(0.0);
        self.pill.set_visible(false);
    }

    fn apply_now(&self) {
        let s = self.state.borrow();
        let w = s.w.val.max(20.0);
        let x = s.x.val;
        let y = s.y.val;
        let sc = crate::cairo_helpers::quantize_gpu_scale(s.scale.val, 0.75, 1.10);
        let sy = s.slide_y.val;
        let op = s.opacity.clamp(0.0, 1.0);
        drop(s);

        self.pill.set_size_request(w.round() as i32, 22);
        self.pill.set_opacity(op);

        // Note: in GTK4 `GtkFixed::move_` is just a wrapper around `set_child_transform`,
        // so position `(x, y)` and pop-in `(slide_y, scale)` MUST be composed into one transform.
        let transform = if (sc - 1.0).abs() < 0.001 && sy.abs() < 0.05 {
            gtk4::gsk::Transform::new().translate(&Point::new(x.round() as f32, y.round() as f32))
        } else {
            gtk4::gsk::Transform::new()
                .translate(&Point::new((x + w * 0.5) as f32, (y + sy) as f32))
                .scale(sc, sc)
                .translate(&Point::new(-(w * 0.5) as f32, 0.0))
        };
        self.fixed.set_child_transform(&self.pill, Some(&transform));
    }

    fn ensure_tick(self: &Rc<Self>) {
        {
            let mut s = self.state.borrow_mut();
            if s.ticking {
                return;
            }
            s.ticking = true;
            s.last_frame_us = None;
        }

        let this = Rc::clone(self);
        self.pill.add_tick_callback(move |_pill, clock| {
            let now = clock.frame_time();
            let (keep_going, hide_widget) = {
                let mut s = this.state.borrow_mut();
                let dt = match s.last_frame_us {
                    Some(prev) => ((now - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                s.last_frame_us = Some(now);

                let mk = s.motion.morph_stiffness.max(120.0);
                let md = s.motion.morph_damping_ratio.clamp(0.5, 1.2);
                let pk = s.motion.pop_stiffness.max(180.0);
                let pd = s.motion.pop_damping_ratio.clamp(0.45, 1.2);

                let mut active = false;
                active |= s.x.step(dt, mk, md, 0.35);
                active |= s.y.step(dt, mk, md, 0.35);
                active |= s.w.step(dt, mk, md, 0.35);
                active |= s.scale.step(dt, pk, pd, 0.004);
                active |= s.slide_y.step(dt, pk, pd, 0.12);

                let op_target = if s.shown { 1.0 } else { 0.0 };
                let op_speed = 1.0 / 0.13; // ~130ms
                if (s.opacity - op_target).abs() > 0.005 {
                    if s.opacity < op_target {
                        s.opacity = (s.opacity + dt * op_speed).min(1.0);
                    } else {
                        s.opacity = (s.opacity - dt * op_speed).max(0.0);
                    }
                    active = true;
                } else {
                    s.opacity = op_target;
                }

                let should_hide = !s.shown && s.opacity <= 0.01;
                if should_hide {
                    s.opacity = 0.0;
                    active = false;
                }
                if !active {
                    s.ticking = false;
                    s.last_frame_us = None;
                }
                (active, should_hide)
            };

            this.apply_now();
            this.area.queue_draw();

            if hide_widget {
                this.pill.set_visible(false);
            }

            if keep_going {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }
}

fn measure_text_width(font_sans: &str, text: &str) -> f64 {
    if let Ok(surf) = cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1)
        && let Ok(cr) = cairo::Context::new(&surf)
    {
        cr.select_font_face(font_sans, cairo::FontSlant::Normal, cairo::FontWeight::Normal);
        cr.set_font_size(10.5);
        if let Ok(ext) = cr.text_extents(text) {
            return ext.x_advance().max(ext.width());
        }
    }
    text.chars().count() as f64 * 6.0
}
