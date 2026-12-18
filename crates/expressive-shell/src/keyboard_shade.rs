use expressive_core::config::MotionConfig;
use expressive_core::theme::{Palette, Rgb};
use expressive_core::umbriel::{self, UmbrielState};
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

const KB_INNER_WIDTH: f64 = 280.0; // 312px card - 2px border - 30px margins
const ROW_HEIGHT: f64 = 54.0;
const ROW_GAP: f64 = 3.0;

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

struct KbRowAnim {
    name: String,
    code: String,
    active: bool,
    r_top: Spring,
    r_bot: Spring,
    active_mix: Spring,
    hover_mix: Spring,
    scale: Spring,
}

#[derive(Clone, Copy)]
struct KbColors {
    primary: Rgb,
    on_primary: Rgb,
    surface_high: Rgb,
    surface_highest: Rgb,
    on_surface: Rgb,
}

impl KbColors {
    fn from_palette(p: &Palette) -> Self {
        Self {
            primary: p.primary_rgb,
            on_primary: p.on_primary_rgb,
            surface_high: p.surface_high_rgb,
            surface_highest: Rgb::from_hex(&p.surface_container_highest, (48, 54, 52)),
            on_surface: p.on_surface_rgb,
        }
    }
}

struct KbAnimState {
    rows: Vec<KbRowAnim>,
    cur_idx: usize,
    hovered_idx: Option<usize>,
    pressed_idx: Option<usize>,
    colors: KbColors,
    font_sans: String,
    motion: MotionConfig,
    last_frame_us: Option<i64>,
    tick_running: bool,
}

impl KbAnimState {
    fn list_height(&self) -> f64 {
        let n = self.rows.len();
        if n == 0 {
            40.0
        } else {
            n as f64 * ROW_HEIGHT + (n.saturating_sub(1) as f64) * ROW_GAP
        }
    }

    fn preferred_height(&self) -> f64 {
        // 30px margins + 30px header + 14px spacing + list + 6px safety cushion
        30.0 + 30.0 + 14.0 + self.list_height() + 6.0
    }
}

/// 1:1 port of `/home/angel/.config/quickshell/components/KeyboardShade.qml`.
///
/// Centered "Keyboard" header + settings gear + connected M3E segmented layout stack where
/// the active layout smoothly springs all four corners into a full pill (`27px`) in `@primary`
/// while inactive rows keep `22px` outer / `6px` inner radii and bounce `0.97` on press.
pub struct KeyboardShadeView {
    pub root: gtk4::Box,
    gear_icon: gtk4::DrawingArea,
    list_area: gtk4::DrawingArea,
    empty_lbl: gtk4::Label,
    rt: tokio::runtime::Handle,
    st: Rc<RefCell<KbAnimState>>,
    on_height_change: RefCell<Option<Box<dyn Fn(f64)>>>,
    last_reported_h: Cell<f64>,
}

impl KeyboardShadeView {
    pub fn new(
        rt: tokio::runtime::Handle,
        palette: &Palette,
        motion: MotionConfig,
        font_sans: &str,
        on_open_config: impl Fn() + 'static,
    ) -> Rc<Self> {
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(14)
            .margin_top(15)
            .margin_bottom(15)
            .margin_start(15)
            .margin_end(15)
            .width_request(KB_INNER_WIDTH as i32)
            .hexpand(false)
            .halign(gtk4::Align::Start)
            .build();

        let st = Rc::new(RefCell::new(KbAnimState {
            rows: Vec::new(),
            cur_idx: 0,
            hovered_idx: None,
            pressed_idx: None,
            colors: KbColors::from_palette(palette),
            font_sans: font_sans.to_string(),
            motion,
            last_frame_us: None,
            tick_running: false,
        }));

        // Centered "Keyboard" header with right-aligned 30x30 settings gear
        // Ink-centered with Cairo text_extents so the Nerd Font gear sits dead-center in its circle
        let header_overlay = gtk4::Overlay::builder()
            .width_request(KB_INNER_WIDTH as i32)
            .height_request(30)
            .build();

        let title = gtk4::Label::builder()
            .label("Keyboard")
            .css_classes(["kb-title"])
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();

        let gear_icon = gtk4::DrawingArea::builder()
            .content_width(30)
            .content_height(30)
            .can_target(false)
            .build();
        {
            let st_gear = Rc::clone(&st);
            gear_icon.set_draw_func(move |_, cr, w, h| {
                let fg = st_gear.borrow().colors.on_surface;
                cr.select_font_face(
                    "JetBrainsMono Nerd Font",
                    gtk4::cairo::FontSlant::Normal,
                    gtk4::cairo::FontWeight::Normal,
                );
                cr.set_font_size(18.0);
                if let Ok(ext) = cr.text_extents("󰒓") {
                    let tx = w as f64 * 0.5 - ext.x_bearing() - ext.width() * 0.5;
                    let ty = h as f64 * 0.5 - ext.y_bearing() - ext.height() * 0.5;
                    cr.set_source_rgb(fg.r, fg.g, fg.b);
                    cr.move_to(tx, ty);
                    let _ = cr.show_text("󰒓");
                }
            });
        }

        let gear_btn = gtk4::Button::builder()
            .child(&gear_icon)
            .css_classes(["kb-gear-btn"])
            .width_request(30)
            .height_request(30)
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Center)
            .tooltip_text("Edit Umbriel keyboard config")
            .build();
        gear_btn.set_cursor_from_name(Some("pointer"));
        gear_btn.connect_clicked(move |_| {
            on_open_config();
            let _ = std::process::Command::new("sh")
                .arg("-c")
                .arg("zed ~/.config/umbriel/config.toml || xdg-open ~/.config/umbriel/config.toml")
                .spawn();
        });

        header_overlay.set_child(Some(&title));
        header_overlay.add_overlay(&gear_btn);

        let empty_lbl = gtk4::Label::builder()
            .label("Single system keyboard layout active")
            .css_classes(["qs-sub"])
            .halign(gtk4::Align::Center)
            .margin_top(8)
            .margin_bottom(8)
            .build();

        let list_area = gtk4::DrawingArea::builder()
            .content_width(KB_INNER_WIDTH as i32)
            .content_height(114)
            .hexpand(false)
            .halign(gtk4::Align::Start)
            .visible(false)
            .build();
        list_area.set_cursor_from_name(Some("pointer"));

        root.append(&header_overlay);
        root.append(&empty_lbl);
        root.append(&list_area);

        let view = Rc::new(Self {
            root,
            gear_icon,
            list_area,
            empty_lbl,
            rt,
            st,
            on_height_change: RefCell::new(None),
            last_reported_h: Cell::new(120.0),
        });

        // Cairo Draw Handler for the M3E segmented layout stack
        {
            let st_draw = Rc::clone(&view.st);
            view.list_area.set_draw_func(move |_, cr, w, _h| {
                let s = st_draw.borrow();
                draw_keyboard_stack(cr, w as f64, &s);
            });
        }

        // Hover tracking
        {
            let v = Rc::clone(&view);
            let motion_ctrl = gtk4::EventControllerMotion::new();
            let v_move = Rc::clone(&v);
            motion_ctrl.connect_motion(move |_, _x, y| {
                let changed = {
                    let mut s = v_move.st.borrow_mut();
                    let idx = hit_test_row(y, s.rows.len());
                    if s.hovered_idx != idx {
                        s.hovered_idx = idx;
                        for (i, r) in s.rows.iter_mut().enumerate() {
                            r.hover_mix.target = if idx == Some(i) { 1.0 } else { 0.0 };
                        }
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    v_move.ensure_tick();
                }
            });
            let v_leave = Rc::clone(&v);
            motion_ctrl.connect_leave(move |_| {
                {
                    let mut s = v_leave.st.borrow_mut();
                    s.hovered_idx = None;
                    s.pressed_idx = None;
                    for r in &mut s.rows {
                        r.hover_mix.target = 0.0;
                        r.scale.target = 1.0;
                    }
                }
                v_leave.ensure_tick();
            });
            v.list_area.add_controller(motion_ctrl);
        }

        // Click + spring press bounce (`0.97`)
        {
            let v = Rc::clone(&view);
            let click = gtk4::GestureClick::new();
            let v_press = Rc::clone(&v);
            click.connect_pressed(move |_, _, _x, y| {
                {
                    let mut s = v_press.st.borrow_mut();
                    let idx = hit_test_row(y, s.rows.len());
                    s.pressed_idx = idx;
                    if let Some(i) = idx
                        && let Some(r) = s.rows.get_mut(i)
                    {
                        r.scale.target = 0.97;
                    }
                }
                v_press.ensure_tick();
            });
            let v_rel = Rc::clone(&v);
            click.connect_released(move |_, _, _x, y| {
                let action = {
                    let mut s = v_rel.st.borrow_mut();
                    let idx = hit_test_row(y, s.rows.len());
                    let pressed = s.pressed_idx.take();
                    for r in &mut s.rows {
                        r.scale.target = 1.0;
                    }
                    if idx.is_some() && idx == pressed {
                        idx.map(|target| (s.cur_idx, target, s.rows.len()))
                    } else {
                        None
                    }
                };
                if let Some((cur, target, total)) = action {
                    let rt = v_rel.rt.clone();
                    rt.spawn(async move {
                        umbriel::select_keyboard_layout(cur, target, total).await;
                    });
                }
                v_rel.ensure_tick();
            });
            v.list_area.add_controller(click);
        }

        view
    }

    pub fn set_on_height_change(&self, cb: impl Fn(f64) + 'static) {
        *self.on_height_change.borrow_mut() = Some(Box::new(cb));
    }

    pub fn preferred_height(&self) -> f64 {
        self.st.borrow().preferred_height()
    }

    pub fn update_palette(&self, palette: &Palette) {
        self.st.borrow_mut().colors = KbColors::from_palette(palette);
        self.gear_icon.queue_draw();
        self.list_area.queue_draw();
    }

    pub fn update(self: &Rc<Self>, state: &UmbrielState) {
        let layouts = &state.keyboard_layouts;
        let cur = state.current_keyboard_layout_index;
        let empty = layouts.is_empty();

        self.empty_lbl.set_visible(empty);
        self.list_area.set_visible(!empty);

        let (list_h, pref_h) = {
            let mut s = self.st.borrow_mut();
            s.cur_idx = cur;
            let same_names = s.rows.len() == layouts.len()
                && s.rows
                    .iter()
                    .zip(layouts.iter())
                    .all(|(r, name)| &r.name == name);

            let n = layouts.len();
            if same_names {
                for (i, r) in s.rows.iter_mut().enumerate() {
                    let active = i == cur;
                    let is_first = i == 0;
                    let is_last = i + 1 == n;
                    r.active = active;
                    r.r_top.target = if active {
                        27.0
                    } else if is_first {
                        22.0
                    } else {
                        6.0
                    };
                    r.r_bot.target = if active {
                        27.0
                    } else if is_last {
                        22.0
                    } else {
                        6.0
                    };
                    r.active_mix.target = if active { 1.0 } else { 0.0 };
                }
            } else {
                s.rows = layouts
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        let active = i == cur;
                        let is_first = i == 0;
                        let is_last = i + 1 == n;
                        let rt = if active {
                            27.0
                        } else if is_first {
                            22.0
                        } else {
                            6.0
                        };
                        let rb = if active {
                            27.0
                        } else if is_last {
                            22.0
                        } else {
                            6.0
                        };
                        KbRowAnim {
                            name: name.clone(),
                            code: umbriel::layout_short_code(name, layouts),
                            active,
                            r_top: Spring::new(rt),
                            r_bot: Spring::new(rb),
                            active_mix: Spring::new(if active { 1.0 } else { 0.0 }),
                            hover_mix: Spring::new(0.0),
                            scale: Spring::new(1.0),
                        }
                    })
                    .collect();
            }
            (s.list_height(), s.preferred_height())
        };

        if self.list_area.content_height() != list_h as i32 {
            self.list_area.set_content_height(list_h as i32);
        }
        self.list_area.queue_draw();

        if (pref_h - self.last_reported_h.get()).abs() > 0.5 {
            self.last_reported_h.set(pref_h);
            if let Some(cb) = self.on_height_change.borrow().as_ref() {
                cb(pref_h);
            }
        }
        self.ensure_tick();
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
        let v = Rc::clone(self);
        self.list_area.add_tick_callback(move |_, clock| {
            let now_us = clock.frame_time();
            let moving = {
                let mut s = v.st.borrow_mut();
                let dt = match s.last_frame_us {
                    Some(prev) => ((now_us - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                s.last_frame_us = Some(now_us);

                let morph_k = s.motion.morph_stiffness;
                let morph_d = s.motion.morph_damping_ratio;
                let pop_k = s.motion.pop_stiffness;
                let pop_d = s.motion.pop_damping_ratio;

                let mut any = false;
                for r in &mut s.rows {
                    any |= r.r_top.step(dt, morph_k, morph_d, 0.05);
                    any |= r.r_bot.step(dt, morph_k, morph_d, 0.05);
                    any |= r.active_mix.step(dt, 480.0, 0.95, 0.004);
                    any |= r.hover_mix.step(dt, 480.0, 0.95, 0.004);
                    any |= r.scale.step(dt, pop_k, pop_d, 0.002);
                }
                if !any {
                    s.tick_running = false;
                }
                any
            };
            v.list_area.queue_draw();
            if moving {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }
}

fn hit_test_row(y: f64, count: usize) -> Option<usize> {
    if y < 0.0 || count == 0 {
        return None;
    }
    let idx = (y / (ROW_HEIGHT + ROW_GAP)).floor() as usize;
    if idx < count {
        let local_y = y - idx as f64 * (ROW_HEIGHT + ROW_GAP);
        if local_y <= ROW_HEIGHT {
            return Some(idx);
        }
    }
    None
}

fn lerp_rgb(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    Rgb {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
    }
}

fn top_bottom_rounded_rect(
    cr: &gtk4::cairo::Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r_top: f64,
    r_bot: f64,
) {
    let max_r = (w * 0.5).min(h * 0.5);
    let rt = r_top.clamp(0.0, max_r);
    let rb = r_bot.clamp(0.0, max_r);
    cr.new_sub_path();
    cr.arc(x + w - rt, y + rt, rt, -FRAC_PI_2, 0.0);
    cr.arc(x + w - rb, y + h - rb, rb, 0.0, FRAC_PI_2);
    cr.arc(x + rb, y + h - rb, rb, FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + rt, y + rt, rt, std::f64::consts::PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

fn draw_keyboard_stack(cr: &gtk4::cairo::Context, width: f64, s: &KbAnimState) {
    let c = s.colors;
    for (i, row) in s.rows.iter().enumerate() {
        let y = i as f64 * (ROW_HEIGHT + ROW_GAP);
        let cx = width * 0.5;
        let cy = y + ROW_HEIGHT * 0.5;

        let _ = cr.save();
        let sc = row.scale.val.clamp(0.9, 1.05);
        cr.translate(cx, cy);
        cr.scale(sc, sc);
        cr.translate(-cx, -cy);

        let inactive_bg = lerp_rgb(c.surface_high, c.surface_highest, row.hover_mix.val);
        let bg = lerp_rgb(inactive_bg, c.primary, row.active_mix.val);
        let fg = lerp_rgb(c.on_surface, c.on_primary, row.active_mix.val);

        cr.set_source_rgb(bg.r, bg.g, bg.b);
        top_bottom_rounded_rect(cr, 0.0, y, width, ROW_HEIGHT, row.r_top.val, row.r_bot.val);
        let _ = cr.fill();

        // Short code column (x: 18..44, centered)
        cr.select_font_face(
            &s.font_sans,
            gtk4::cairo::FontSlant::Normal,
            gtk4::cairo::FontWeight::Bold,
        );
        cr.set_font_size(12.0);
        if let Ok(ext) = cr.text_extents(&row.code) {
            let tx = 18.0 + 13.0 - ext.x_bearing() - ext.width() * 0.5;
            let ty = cy - ext.y_bearing() - ext.height() * 0.5;
            cr.set_source_rgb(fg.r, fg.g, fg.b);
            cr.move_to(tx, ty);
            let _ = cr.show_text(&row.code);
        }

        // Full layout name (x: 58 .. width - 18, clipped cleanly)
        let name_x = 58.0;
        let max_name_w = (width - name_x - 18.0).max(20.0);
        cr.select_font_face(
            &s.font_sans,
            gtk4::cairo::FontSlant::Normal,
            if row.active {
                gtk4::cairo::FontWeight::Normal
            } else {
                gtk4::cairo::FontWeight::Bold
            },
        );
        cr.set_font_size(13.5);
        let _ = cr.save();
        cr.rectangle(name_x, y, max_name_w, ROW_HEIGHT);
        cr.clip();
        if let Ok(ext) = cr.text_extents(&row.name) {
            let ty = cy - ext.y_bearing() - ext.height() * 0.5;
            cr.set_source_rgb(fg.r, fg.g, fg.b);
            cr.move_to(name_x, ty);
            let _ = cr.show_text(&row.name);
        }
        let _ = cr.restore();

        let _ = cr.restore();
    }
}
