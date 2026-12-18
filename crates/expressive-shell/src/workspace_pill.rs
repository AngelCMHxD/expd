use crate::cairo_helpers;
use expressive_core::config::MotionConfig;
use expressive_core::desktop::{self, AppCatalog};
use expressive_core::theme::{Palette, Rgb};
use expressive_core::umbriel::{self, ScratchpadSummary, UmbrielState};
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Smooth damped spring matching QML's `SpringAnimation` feel (runs on GdkFrameClock, 0% CPU at rest).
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

    /// Step spring physics with fixed-ish substeps for rock-solid stability at any refresh rate.
    /// Returns `true` if still moving.
    fn step(&mut self, dt: f64, stiffness: f64, damping_ratio: f64) -> bool {
        let diff = self.target - self.val;
        if diff.abs() < 0.04 && self.vel.abs() < 0.15 {
            self.val = self.target;
            self.vel = 0.0;
            return false;
        }
        let damping = 2.0 * damping_ratio * stiffness.sqrt();
        // Sub-step at <= 4ms so high stiffness never overshoots unstably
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

struct WsAnimSlot {
    id: String,
    index: i32,
    active: bool,
    occupied: bool,
    w: Spring,
    h: Spring,
    active_mix: Spring,
    halo_x: Spring,
    halo_alpha: Spring,
    has_focus: bool,
    win_ids: Vec<(String, String)>,
    /// Computed each frame for hit-testing & icon positioning
    left_x: f64,
    icon_widgets: Vec<gtk4::Widget>,
}

struct SpAnimSlot {
    name: String,
    app_id: String,
    visible: bool,
    w: Spring,
    vis_mix: Spring,
    left_x: f64,
    icon_widget: gtk4::Widget,
    label_widget: gtk4::Label,
}

struct PillColors {
    glass_surface: Rgb,
    glass_alpha: f64,
    glass_border: Rgb,
    glass_border_alpha: f64,
    primary: Rgb,
    primary_container: Rgb,
    on_primary_container: Rgb,
    on_surface: Rgb,
    on_surface_variant: Rgb,
    surface_highest: Rgb,
}

impl PillColors {
    fn from_palette(p: &Palette) -> Self {
        Self {
            glass_surface: Rgb::from_hex(&p.surface_container, (26, 33, 31)),
            glass_alpha: if p.dark_mode { 0.62 } else { 0.74 },
            glass_border: p.outline_variant_rgb,
            glass_border_alpha: if p.dark_mode { 0.50 } else { 0.42 },
            primary: p.primary_rgb,
            primary_container: Rgb::from_hex(&p.primary_container, (0, 80, 69)),
            on_primary_container: Rgb::from_hex(&p.on_primary_container, (156, 242, 224)),
            on_surface: p.on_surface_rgb,
            on_surface_variant: Rgb::from_hex(&p.on_surface_variant, (190, 201, 197)),
            surface_highest: Rgb::from_hex(&p.surface_container_highest, (48, 54, 52)),
        }
    }
}

struct PillState {
    ws: Vec<WsAnimSlot>,
    sp: Vec<SpAnimSlot>,
    pad_left: Spring,
    pad_right: Spring,
    total_w: Spring,
    hovered_ws: Option<usize>,
    hovered_sp: Option<usize>,
    colors: PillColors,
    last_us: i64,
    stiffness: f64,
    damping_ratio: f64,
}

impl PillState {
    fn compute_targets(&mut self) -> f64 {
        let first_active = self.ws.first().is_some_and(|w| w.active);
        let right_active = if let Some(last_sp) = self.sp.last() {
            last_sp.visible
        } else {
            self.ws.last().is_some_and(|w| w.active)
        };
        self.pad_left.target = if first_active { 2.0 } else { 9.0 };
        self.pad_right.target = if right_active { 2.0 } else { 9.0 };

        let mut target_w = self.pad_left.target + self.pad_right.target;
        for (i, w) in self.ws.iter().enumerate() {
            if i > 0 {
                target_w += 6.0;
            }
            target_w += w.w.target;
        }
        if !self.sp.is_empty() {
            if !self.ws.is_empty() {
                target_w += 6.0;
            }
            target_w += 1.0; // divider
            for sp in &self.sp {
                target_w += 6.0 + sp.w.target;
            }
        }
        self.total_w.target = target_w.max(28.0);
        self.total_w.target
    }

    fn layout_current(&mut self, canvas_w: f64) -> (f64, f64) {
        let mut inner_w = self.pad_left.val + self.pad_right.val;
        for (i, w) in self.ws.iter().enumerate() {
            if i > 0 {
                inner_w += 6.0;
            }
            inner_w += w.w.val;
        }
        if !self.sp.is_empty() {
            if !self.ws.is_empty() {
                inner_w += 6.0;
            }
            inner_w += 1.0;
            for sp in &self.sp {
                inner_w += 6.0 + sp.w.val;
            }
        }
        let pill_w = inner_w.max(28.0);
        let origin_x = ((canvas_w - pill_w) * 0.5).max(0.0);

        let mut x = origin_x + self.pad_left.val;
        for (i, w) in self.ws.iter_mut().enumerate() {
            if i > 0 {
                x += 6.0;
            }
            w.left_x = x;
            x += w.w.val;
        }
        if !self.sp.is_empty() {
            if !self.ws.is_empty() {
                x += 6.0;
            }
            x += 1.0; // divider
            for sp in self.sp.iter_mut() {
                x += 6.0;
                sp.left_x = x;
                x += sp.w.val;
            }
        }
        (origin_x, pill_w)
    }
}

/// 1:1 Subpixel-Smooth Rust + GTK4 port of `components/topbar/TopBarCenterPill.qml`:
/// - Zero layout thrashing: outer glass pill, dots, morphing active pill, and gliding focus halo
///   are painted at floating-point subpixel coordinates in one Cairo pass on GdkFrameClock.
/// - Crisp 14x14 FreeDesktop app icons sit in a synchronized `gtk4::Fixed` overlay directly centered
///   on the exact same coordinates as the gliding 18x18 focus halo.
pub struct WorkspacePill {
    pub root: gtk4::Overlay,
    canvas: gtk4::DrawingArea,
    icon_layer: gtk4::Fixed,
    state: Rc<RefCell<PillState>>,
    catalog: Rc<AppCatalog>,
    rt: tokio::runtime::Handle,
}

impl WorkspacePill {
    pub fn new(
        palette: &Palette,
        catalog: Rc<AppCatalog>,
        motion: MotionConfig,
        rt: tokio::runtime::Handle,
    ) -> Rc<Self> {
        let root = gtk4::Overlay::new();
        root.set_height_request(26);
        root.set_valign(gtk4::Align::Center);
        root.set_halign(gtk4::Align::Center);
        root.set_hexpand(false);
        root.set_cursor_from_name(Some("pointer"));

        // Match Motion.qml's snappy morphSpring feel in SI stiffness/damping
        let state = Rc::new(RefCell::new(PillState {
            ws: Vec::new(),
            sp: Vec::new(),
            pad_left: Spring::new(9.0),
            pad_right: Spring::new(9.0),
            total_w: Spring::new(80.0),
            hovered_ws: None,
            hovered_sp: None,
            colors: PillColors::from_palette(palette),
            last_us: 0,
            stiffness: motion.morph_stiffness,
            damping_ratio: motion.morph_damping_ratio,
        }));

        let canvas = gtk4::DrawingArea::builder()
            .content_width(120)
            .content_height(26)
            .hexpand(false)
            .vexpand(false)
            .build();

        let icon_layer = gtk4::Fixed::new();
        icon_layer.set_can_target(false);
        icon_layer.set_height_request(26);
        icon_layer.set_valign(gtk4::Align::Center);

        root.set_child(Some(&canvas));
        root.add_overlay(&icon_layer);

        // Subpixel Cairo renderer for outer pill + workspace dots + active pill + gliding focus halo + scratchpad pills
        {
            let st_rc = Rc::clone(&state);
            canvas.set_draw_func(move |_area, cr, width, height| {
                let mut st = st_rc.borrow_mut();
                let cw = width as f64;
                let ch = height as f64;
                let cy = ch * 0.5;
                let (origin_x, pill_w) = st.layout_current(cw);

                // 1. Outer frosted glass container (26px tall, pill radius, 1px border)
                let c = &st.colors;
                cr.set_source_rgba(
                    c.glass_surface.r,
                    c.glass_surface.g,
                    c.glass_surface.b,
                    c.glass_alpha,
                );
                cairo_helpers::rounded_rect(cr, origin_x + 0.5, 0.5, pill_w - 1.0, ch - 1.0, (ch - 1.0) * 0.5);
                let _ = cr.fill_preserve();

                cr.set_source_rgba(
                    c.glass_border.r,
                    c.glass_border.g,
                    c.glass_border.b,
                    c.glass_border_alpha,
                );
                cr.set_line_width(1.0);
                let _ = cr.stroke();

                // 2. Workspace dots & morphing active pill
                for (i, ws) in st.ws.iter().enumerate() {
                    let w = ws.w.val.max(4.0);
                    let h = ws.h.val.max(4.0);
                    let x = ws.left_x;
                    let y = cy - h * 0.5;
                    let r = (h * 0.5).min(w * 0.5);
                    let mix = ws.active_mix.val.clamp(0.0, 1.0);

                    let hovered = st.hovered_ws == Some(i) && !ws.active;
                    let (base_rgb, base_a) = if hovered {
                        (c.primary, 1.0)
                    } else if ws.occupied {
                        (c.on_surface, 0.72)
                    } else {
                        (c.on_surface_variant, 0.35)
                    };

                    let rr = base_rgb.r * (1.0 - mix) + c.primary_container.r * mix;
                    let rg = base_rgb.g * (1.0 - mix) + c.primary_container.g * mix;
                    let rb = base_rgb.b * (1.0 - mix) + c.primary_container.b * mix;
                    let ra = base_a * (1.0 - mix) + 1.0 * mix;

                    cr.set_source_rgba(rr, rg, rb, ra);
                    cairo_helpers::rounded_rect(cr, x, y, w, h, r);
                    let _ = cr.fill();

                    // Active inner visuals clipped cleanly to the morphing pill
                    if mix > 0.05 {
                        let _ = cr.save();
                        cairo_helpers::rounded_rect(cr, x, y, w, h, r);
                        cr.clip();

                        if ws.win_ids.is_empty() {
                            // Centered 6x6 empty active workspace dot
                            cr.set_source_rgba(
                                c.on_primary_container.r,
                                c.on_primary_container.g,
                                c.on_primary_container.b,
                                mix,
                            );
                            cr.arc(x + w * 0.5, cy, 3.0 * mix, 0.0, std::f64::consts::TAU);
                            let _ = cr.fill();
                        } else {
                            // Pixel-centered gliding 18x18 focus halo behind the focused app icon!
                            let ha = ws.halo_alpha.val.clamp(0.0, 1.0) * mix;
                            if ha > 0.02 {
                                let n = ws.win_ids.len();
                                let row_w = (n as f64) * 18.0 + ((n - 1) as f64) * 4.0;
                                let row_start = x + (w - row_w) * 0.5;
                                let halo_cx = row_start + ws.halo_x.val + 9.0;
                                cr.set_source_rgba(c.primary.r, c.primary.g, c.primary.b, 0.35 * ha);
                                cr.arc(halo_cx, cy, 9.0, 0.0, std::f64::consts::TAU);
                                let _ = cr.fill();
                            }
                        }

                        let _ = cr.restore();
                    }
                }

                // 3. Scratchpad divider + scratchpad chips
                if !st.sp.is_empty() {
                    if let Some(first_sp) = st.sp.first() {
                        let div_x = first_sp.left_x - 7.0;
                        cr.set_source_rgba(
                            c.glass_border.r,
                            c.glass_border.g,
                            c.glass_border.b,
                            c.glass_border_alpha,
                        );
                        cairo_helpers::rounded_rect(cr, div_x, cy - 6.0, 1.0, 12.0, 0.5);
                        let _ = cr.fill();
                    }

                    for (i, sp) in st.sp.iter().enumerate() {
                        let x = sp.left_x;
                        let w = sp.w.val.max(22.0);
                        let h = 22.0;
                        let y = cy - h * 0.5;
                        let vm = sp.vis_mix.val.clamp(0.0, 1.0);

                        if vm > 0.02 {
                            cr.set_source_rgba(
                                c.primary_container.r,
                                c.primary_container.g,
                                c.primary_container.b,
                                vm,
                            );
                            cairo_helpers::rounded_rect(cr, x, y, w, h, h * 0.5);
                            let _ = cr.fill();
                        } else if st.hovered_sp == Some(i) {
                            cr.set_source_rgba(
                                c.surface_highest.r,
                                c.surface_highest.g,
                                c.surface_highest.b,
                                0.85,
                            );
                            cairo_helpers::rounded_rect(cr, x, y, w, h, h * 0.5);
                            let _ = cr.fill();
                        }
                    }
                }
            });
        }

        // Re-sync icon transforms immediately whenever the canvas allocation width changes
        {
            let st_rc = Rc::clone(&state);
            let il = icon_layer.clone();
            canvas.connect_resize(move |_, width, _| {
                if width > 1 {
                    let mut st = st_rc.borrow_mut();
                    st.layout_current(width as f64);
                    sync_icon_positions(&st, &il);
                }
            });
        }

        // Frame-clock synchronized spring physics + exact icon placement (0% CPU when settled!)
        {
            let st_rc = Rc::clone(&state);
            let il = icon_layer.clone();
            canvas.add_tick_callback(move |area, clock| {
                let now_us = clock.frame_time();
                let mut st = st_rc.borrow_mut();
                let dt = if st.last_us > 0 {
                    ((now_us - st.last_us) as f64 / 1_000_000.0).clamp(0.001, 0.033)
                } else {
                    0.016
                };
                st.last_us = now_us;

                let k = st.stiffness;
                let dr = st.damping_ratio;
                let mut moving = false;

                moving |= st.pad_left.step(dt, k, dr);
                moving |= st.pad_right.step(dt, k, dr);
                moving |= st.total_w.step(dt, k, dr);

                for ws in st.ws.iter_mut() {
                    moving |= ws.w.step(dt, k, dr);
                    moving |= ws.h.step(dt, k, dr);
                    moving |= ws.active_mix.step(dt, k * 1.4, 0.92);
                    moving |= ws.halo_x.step(dt, k, dr);
                    moving |= ws.halo_alpha.step(dt, k * 1.4, 0.95);
                }

                for sp in st.sp.iter_mut() {
                    moving |= sp.w.step(dt, k, dr);
                    moving |= sp.vis_mix.step(dt, k * 1.3, 0.92);
                }

                // NEVER resize canvas mid-animation (avoids CenterBox re-allocation & 1-frame origin_x jumps).
                // Only trim excess headroom once all springs have fully settled!
                if !moving {
                    let settled_w = (st.total_w.target + 48.0).ceil().max(80.0) as i32;
                    if (area.content_width() - settled_w).abs() > 40 {
                        area.set_content_width(settled_w);
                    }
                }

                if moving {
                    let cw = area.width() as f64;
                    if cw > 1.0 {
                        st.layout_current(cw);
                        sync_icon_positions(&st, &il);
                        area.queue_draw();
                    }
                }

                glib::ControlFlow::Continue
            });
        }

        // Hover tracking for workspace dots & scratchpads
        let motion_ctrl = gtk4::EventControllerMotion::new();
        {
            let st_rc = Rc::clone(&state);
            let cv = canvas.clone();
            motion_ctrl.connect_motion(move |_, mx, _| {
                let mut st = st_rc.borrow_mut();
                let mut h_ws = None;
                for (i, ws) in st.ws.iter().enumerate() {
                    if mx >= ws.left_x - 3.0 && mx <= ws.left_x + ws.w.val + 3.0 {
                        h_ws = Some(i);
                        break;
                    }
                }
                let mut h_sp = None;
                if h_ws.is_none() {
                    for (i, sp) in st.sp.iter().enumerate() {
                        if mx >= sp.left_x - 2.0 && mx <= sp.left_x + sp.w.val + 2.0 {
                            h_sp = Some(i);
                            break;
                        }
                    }
                }
                if st.hovered_ws != h_ws || st.hovered_sp != h_sp {
                    st.hovered_ws = h_ws;
                    st.hovered_sp = h_sp;
                    cv.queue_draw();
                }
            });
        }
        {
            let st_rc = Rc::clone(&state);
            let cv = canvas.clone();
            motion_ctrl.connect_leave(move |_| {
                let mut st = st_rc.borrow_mut();
                if st.hovered_ws.is_some() || st.hovered_sp.is_some() {
                    st.hovered_ws = None;
                    st.hovered_sp = None;
                    cv.queue_draw();
                }
            });
        }
        canvas.add_controller(motion_ctrl);

        // Click handling: left-click inactive dot (switch), active icon (focus window), scratchpad (toggle), middle-click (overview)
        let click = gtk4::GestureClick::builder().button(0).build();
        {
            let st_rc = Rc::clone(&state);
            let rt_c = rt.clone();
            click.connect_released(move |g, _, mx, _| {
                let btn = g.current_button();
                let st = st_rc.borrow();

                if btn == 2 {
                    rt_c.spawn(async move {
                        let _ = umbriel::toggle_overview().await;
                    });
                    return;
                }
                if btn != 1 {
                    return;
                }

                // Check workspaces
                for ws in &st.ws {
                    if mx >= ws.left_x - 3.0 && mx <= ws.left_x + ws.w.val + 3.0 {
                        if !ws.active {
                            let idx = ws.index;
                            rt_c.spawn(async move {
                                let _ = umbriel::switch_workspace(idx).await;
                            });
                        } else if !ws.win_ids.is_empty() {
                            let n = ws.win_ids.len();
                            let row_w = (n as f64) * 18.0 + ((n - 1) as f64) * 4.0;
                            let row_start = ws.left_x + (ws.w.val - row_w) * 0.5;
                            let rel = mx - row_start;
                            if rel >= -2.0 {
                                let idx = ((rel / 22.0).floor() as usize).min(n - 1);
                                let win_id = ws.win_ids[idx].0.clone();
                                rt_c.spawn(async move {
                                    let _ = umbriel::focus_window(&win_id).await;
                                });
                            }
                        }
                        return;
                    }
                }

                // Check scratchpads
                for sp in &st.sp {
                    if mx >= sp.left_x - 2.0 && mx <= sp.left_x + sp.w.val + 2.0 {
                        let name = sp.name.clone();
                        rt_c.spawn(async move {
                            let _ = umbriel::toggle_scratchpad(&name).await;
                        });
                        return;
                    }
                }
            });
        }
        canvas.add_controller(click);

        // Scroll wheel cycles workspaces directly over $UMBRIEL_SOCKET
        let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
        {
            let rt_scroll = rt.clone();
            scroll.connect_scroll(move |_, _, dy| {
                let action = if dy < 0.0 {
                    "workspace-previous"
                } else {
                    "workspace-next"
                };
                rt_scroll.spawn(async move {
                    let _ = umbriel::send_action(action).await;
                });
                glib::Propagation::Stop
            });
        }
        root.add_controller(scroll);

        Rc::new(Self {
            root,
            canvas,
            icon_layer,
            state,
            catalog,
            rt,
        })
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.state.borrow_mut().colors = PillColors::from_palette(palette);
        self.canvas.queue_draw();
    }

    pub fn update(&self, umb: &UmbrielState) {
        let mut st = self.state.borrow_mut();

        // 1. Reconcile workspace slots in place
        let same_ws = st.ws.len() == umb.workspaces.len()
            && st
                .ws
                .iter()
                .zip(umb.workspaces.iter())
                .all(|(a, b)| a.id == b.id);

        if !same_ws {
            for old in st.ws.drain(..) {
                for w in old.icon_widgets {
                    self.icon_layer.remove(&w);
                }
            }
            for ws in &umb.workspaces {
                let wins = umb.windows_in_workspace(&ws.id);
                let (tw, th) = target_ws_size(ws.active, ws.occupied, wins.len());
                st.ws.push(WsAnimSlot {
                    id: ws.id.clone(),
                    index: ws.index,
                    active: ws.active,
                    occupied: ws.occupied,
                    w: Spring::new(tw),
                    h: Spring::new(th),
                    active_mix: Spring::new(if ws.active { 1.0 } else { 0.0 }),
                    halo_x: Spring::new(0.0),
                    halo_alpha: Spring::new(if ws.active && !wins.is_empty() { 1.0 } else { 0.0 }),
                    has_focus: false,
                    win_ids: Vec::new(),
                    left_x: 0.0,
                    icon_widgets: Vec::new(),
                });
            }
        }

        for (slot, ws) in st.ws.iter_mut().zip(umb.workspaces.iter()) {
            let wins = umb.windows_in_workspace(&ws.id);
            let win_sig: Vec<(String, String)> = wins
                .iter()
                .map(|w| (w.id.clone(), w.app_id.clone()))
                .collect();
            let focus_idx = wins.iter().position(|w| w.active || w.focused);

            let became_active = !slot.active && ws.active;
            slot.index = ws.index;
            slot.active = ws.active;
            slot.occupied = ws.occupied;

            let (tw, th) = target_ws_size(ws.active, ws.occupied, wins.len());
            slot.w.target = tw;
            slot.h.target = th;
            slot.active_mix.target = if ws.active { 1.0 } else { 0.0 };

            if slot.win_ids != win_sig {
                for w in slot.icon_widgets.drain(..) {
                    self.icon_layer.remove(&w);
                }
                for (_, app_id) in &win_sig {
                    let icon = build_app_icon(&self.catalog, app_id, "", 14, false);
                    icon.set_can_target(false);
                    icon.set_visible(false);
                    self.icon_layer.put(&icon, 0.0, 0.0);
                    slot.icon_widgets.push(icon);
                }
                slot.win_ids = win_sig;
            }

            if ws.active {
                if let Some(fi) = focus_idx {
                    let target_hx = (fi as f64) * 22.0;
                    if became_active || !slot.has_focus {
                        slot.halo_x.snap(target_hx);
                    } else {
                        slot.halo_x.target = target_hx;
                    }
                    slot.halo_alpha.target = 1.0;
                    slot.has_focus = true;
                } else {
                    slot.halo_alpha.target = 0.0;
                    slot.has_focus = false;
                }
            } else {
                slot.halo_alpha.target = 0.0;
                slot.has_focus = false;
            }
        }

        // 2. Reconcile scratchpads
        let sps: Vec<ScratchpadSummary> = umb.scratchpads();
        let same_sp = st.sp.len() == sps.len()
            && st.sp.iter().zip(sps.iter()).all(|(a, b)| a.name == b.name);

        if !same_sp {
            for old in st.sp.drain(..) {
                self.icon_layer.remove(&old.icon_widget);
                self.icon_layer.remove(&old.label_widget);
            }
            for sp in &sps {
                let icon = build_app_icon(&self.catalog, &sp.app_id, &sp.name, 14, sp.visible);
                icon.set_can_target(false);
                self.icon_layer.put(&icon, 0.0, 0.0);

                let cap = capitalize(&sp.name);
                let label = gtk4::Label::builder()
                    .label(&cap)
                    .css_classes(["sp-label"])
                    .can_target(false)
                    .visible(sp.visible)
                    .build();
                self.icon_layer.put(&label, 0.0, 0.0);

                let target_w = scratchpad_target_w(&cap, sp.visible);
                st.sp.push(SpAnimSlot {
                    name: sp.name.clone(),
                    app_id: sp.app_id.clone(),
                    visible: sp.visible,
                    w: Spring::new(target_w),
                    vis_mix: Spring::new(if sp.visible { 1.0 } else { 0.0 }),
                    left_x: 0.0,
                    icon_widget: icon,
                    label_widget: label,
                });
            }
        }

        for (slot, sp) in st.sp.iter_mut().zip(sps.iter()) {
            slot.visible = sp.visible;
            let cap = capitalize(&sp.name);
            slot.w.target = scratchpad_target_w(&cap, sp.visible);
            slot.vis_mix.target = if sp.visible { 1.0 } else { 0.0 };
            if slot.app_id != sp.app_id {
                slot.app_id = sp.app_id.clone();
                self.icon_layer.remove(&slot.icon_widget);
                let icon = build_app_icon(&self.catalog, &sp.app_id, &sp.name, 14, sp.visible);
                icon.set_can_target(false);
                self.icon_layer.put(&icon, 0.0, 0.0);
                slot.icon_widget = icon;
            }
        }

        let target_total = st.compute_targets();
        if !same_ws {
            let pl = st.pad_left.target;
            let pr = st.pad_right.target;
            st.pad_left.snap(pl);
            st.pad_right.snap(pr);
            st.total_w.snap(target_total);
        }

        // Only grow canvas width proactively (with +48px overshoot headroom) before spring starts;
        // never shrink mid-animation.
        let needed_w = (target_total.max(st.total_w.val) + 48.0).ceil().max(80.0) as i32;
        if self.canvas.content_width() < needed_w {
            self.canvas.set_content_width(needed_w);
        }
        let cw = self.canvas.width() as f64;
        if cw > 1.0 {
            st.layout_current(cw);
            sync_icon_positions(&st, &self.icon_layer);
        }
        drop(st);
        self.canvas.queue_draw();
        let _ = &self.rt;
    }
}

fn target_ws_size(active: bool, occupied: bool, win_count: usize) -> (f64, f64) {
    if active {
        let icons_w = if win_count > 0 {
            (win_count as f64) * 18.0 + ((win_count - 1) as f64) * 4.0
        } else {
            0.0
        };
        ((icons_w + 10.0).max(26.0), 22.0)
    } else if occupied {
        (8.0, 8.0)
    } else {
        (6.0, 6.0)
    }
}

fn scratchpad_target_w(cap_name: &str, visible: bool) -> f64 {
    if visible {
        // 14px icon + 5px gap + approx 6.5px/char + 14px padding
        (14.0 + 5.0 + (cap_name.chars().count() as f64) * 6.8 + 14.0).max(46.0)
    } else {
        22.0
    }
}

/// Synchronize every 14x14 app icon & scratchpad label via GPU subpixel `gsk::Transform`
/// (zero integer pixel snapping and zero GTK layout re-allocation during springs!).
fn sync_icon_positions(st: &PillState, fixed: &gtk4::Fixed) {
    let place_subpixel = |widget: &gtk4::Widget, x: f64, y: f64| {
        let tf = gtk4::gsk::Transform::new()
            .translate(&gtk4::graphene::Point::new(x as f32, y as f32));
        fixed.set_child_transform(widget, Some(&tf));
    };

    for ws in &st.ws {
        let mix = ws.active_mix.val.clamp(0.0, 1.0);
        let n = ws.icon_widgets.len();
        if mix < 0.08 || n == 0 {
            for w in &ws.icon_widgets {
                w.set_visible(false);
            }
            continue;
        }
        let row_w = (n as f64) * 18.0 + ((n - 1) as f64) * 4.0;
        let row_start = ws.left_x + (ws.w.val - row_w) * 0.5;
        for (idx, w) in ws.icon_widgets.iter().enumerate() {
            // 14x14 icon centered inside its 18x18 slot (+2px offset), vertically centered in 26px bar (y=6)
            let ix = row_start + (idx as f64) * 22.0 + 2.0;
            let fits = ix >= ws.left_x + 2.0 && (ix + 14.0) <= (ws.left_x + ws.w.val - 2.0);
            w.set_visible(fits);
            if fits {
                w.set_opacity(mix);
                place_subpixel(w, ix, 6.0);
            }
        }
    }

    for sp in &st.sp {
        let vm = sp.vis_mix.val.clamp(0.0, 1.0);
        sp.icon_widget.set_visible(true);
        sp.icon_widget.set_opacity(0.6 + 0.4 * vm);
        let icon_x = if vm > 0.25 {
            sp.left_x + 7.0
        } else {
            sp.left_x + (sp.w.val - 14.0) * 0.5
        };
        place_subpixel(&sp.icon_widget, icon_x, 6.0);

        let show_lbl = vm > 0.35 && sp.w.val > 36.0;
        sp.label_widget.set_visible(show_lbl);
        if show_lbl {
            sp.label_widget.set_opacity(((vm - 0.35) / 0.65).clamp(0.0, 1.0));
            place_subpixel(sp.label_widget.upcast_ref(), icon_x + 19.0, 5.0);
        }
    }
}

/// 1:1 port of `components/AppIcon.qml`.
pub fn build_app_icon(
    catalog: &AppCatalog,
    app_id: &str,
    fallback_name: &str,
    size: i32,
    selected: bool,
) -> gtk4::Widget {
    if let Some(icon_ref) = catalog.icon_for_app_id(app_id) {
        if icon_ref.starts_with('/') && std::path::Path::new(&icon_ref).exists() {
            return gtk4::Image::builder()
                .file(&icon_ref)
                .pixel_size(size)
                .width_request(size)
                .height_request(size)
                .build()
                .upcast();
        }
        if let Some(display) = gtk4::gdk::Display::default() {
            let theme = gtk4::IconTheme::for_display(&display);
            if theme.has_icon(&icon_ref) {
                return gtk4::Image::builder()
                    .icon_name(&icon_ref)
                    .pixel_size(size)
                    .width_request(size)
                    .height_request(size)
                    .build()
                    .upcast();
            }
            let stem = icon_ref
                .trim_end_matches(".png")
                .trim_end_matches(".svg")
                .trim_end_matches(".webp");
            if stem != icon_ref && theme.has_icon(stem) {
                return gtk4::Image::builder()
                    .icon_name(stem)
                    .pixel_size(size)
                    .width_request(size)
                    .height_request(size)
                    .build()
                    .upcast();
            }
        }
    }

    let display = if !fallback_name.is_empty() {
        fallback_name.to_string()
    } else {
        catalog.display_name_for_app_id(app_id)
    };
    let initial = desktop::initial_for_name(&display);
    let badge = gtk4::Box::builder()
        .width_request(size)
        .height_request(size)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .css_classes(if selected {
            vec!["app-monogram", "selected"]
        } else {
            vec!["app-monogram"]
        })
        .build();
    let lbl = gtk4::Label::builder()
        .label(&initial)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .vexpand(true)
        .build();
    badge.append(&lbl);
    badge.upcast()
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}
