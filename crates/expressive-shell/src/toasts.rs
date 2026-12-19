use expressive_core::config::MotionConfig;
use expressive_core::notifications::{NotificationEntry, NotificationHandle};
use expressive_core::theme::{Palette, Rgb};
use gtk4::glib;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use libadwaita as adw;
use std::cell::{Cell, RefCell};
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

const CARD_WIDTH: f64 = 356.0;
const OVERSHOOT_PAD: f64 = 28.0;
const PAD_TOP: f64 = 8.0;
const GAP: f64 = 8.0;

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

struct ToastItem {
    id: u32,
    card: gtk4::Box,
    content_box: gtk4::Box,
    ring_area: gtk4::DrawingArea,
    remaining_ms: Rc<Cell<f64>>,
    closing: bool,
    close_elapsed: f64,
    // Animated geometry (matches `NotificationToasts.qml` spring stack)
    y: Spring,
    entry_dy: Spring,
    scale: Spring,
    opacity: Spring,
    content_opacity: Spring,
    card_h: f64,
}

struct ToastStackState {
    toasts: Vec<ToastItem>,
    stack_expanded: bool,
    stack_hovered: bool,
    suppressed: bool,
    collapse_timer: Option<glib::SourceId>,
    last_frame_us: Option<i64>,
    tick_running: bool,
    motion: MotionConfig,
}

/// Top-right M3E notification toast deck — keeps the clean v2 toast card look with ALL of
/// `NotificationToasts.qml`'s animations: pop-in spring, 3+ toast peeking deck that springs open
/// on hover, smooth slide-out dismiss, 60Hz `GdkFrameClock` Cairo countdown ring, and input-region mask.
pub struct NotificationToastsWindow {
    window: gtk4::Window,
    fixed: gtk4::Fixed,
    st: Rc<RefCell<ToastStackState>>,
    primary: Rc<Cell<Rgb>>,
    on_surface_variant: Rc<Cell<Rgb>>,
    handle: Arc<NotificationHandle>,
    rt: tokio::runtime::Handle,
}

impl NotificationToastsWindow {
    pub fn new(
        app: &adw::Application,
        palette: &Palette,
        motion: MotionConfig,
        handle: Arc<NotificationHandle>,
        rt: tokio::runtime::Handle,
        side_by_side: bool,
    ) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .application(app)
            .decorated(false)
            .build();

        window.init_layer_shell();
        window.set_namespace(Some("expressive-shade"));
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Right, true);
        window.set_margin(Edge::Top, if side_by_side { 6 } else { 38 });
        window.set_margin(Edge::Right, 0);
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::None);

        // Wrap GtkFixed in an isolating ScrolledWindow (`PolicyType::External`) so GPU child
        // transforms (`scale`, `translateX/Y`) never shift or resize the surface mid-spring!
        let fixed = gtk4::Fixed::new();
        let viewport = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .width_request((CARD_WIDTH + OVERSHOOT_PAD + 14.0) as i32)
            .height_request(640)
            .child(&fixed)
            .build();
        window.set_child(Some(&viewport));

        let st = Rc::new(RefCell::new(ToastStackState {
            toasts: Vec::new(),
            stack_expanded: false,
            stack_hovered: false,
            suppressed: false,
            collapse_timer: None,
            last_frame_us: None,
            tick_running: false,
            motion,
        }));

        let this = Rc::new(Self {
            window,
            fixed,
            st,
            primary: Rc::new(Cell::new(palette.primary_rgb)),
            on_surface_variant: Rc::new(Cell::new(Rgb::from_hex(
                &palette.on_surface_variant,
                (190, 201, 197),
            ))),
            handle,
            rt,
        });

        // Stack-wide hover detection (pauses all countdown rings + fans open 3+ toast deck)
        {
            let t = Rc::clone(&this);
            let hover = gtk4::EventControllerMotion::new();
            let t_enter = Rc::clone(&t);
            hover.connect_enter(move |_, _, _| {
                {
                    let mut s = t_enter.st.borrow_mut();
                    s.stack_hovered = true;
                    if let Some(id) = s.collapse_timer.take() {
                        id.remove();
                    }
                    if s.toasts.iter().filter(|x| !x.closing).count() > 2 {
                        s.stack_expanded = true;
                    }
                    recompute_targets(&mut s);
                }
                t_enter.ensure_tick();
            });
            let t_leave = Rc::clone(&t);
            hover.connect_leave(move |_| {
                let mut s = t_leave.st.borrow_mut();
                s.stack_hovered = false;
                if let Some(id) = s.collapse_timer.take() {
                    id.remove();
                }
                let t_cb = Rc::clone(&t_leave);
                let id = glib::timeout_add_local_once(
                    std::time::Duration::from_millis(260),
                    move || {
                        {
                            let mut s = t_cb.st.borrow_mut();
                            s.collapse_timer = None;
                            if !s.stack_hovered {
                                s.stack_expanded = false;
                                recompute_targets(&mut s);
                            }
                        }
                        t_cb.ensure_tick();
                    },
                );
                s.collapse_timer = Some(id);
            });
            this.fixed.add_controller(hover);
        }

        this
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.primary.set(palette.primary_rgb);
        self.on_surface_variant.set(Rgb::from_hex(
            &palette.on_surface_variant,
            (190, 201, 197),
        ));
        for item in &self.st.borrow().toasts {
            item.ring_area.queue_draw();
        }
    }

    /// Hide toasts while the Notifications shade is open (matches `NotificationToasts.qml` L15).
    pub fn set_suppressed(&self, suppressed: bool) {
        let mut s = self.st.borrow_mut();
        s.suppressed = suppressed;
        let should_show = !suppressed && !s.toasts.is_empty();
        drop(s);
        if should_show {
            if !self.window.is_visible() {
                self.window.present();
            }
        } else if self.window.is_visible() {
            self.window.set_visible(false);
        }
    }

    pub fn push_toast(self: &Rc<Self>, entry: &NotificationEntry) {
        // Deduplicate by id immediately if already in stack
        self.hard_remove_toast(entry.id);

        // Hard-cap total simultaneous toast widgets (including closing ones) under spam bursts
        loop {
            let excess_id = {
                let s = self.st.borrow();
                if s.toasts.len() >= 6 {
                    s.toasts
                        .iter()
                        .rev()
                        .find(|t| t.closing)
                        .or_else(|| s.toasts.last())
                        .map(|t| t.id)
                } else {
                    None
                }
            };
            if let Some(id) = excess_id {
                self.hard_remove_toast(id);
            } else {
                break;
            }
        }

        // Keep at most 4 active toasts (oldest exits cleanly)
        {
            let active_ids: Vec<u32> = self
                .st
                .borrow()
                .toasts
                .iter()
                .filter(|t| !t.closing)
                .map(|t| t.id)
                .collect();
            if active_ids.len() >= 4
                && let Some(&oldest) = active_ids.last()
            {
                self.mark_closing(oldest);
            }
        }

        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .css_classes(["toast-card"])
            .width_request(CARD_WIDTH as i32)
            .opacity(0.0)
            .build();

        let content_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .build();
        card.append(&content_box);

        let total_ms = (entry.timeout_ms.max(5000)) as f64;
        let remaining_ms = Rc::new(Cell::new(total_ms));

        let top_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();

        let app_lbl = gtk4::Label::builder()
            .label(&entry.app_name)
            .css_classes(["tile-sub"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .hexpand(true)
            .build();

        // 1:1 Cairo countdown ring around × (`NotificationToasts.qml` L401)
        let close_overlay = gtk4::Overlay::new();
        close_overlay.set_size_request(26, 26);

        let ring_area = gtk4::DrawingArea::builder()
            .content_width(26)
            .content_height(26)
            .can_target(false)
            .build();
        {
            let rem = Rc::clone(&remaining_ms);
            let prim = Rc::clone(&self.primary);
            let track_col = Rc::clone(&self.on_surface_variant);
            ring_area.set_draw_func(move |_a, cr, w, h| {
                let cx = w as f64 * 0.5;
                let cy = h as f64 * 0.5;
                let r = (cx.min(cy) - 1.6).max(2.0);
                let frac = (rem.get() / total_ms).clamp(0.0, 1.0);
                let c = prim.get();
                let tr = track_col.get();

                cr.set_line_width(1.7);
                cr.set_source_rgba(tr.r, tr.g, tr.b, 0.22);
                cr.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
                let _ = cr.stroke();

                if frac > 0.005 {
                    cr.set_source_rgba(c.r, c.g, c.b, 0.95);
                    cr.set_line_cap(gtk4::cairo::LineCap::Round);
                    let start = -std::f64::consts::FRAC_PI_2;
                    cr.arc(cx, cy, r, start, start + std::f64::consts::TAU * frac);
                    let _ = cr.stroke();
                }
            });
        }

        let x_btn = gtk4::Button::builder()
            .label("󰅖")
            .css_classes(["flat-icon", "mono"])
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        x_btn.set_cursor_from_name(Some("pointer"));
        {
            let this: Weak<Self> = Rc::downgrade(self);
            let id = entry.id;
            x_btn.connect_clicked(move |_| {
                if let Some(t) = this.upgrade() {
                    t.mark_closing(id);
                }
            });
        }

        close_overlay.set_child(Some(&ring_area));
        close_overlay.add_overlay(&x_btn);

        top_row.append(&app_lbl);
        top_row.append(&close_overlay);

        let sum_lbl = gtk4::Label::builder()
            .label(&entry.summary)
            .css_classes(["notif-summary"])
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();

        content_box.append(&top_row);
        content_box.append(&sum_lbl);

        if !entry.body.is_empty() {
            let body_lbl = gtk4::Label::builder()
                .label(&entry.body)
                .css_classes(["qs-sub"])
                .halign(gtk4::Align::Start)
                .xalign(0.0)
                .wrap(true)
                .lines(2)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .build();
            content_box.append(&body_lbl);
        }

        if !entry.actions.is_empty() {
            let act_row = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(6)
                .margin_top(4)
                .build();
            for act in &entry.actions {
                let ab = gtk4::Button::builder()
                    .label(&act.label)
                    .css_classes(["mini-chip"])
                    .build();
                ab.set_cursor_from_name(Some("pointer"));
                let h = Arc::clone(&self.handle);
                let rt = self.rt.clone();
                let this: Weak<Self> = Rc::downgrade(self);
                let id = entry.id;
                let key = act.id.clone();
                ab.connect_clicked(move |_| {
                    let h = Arc::clone(&h);
                    let key = key.clone();
                    rt.spawn(async move { h.invoke_action(id, &key).await });
                    if let Some(t) = this.upgrade() {
                        t.mark_closing(id);
                    }
                });
                act_row.append(&ab);
            }
            content_box.append(&act_row);
        }

        // Right-click anywhere on toast to smoothly dismiss
        {
            let this: Weak<Self> = Rc::downgrade(self);
            let id = entry.id;
            let rclick = gtk4::GestureClick::builder().button(3).build();
            rclick.connect_released(move |_, _, _, _| {
                if let Some(t) = this.upgrade() {
                    t.mark_closing(id);
                }
            });
            card.add_controller(rclick);
        }

        // Append FIRST so CSS (.toast-card padding/border/fonts) is attached before measuring!
        self.fixed.put(&card, OVERSHOOT_PAD, PAD_TOP);
        let (_, nat_h, _, _) = card.measure(gtk4::Orientation::Vertical, CARD_WIDTH as i32);
        let card_h = (nat_h as f64).max(68.0);

        {
            let mut s = self.st.borrow_mut();
            s.toasts.insert(
                0,
                ToastItem {
                    id: entry.id,
                    card,
                    content_box,
                    ring_area,
                    remaining_ms,
                    closing: false,
                    close_elapsed: 0.0,
                    y: Spring::new(0.0),
                    entry_dy: Spring::new(-12.0),
                    scale: Spring::new(0.78),
                    opacity: Spring::new(0.0),
                    content_opacity: Spring::new(1.0),
                    card_h,
                },
            );
            recompute_targets(&mut s);
            apply_transforms(&self.fixed, &s);
        }

        let should_show = !self.st.borrow().suppressed;
        if should_show && !self.window.is_visible() {
            self.window.present();
        }
        self.update_input_region();
        self.ensure_tick();
    }

    pub fn mark_closing(self: &Rc<Self>, id: u32) {
        let changed = {
            let mut s = self.st.borrow_mut();
            if let Some(item) = s.toasts.iter_mut().find(|t| t.id == id && !t.closing) {
                item.closing = true;
                item.close_elapsed = 0.0;
                item.scale.target = 0.84;
                item.opacity.target = 0.0;
                recompute_targets(&mut s);
                true
            } else {
                false
            }
        };
        if changed {
            self.ensure_tick();
        }
    }

    pub fn remove_toast(self: &Rc<Self>, id: u32) {
        self.mark_closing(id);
    }

    fn hard_remove_toast(&self, id: u32) {
        let mut s = self.st.borrow_mut();
        if let Some(pos) = s.toasts.iter().position(|t| t.id == id) {
            let item = s.toasts.remove(pos);
            self.fixed.remove(&item.card);
            if s.toasts.iter().filter(|x| !x.closing).count() <= 2 {
                s.stack_expanded = false;
            }
            recompute_targets(&mut s);
        }
        let empty = s.toasts.is_empty();
        drop(s);
        if empty {
            if self.window.is_visible() {
                self.window.set_visible(false);
            }
            glib::idle_add_local_once(trim_heap);
        } else {
            self.update_input_region();
        }
    }

    /// Restrict Wayland pointer input strictly to the active toast deck rect so invisible
    /// overshoot padding passes clicks through to underlying desktop windows.
    fn update_input_region(&self) {
        let Some(surface) = self.window.surface() else {
            return;
        };
        let stack_h = {
            let s = self.st.borrow();
            active_stack_height(&s)
        };
        if stack_h <= 1.0 {
            let empty = gtk4::cairo::Region::create();
            surface.set_input_region(Some(&empty));
            return;
        }
        let rect = gtk4::cairo::RectangleInt::new(
            OVERSHOOT_PAD as i32,
            PAD_TOP as i32,
            CARD_WIDTH as i32,
            (stack_h.ceil() as i32).max(1),
        );
        let region = gtk4::cairo::Region::create_rectangle(&rect);
        surface.set_input_region(Some(&region));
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
        let this = Rc::clone(self);
        self.fixed.add_tick_callback(move |_, clock| {
            let now_us = clock.frame_time();
            let mut finished_ids: Vec<u32> = Vec::new();
            let keep_going = {
                let mut s = this.st.borrow_mut();
                let dt = match s.last_frame_us {
                    Some(prev) => ((now_us - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                s.last_frame_us = Some(now_us);

                let pop_k = s.motion.pop_stiffness;
                let pop_d = s.motion.pop_damping_ratio;
                let paused = s.stack_hovered || s.stack_expanded;

                let mut any_active = false;
                let mut needs_recompute = false;

                for item in &mut s.toasts {
                    // Refresh live outer border-box height (NOTE: `card.height()` excludes
                    // CSS padding+border in GTK4, whereas `measure()` returns full outer height!)
                    let (_, nat_h, _, _) =
                        item.card.measure(gtk4::Orientation::Vertical, CARD_WIDTH as i32);
                    let outer_h = nat_h as f64;
                    if outer_h > 40.0 && (outer_h - item.card_h).abs() > 1.0 {
                        item.card_h = outer_h;
                        needs_recompute = true;
                    }

                    if item.closing {
                        item.close_elapsed += dt;
                        any_active = true;
                        if item.close_elapsed >= 0.19 {
                            finished_ids.push(item.id);
                        }
                    } else {
                        if !paused {
                            let next = (item.remaining_ms.get() - dt * 1000.0).max(0.0);
                            item.remaining_ms.set(next);
                            item.ring_area.queue_draw();
                            if next <= 0.0 {
                                item.closing = true;
                                item.close_elapsed = 0.0;
                                item.scale.target = 0.84;
                                item.opacity.target = 0.0;
                                needs_recompute = true;
                            }
                        }
                        any_active = true; // Keep clock running while any toast is alive (paused or counting)
                    }

                    item.y.step(dt, 420.0, 0.78, 0.25);
                    item.entry_dy.step(dt, pop_k, pop_d, 0.05);
                    item.scale.step(dt, pop_k, pop_d, 0.002);
                    item.opacity.step(dt, 520.0, 0.95, 0.004);
                    item.content_opacity.step(dt, 520.0, 0.95, 0.004);
                }

                if needs_recompute {
                    recompute_targets(&mut s);
                }

                apply_transforms(&this.fixed, &s);

                if !any_active || (s.toasts.is_empty() && finished_ids.is_empty()) {
                    s.tick_running = false;
                    false
                } else {
                    true
                }
            };

            for id in finished_ids {
                this.hard_remove_toast(id);
            }
            this.update_input_region();

            if keep_going && !this.st.borrow().toasts.is_empty() {
                glib::ControlFlow::Continue
            } else {
                this.st.borrow_mut().tick_running = false;
                glib::ControlFlow::Break
            }
        });
    }
}

fn active_stack_height(s: &ToastStackState) -> f64 {
    let active: Vec<&ToastItem> = s.toasts.iter().filter(|t| !t.closing).collect();
    let n = active.len();
    if n == 0 {
        return 0.0;
    }
    if s.stack_expanded || n <= 2 {
        active.iter().map(|t| t.card_h).sum::<f64>() + (n.saturating_sub(1) as f64) * GAP
    } else {
        let bottom2 = active[0].card_h + GAP + active[1].card_h;
        let peek_extra = if n >= 4 { 17.0 } else { 11.0 };
        bottom2 + peek_extra
    }
}

fn recompute_targets(s: &mut ToastStackState) {
    let expanded = s.stack_expanded;
    let active_heights: Vec<f64> = s
        .toasts
        .iter()
        .filter(|t| !t.closing)
        .map(|t| t.card_h)
        .collect();
    let bottom2 = match active_heights.len() {
        0 => 0.0,
        1 => active_heights[0],
        _ => active_heights[0] + GAP + active_heights[1],
    };

    let mut active_idx = 0usize;
    let mut y_acc = 0.0;

    for item in &mut s.toasts {
        if item.closing {
            item.scale.target = 0.84;
            item.opacity.target = 0.0;
            continue;
        }
        let is_collapsed_overflow = !expanded && active_idx >= 2;
        if !is_collapsed_overflow {
            item.y.target = y_acc;
            item.scale.target = 1.0;
            item.opacity.target = 1.0;
            item.content_opacity.target = 1.0;
        } else {
            let peek_offset = if active_idx == 2 { 10.0 } else { 16.0 };
            item.y.target = (bottom2 - item.card_h + peek_offset).max(0.0);
            item.scale.target = match active_idx {
                2 => 0.94,
                3 => 0.88,
                _ => 0.84,
            };
            item.opacity.target = match active_idx {
                2 => 0.86,
                3 => 0.45,
                _ => 0.0,
            };
            item.content_opacity.target = 0.0;
        }
        item.entry_dy.target = 0.0;
        y_acc += item.card_h + GAP;
        active_idx += 1;
    }
}

fn apply_transforms(fixed: &gtk4::Fixed, s: &ToastStackState) {
    // Reorder children so index 0 (newest) paints on top of older cards
    for item in s.toasts.iter().rev() {
        let close_x = if item.closing {
            let p = (item.close_elapsed / 0.18).clamp(0.0, 1.0);
            24.0 * p * p * p // 180ms InCubic slide right
        } else {
            0.0
        };
        let op = if item.closing {
            let p = (item.close_elapsed / 0.16).clamp(0.0, 1.0);
            (1.0 - p).clamp(0.0, 1.0)
        } else {
            item.opacity.val.clamp(0.0, 1.0)
        };

        let sc = crate::cairo_helpers::quantize_gpu_scale(item.scale.val, 0.75, 1.08);
        let w = CARD_WIDTH as f32;
        let h = item.card_h as f32;
        let tx = (OVERSHOOT_PAD + close_x) as f32;
        let ty = (PAD_TOP + item.y.val + item.entry_dy.val) as f32;

        // Transform origin = Bottom-Center (matches `transformOrigin: Item.Bottom`)
        let xf = gtk4::gsk::Transform::new()
            .translate(&gtk4::graphene::Point::new(tx + w * 0.5, ty + h))
            .scale(sc, sc)
            .translate(&gtk4::graphene::Point::new(-w * 0.5, -h));

        fixed.set_child_transform(&item.card, Some(&xf));
        item.card.set_opacity(op);
        item.card.set_visible(op > 0.01 || !item.closing);
        let content_op = item.content_opacity.val.clamp(0.0, 1.0);
        item.content_box.set_opacity(content_op);
        item.content_box.set_visible(content_op > 0.01);
    }
}
