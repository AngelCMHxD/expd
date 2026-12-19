use crate::cairo_helpers;
use expressive_core::config::MotionConfig;
use expressive_core::theme::{Palette, Rgb};
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const SURFACE_W: f64 = 264.0;
const SURFACE_H: f64 = 68.0;
const PILL_W: f64 = 224.0;
const PILL_H: f64 = 44.0;
const PILL_X: f64 = (SURFACE_W - PILL_W) * 0.5; // 20px overshoot headroom left/right
const PILL_Y: f64 = (SURFACE_H - PILL_H) * 0.5; // 12px overshoot headroom top/bottom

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
enum OsdPhase {
    Hidden,
    Open,
    Closing,
}

struct OsdState {
    phase: OsdPhase,
    open_elapsed: f64,
    close_elapsed: f64,
    // Pill pop-in/out animation (`scale: 0.84 ↔ 1.0`, `ty: +14 ↔ 0`, origin Bottom)
    scale: Spring,
    ty: Spring,
    // Progress bar fill spring (`Motion.morphSpring`)
    bar_value: Spring,
    muted: bool,
    primary: Rgb,
    track: Rgb,
    muted_fill: Rgb,
    motion: MotionConfig,
    last_frame_us: Option<i64>,
    tick_running: bool,
}

/// 1:1 port of `/home/angel/.config/quickshell/components/OsdPopup.qml`.
///
/// Bottom-centered `224×44` pill inside a `264×68` overshoot-safe surface with M3E spring pop-in
/// (`scale: 0.84 → 1.0`, `y: +14 → 0`, `45ms` fade), `130ms InCubic` slide-out, and spring-damped
/// `8px` progress bar for volume, mute, mic-mute, and backlight changes.
pub struct OsdWindow {
    window: gtk4::Window,
    fixed: gtk4::Fixed,
    pill: gtk4::Box,
    icon_label: gtk4::Label,
    pct_label: gtk4::Label,
    bar_area: gtk4::DrawingArea,
    st: Rc<RefCell<OsdState>>,
    hide_source: RefCell<Option<glib::SourceId>>,
    armed: Cell<bool>,
}

impl OsdWindow {
    pub fn new(
        app: &adw::Application,
        palette: &Palette,
        motion: MotionConfig,
        side_by_side: bool,
    ) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .application(app)
            .decorated(false)
            .build();

        window.init_layer_shell();
        window.set_namespace(Some("expressive-shade"));
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Bottom, true);
        window.set_margin(Edge::Bottom, if side_by_side { 46 } else { 16 });
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::None);

        let fixed = gtk4::Fixed::new();

        let pill = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .css_classes(["osd-pill"])
            .width_request(PILL_W as i32)
            .height_request(PILL_H as i32)
            .opacity(0.0)
            .build();

        let icon_label = gtk4::Label::builder()
            .label("󰕾")
            .css_classes(["mono", "osd-icon"])
            .build();

        let st = Rc::new(RefCell::new(OsdState {
            phase: OsdPhase::Hidden,
            open_elapsed: 0.0,
            close_elapsed: 0.0,
            scale: Spring::new(0.84),
            ty: Spring::new(14.0),
            bar_value: Spring::new(0.5),
            muted: false,
            primary: palette.primary_rgb,
            track: Rgb::from_hex(&palette.surface_container_highest, (48, 54, 52)),
            muted_fill: palette.outline_variant_rgb,
            motion,
            last_frame_us: None,
            tick_running: false,
        }));

        let bar_area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .content_height(8)
            .valign(gtk4::Align::Center)
            .build();
        {
            let st_draw = Rc::clone(&st);
            bar_area.set_draw_func(move |_a, cr, w, h| {
                let s = st_draw.borrow();
                let wf = w as f64;
                let hf = h as f64;
                let r = hf * 0.5;
                cr.set_source_rgb(s.track.r, s.track.g, s.track.b);
                cairo_helpers::rounded_rect(cr, 0.0, 0.0, wf, hf, r);
                let _ = cr.fill();

                let fill_w = (wf * s.bar_value.val.clamp(0.0, 1.0)).max(0.0);
                if fill_w > 1.0 {
                    let col = if s.muted { s.muted_fill } else { s.primary };
                    cr.set_source_rgb(col.r, col.g, col.b);
                    cairo_helpers::rounded_rect(cr, 0.0, 0.0, fill_w, hf, r);
                    let _ = cr.fill();
                }
            });
        }

        let pct_label = gtk4::Label::builder()
            .label("50%")
            .css_classes(["osd-label"])
            .width_request(42)
            .xalign(1.0)
            .build();

        pill.append(&icon_label);
        pill.append(&bar_area);
        pill.append(&pct_label);

        fixed.put(&pill, PILL_X, PILL_Y);
        // Isolate Fixed child transforms so spring overshoot never changes surface allocation
        let viewport = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .width_request(SURFACE_W as i32)
            .height_request(SURFACE_H as i32)
            .child(&fixed)
            .build();
        window.set_child(Some(&viewport));

        let this = Rc::new(Self {
            window,
            fixed,
            pill,
            icon_label,
            pct_label,
            bar_area,
            st,
            hide_source: RefCell::new(None),
            armed: Cell::new(false),
        });

        // Arm OSD after startup settles so initial PipeWire / sysfs sync doesn't flash OSD
        {
            let t = Rc::clone(&this);
            glib::timeout_add_local_once(std::time::Duration::from_millis(2000), move || {
                t.armed.set(true);
            });
        }

        this
    }

    pub fn update_palette(&self, palette: &Palette) {
        let mut s = self.st.borrow_mut();
        s.primary = palette.primary_rgb;
        s.track = Rgb::from_hex(&palette.surface_container_highest, (48, 54, 52));
        s.muted_fill = palette.outline_variant_rgb;
        drop(s);
        self.bar_area.queue_draw();
    }

    pub fn show(self: &Rc<Self>, icon: &str, value: f64, muted: bool) {
        self.show_labeled(icon, value, muted, None);
    }

    pub fn show_labeled(
        self: &Rc<Self>,
        icon: &str,
        value: f64,
        muted: bool,
        custom_label: Option<&str>,
    ) {
        if !self.armed.get() {
            return;
        }
        let clamped = value.clamp(0.0, 1.0);
        self.icon_label.set_label(icon);
        if muted {
            self.icon_label.add_css_class("muted");
        } else {
            self.icon_label.remove_css_class("muted");
        }
        let pct_str = format!("{}%", (clamped * 100.0).round() as i32);
        let label = match custom_label {
            Some(l) if !l.is_empty() => l,
            _ if muted => "Muted",
            _ => pct_str.as_str(),
        };
        self.pct_label.set_label(label);

        if let Some(old) = self.hide_source.borrow_mut().take() {
            old.remove();
        }

        let was_hidden = !self.window.is_visible();
        {
            let mut s = self.st.borrow_mut();
            s.muted = muted;
            if was_hidden {
                s.phase = OsdPhase::Open;
                s.open_elapsed = 0.0;
                s.scale.snap(0.84);
                s.scale.target = 1.0;
                s.ty.snap(14.0);
                s.ty.target = 0.0;
                s.bar_value.snap(clamped);
            } else {
                s.phase = OsdPhase::Open;
                s.scale.target = 1.0;
                s.ty.target = 0.0;
                s.bar_value.target = clamped;
            }
        }

        if was_hidden {
            self.apply_pill_transform(0.84, 14.0, 0.0);
            self.window.present();
        }
        self.bar_area.queue_draw();
        self.ensure_tick();

        // Hide after 1600ms with 130ms InCubic slide-out + scale down (`OsdPopup.qml`)
        let t = Rc::clone(self);
        let id = glib::timeout_add_local_once(std::time::Duration::from_millis(1600), move || {
            t.hide_source.borrow_mut().take();
            {
                let mut s = t.st.borrow_mut();
                if s.phase == OsdPhase::Open {
                    s.phase = OsdPhase::Closing;
                    s.close_elapsed = 0.0;
                }
            }
            t.ensure_tick();
        });
        *self.hide_source.borrow_mut() = Some(id);
    }

    fn apply_pill_transform(&self, scale: f64, ty: f64, opacity: f64) {
        let sc = crate::cairo_helpers::quantize_gpu_scale(scale, 0.75, 1.10);
        let w = PILL_W as f32;
        let h = PILL_H as f32;
        // Origin = Bottom-Center (matches `transformOrigin: Item.Bottom` in `OsdPopup.qml`)
        let xf = gtk4::gsk::Transform::new()
            .translate(&gtk4::graphene::Point::new(
                PILL_X as f32 + w * 0.5,
                PILL_Y as f32 + h + ty as f32,
            ))
            .scale(sc, sc)
            .translate(&gtk4::graphene::Point::new(-w * 0.5, -h));
        self.fixed.set_child_transform(&self.pill, Some(&xf));
        self.pill.set_opacity(opacity.clamp(0.0, 1.0));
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
        let t = Rc::clone(self);
        self.fixed.add_tick_callback(move |_, clock| {
            let now_us = clock.frame_time();
            let mut hide_now = false;
            let (sc, ty, op, bar_moved, keep_going) = {
                let mut s = t.st.borrow_mut();
                let dt = match s.last_frame_us {
                    Some(prev) => ((now_us - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                s.last_frame_us = Some(now_us);

                let morph_k = s.motion.morph_stiffness;
                let morph_d = s.motion.morph_damping_ratio;
                let pop_k = s.motion.pop_stiffness;
                let pop_d = s.motion.pop_damping_ratio;

                let bar_moving = s.bar_value.step(dt, morph_k, morph_d, 0.002);

                match s.phase {
                    OsdPhase::Hidden => {
                        s.tick_running = false;
                        (0.84, 14.0, 0.0, false, false)
                    }
                    OsdPhase::Open => {
                        s.open_elapsed += dt;
                        let p_op = (s.open_elapsed / 0.045).clamp(0.0, 1.0);
                        let op = 1.0 - (1.0 - p_op) * (1.0 - p_op); // 45ms OutQuad
                        let sc_m = s.scale.step(dt, pop_k, pop_d, 0.002);
                        let ty_m = s.ty.step(dt, pop_k, pop_d, 0.05);
                        let moving = sc_m || ty_m || bar_moving || p_op < 1.0;
                        if !moving {
                            s.tick_running = false;
                        }
                        (s.scale.val, s.ty.val, op, bar_moving, moving)
                    }
                    OsdPhase::Closing => {
                        s.close_elapsed += dt;
                        let p_t = (s.close_elapsed / 0.13).clamp(0.0, 1.0);
                        let p_op = (s.close_elapsed / 0.12).clamp(0.0, 1.0);
                        let ease_in_cubic = p_t * p_t * p_t;
                        let ease_out_quad = 1.0 - (1.0 - p_op) * (1.0 - p_op);
                        let sc = 1.0 + (0.84 - 1.0) * ease_in_cubic;
                        let ty = 14.0 * ease_in_cubic;
                        let op = (1.0 - ease_out_quad).clamp(0.0, 1.0);
                        if s.close_elapsed >= 0.13 {
                            s.phase = OsdPhase::Hidden;
                            s.tick_running = false;
                            hide_now = true;
                            (0.84, 14.0, 0.0, bar_moving, false)
                        } else {
                            (sc, ty, op, bar_moving, true)
                        }
                    }
                }
            };

            t.apply_pill_transform(sc, ty, op);
            if bar_moved {
                t.bar_area.queue_draw();
            }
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
