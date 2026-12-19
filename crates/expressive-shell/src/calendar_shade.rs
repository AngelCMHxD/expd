use crate::cairo_helpers;
use chrono::{Datelike, Local, NaiveDate};
use expressive_core::calendar::{CalendarEvent, CalendarHandle, CalendarState};
use expressive_core::config::MotionConfig;
use expressive_core::theme::{Palette, Rgb};
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const CARD_INNER_WIDTH: f64 = 290.0; // 324px card - 2px border - 2 * 16px margins
const CELL_HEIGHT: f64 = 34.0;
const ROW_SPACING: f64 = 3.0;
const COL_SPACING: f64 = 2.0;
const CIRCLE_SIZE: f64 = 32.0;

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

#[derive(Clone)]
struct CalCell {
    day: u32,
    in_month: bool,
    is_today: bool,
    col: usize,
    row: usize,
    dot_colors: Vec<Rgb>,
    scale: Spring,
    hover_mix: Spring,
}

#[derive(Clone, Copy)]
struct CalColors {
    primary: Rgb,
    on_primary: Rgb,
    primary_container: Rgb,
    on_primary_container: Rgb,
    surface_highest: Rgb,
    on_surface: Rgb,
    on_surface_variant: Rgb,
}

impl CalColors {
    fn from_palette(p: &Palette) -> Self {
        Self {
            primary: p.primary_rgb,
            on_primary: p.on_primary_rgb,
            primary_container: Rgb::from_hex(&p.primary_container, (0, 80, 69)),
            on_primary_container: Rgb::from_hex(&p.on_primary_container, (156, 242, 224)),
            surface_highest: Rgb::from_hex(&p.surface_container_highest, (48, 54, 52)),
            on_surface: p.on_surface_rgb,
            on_surface_variant: Rgb::from_hex(&p.on_surface_variant, (190, 201, 197)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AgendaPhase {
    Idle,
    Exiting,
    Entering,
}

struct AnimState {
    view_year: i32,
    view_month: u32,
    selected_day: Option<u32>,
    agenda_year: i32,
    agenda_month: u32,
    agenda_day: Option<u32>,
    cells: Vec<CalCell>,
    rows: usize,
    hovered_idx: Option<usize>,
    pressed_idx: Option<usize>,

    // Gliding selection pill springs
    pill_x: Spring,
    pill_y: Spring,
    pill_opacity: Spring,
    pill_initialized: bool,

    // Month switch slide + fade (`210ms OutCubic` / `180ms OutQuad`)
    month_anim_active: bool,
    month_anim_elapsed: f64,
    month_slide_dir: f64,

    // Agenda 2-phase sequential swipe (`110ms InCubic` out -> swap -> `170ms OutCubic` in)
    agenda_phase: AgendaPhase,
    agenda_elapsed: f64,
    agenda_dir: f64,

    // Header button & Today pill springs
    today_scale: Spring,
    today_opacity: Spring,
    today_pressed: bool,
    prev_scale: Spring,
    prev_pressed: bool,
    next_scale: Spring,
    next_pressed: bool,

    // Palette & font
    colors: CalColors,
    font_sans: String,
    motion: MotionConfig,
    cal_state: CalendarState,

    // Frame clock bookkeeping
    last_frame_us: Option<i64>,
    tick_running: bool,
    last_scroll_ms: i64,
}

impl AnimState {
    fn is_viewing_current_month(&self, today: NaiveDate) -> bool {
        self.view_year == today.year() && self.view_month == today.month()
    }

    fn effective_day(&self, today: NaiveDate) -> Option<u32> {
        if let Some(d) = self.selected_day {
            Some(d)
        } else if self.is_viewing_current_month(today) {
            Some(today.day())
        } else {
            None
        }
    }

    fn cell_center(col: usize, row: usize, grid_w: f64) -> (f64, f64) {
        let col_w = (grid_w - COL_SPACING * 6.0) / 7.0;
        let cx = col as f64 * (col_w + COL_SPACING) + col_w * 0.5;
        let cy = row as f64 * (CELL_HEIGHT + ROW_SPACING) + CELL_HEIGHT * 0.5;
        (cx, cy)
    }

    fn grid_height(&self) -> f64 {
        let r = self.rows.max(5) as f64;
        r * CELL_HEIGHT + (r - 1.0) * ROW_SPACING
    }

    fn agenda_visible(&self) -> bool {
        self.cal_state.connected || !self.cal_state.events.is_empty()
    }

    fn agenda_events(&self) -> Vec<CalendarEvent> {
        let Some(day) = self.agenda_day else {
            return Vec::new();
        };
        let Some(date) = NaiveDate::from_ymd_opt(self.agenda_year, self.agenda_month, day) else {
            return Vec::new();
        };
        let key = date.format("%Y-%m-%d").to_string();
        self.cal_state
            .events_for_date(&key)
            .into_iter()
            .take(5)
            .cloned()
            .collect()
    }

    fn agenda_header_text(&self, today: NaiveDate) -> String {
        let Some(day) = self.agenda_day else {
            return "Agenda".to_string();
        };
        let Some(date) = NaiveDate::from_ymd_opt(self.agenda_year, self.agenda_month, day) else {
            return "Agenda".to_string();
        };
        if date == today {
            "Today · Agenda".to_string()
        } else {
            format!("{} · Agenda", date.format("%a, %b %-d"))
        }
    }

    fn rebuild_cells(&mut self, today: NaiveDate, snap_pill: bool) {
        let first = NaiveDate::from_ymd_opt(self.view_year, self.view_month, 1).unwrap_or(today);
        let start_day = first.weekday().num_days_from_sunday() as usize;
        let dim = days_in_month(self.view_year, self.view_month);
        let (prev_y, prev_m) = if self.view_month == 1 {
            (self.view_year - 1, 12)
        } else {
            (self.view_year, self.view_month - 1)
        };
        let prev_dim = days_in_month(prev_y, prev_m);
        let is_cur_month = self.is_viewing_current_month(today);
        let today_d = today.day();

        let mut cells = Vec::with_capacity(42);
        // Leading days from previous month
        for i in (0..start_day).rev() {
            let idx = cells.len();
            cells.push(CalCell {
                day: prev_dim - i as u32,
                in_month: false,
                is_today: false,
                col: idx % 7,
                row: idx / 7,
                dot_colors: Vec::new(),
                scale: Spring::new(1.0),
                hover_mix: Spring::new(0.0),
            });
        }
        // Days of current view month
        for d in 1..=dim {
            let idx = cells.len();
            let key = format!("{:04}-{:02}-{:02}", self.view_year, self.view_month, d);
            let dot_colors: Vec<Rgb> = self
                .cal_state
                .events_for_date(&key)
                .into_iter()
                .take(3)
                .map(|ev| {
                    if ev.color.is_empty() {
                        self.colors.primary
                    } else {
                        Rgb::from_hex(
                            &ev.color,
                            (
                                (self.colors.primary.r * 255.0) as u8,
                                (self.colors.primary.g * 255.0) as u8,
                                (self.colors.primary.b * 255.0) as u8,
                            ),
                        )
                    }
                })
                .collect();
            cells.push(CalCell {
                day: d,
                in_month: true,
                is_today: is_cur_month && d == today_d,
                col: idx % 7,
                row: idx / 7,
                dot_colors,
                scale: Spring::new(1.0),
                hover_mix: Spring::new(0.0),
            });
        }
        // Trailing days from next month
        let mut next_d = 1u32;
        while cells.len() % 7 != 0 {
            let idx = cells.len();
            cells.push(CalCell {
                day: next_d,
                in_month: false,
                is_today: false,
                col: idx % 7,
                row: idx / 7,
                dot_colors: Vec::new(),
                scale: Spring::new(1.0),
                hover_mix: Spring::new(0.0),
            });
            next_d += 1;
        }

        // Preserve hover/press springs if the grid size didn't change and we didn't switch months
        if !snap_pill && cells.len() == self.cells.len() {
            for (new_c, old_c) in cells.iter_mut().zip(self.cells.iter()) {
                new_c.scale = old_c.scale;
                new_c.hover_mix = old_c.hover_mix;
            }
        } else {
            self.hovered_idx = None;
            self.pressed_idx = None;
        }

        self.rows = (cells.len() / 7).max(5);
        self.cells = cells;
        self.update_pill_targets(today, snap_pill || !self.pill_initialized);
        self.pill_initialized = true;
    }

    fn update_pill_targets(&mut self, today: NaiveDate, snap: bool) {
        let eff = self.effective_day(today);
        let target_cell = eff.and_then(|d| {
            self.cells
                .iter()
                .find(|c| c.in_month && c.day == d)
                .map(|c| (c.col, c.row, c.is_today))
        });

        if let Some((col, row, is_today)) = target_cell {
            let (cx, cy) = Self::cell_center(col, row, CARD_INNER_WIDTH);
            let show = self.selected_day.is_some() && !is_today;
            if snap {
                self.pill_x.snap(cx);
                self.pill_y.snap(cy);
                self.pill_opacity.snap(if show { 1.0 } else { 0.0 });
            } else {
                self.pill_x.target = cx;
                self.pill_y.target = cy;
                self.pill_opacity.target = if show { 1.0 } else { 0.0 };
            }
        } else if snap {
            self.pill_opacity.snap(0.0);
        } else {
            self.pill_opacity.target = 0.0;
        }
    }

    fn update_today_pill_targets(&mut self, today: NaiveDate, snap: bool) {
        let shown = !self.is_viewing_current_month(today);
        let target_scale = if !shown {
            0.72
        } else if self.today_pressed {
            0.92
        } else {
            1.0
        };
        let target_op = if shown { 1.0 } else { 0.0 };
        if snap {
            self.today_scale.snap(target_scale);
            self.today_opacity.snap(target_op);
        } else {
            self.today_scale.target = target_scale;
            self.today_opacity.target = target_op;
        }
    }

    fn preferred_height(&self) -> f64 {
        // Card margins: 16 top + 16 bottom = 32
        // Today banner: ~40 + spacing 10
        // Month nav: 28 + spacing 10
        // Weekday header: 15 + spacing 10
        // Day grid: grid_height()
        let mut h = 32.0 + 40.0 + 10.0 + 28.0 + 10.0 + 15.0 + 10.0 + self.grid_height();
        if self.agenda_visible() {
            // spacing 10 + divider (1 + 2 margin_top) + spacing 10 + agenda header (24) + spacing 10
            h += 10.0 + 3.0 + 10.0 + 24.0 + 10.0;
            let evs = self.agenda_events();
            if evs.is_empty() {
                h += 18.0;
            } else {
                let n = evs.len() as f64;
                // Each event card is ~46px tall (16px padding + ~15px title + 1px gap + ~14px sub), spacing 5px
                h += n * 46.0 + (n - 1.0) * 5.0;
            }
        }
        h + 6.0
    }
}

/// 1:1 port of `/home/angel/.config/quickshell/components/CalendarShade.qml`.
///
/// Features subpixel Cairo + `GdkFrameClock` springs for the gliding day selection pill,
/// per-cell hover/press bounce, `±28px` OutCubic month transitions, pop-in "Today" pill,
/// two-phase swipe-out/swipe-in agenda transitions, real event colors, and dynamic card height!
pub struct CalendarShadeView {
    pub root: gtk4::Box,
    weekday_banner_lbl: gtk4::Label,
    today_date_lbl: gtk4::Label,
    today_pill_fixed: gtk4::Fixed,
    today_btn: gtk4::Button,
    month_label: gtk4::Label,
    prev_fixed: gtk4::Fixed,
    prev_btn: gtk4::Button,
    next_fixed: gtk4::Fixed,
    next_btn: gtk4::Button,
    grid_area: gtk4::DrawingArea,
    divider: gtk4::Box,
    agenda_header_row: gtk4::Box,
    agenda_date_clip: gtk4::ScrolledWindow,
    agenda_date_fixed: gtk4::Fixed,
    agenda_date_lbl: gtk4::Label,
    sync_btn: gtk4::Button,
    agenda_list_clip: gtk4::ScrolledWindow,
    agenda_list_fixed: gtk4::Fixed,
    agenda_content_box: gtk4::Box,
    cal_handle: Rc<CalendarHandle>,
    st: Rc<RefCell<AnimState>>,
    on_height_change: Rc<RefCell<Option<Box<dyn Fn(f64)>>>>,
    last_reported_h: Cell<f64>,
}

impl CalendarShadeView {
    pub fn new(
        cal_handle: Rc<CalendarHandle>,
        palette: &Palette,
        motion: MotionConfig,
        font_sans: &str,
    ) -> Rc<Self> {
        let today = Local::now().date_naive();

        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .width_request(CARD_INNER_WIDTH as i32)
            .hexpand(false)
            .halign(gtk4::Align::Start)
            .build();

        // 1. Top Today Banner + Pop-in "Today" jump pill
        let banner_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .hexpand(true)
            .build();

        let banner_col = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(1)
            .hexpand(true)
            .build();

        let weekday_banner_lbl = gtk4::Label::builder()
            .label(&today.format("%A").to_string())
            .css_classes(["cal-weekday-banner"])
            .halign(gtk4::Align::Start)
            .build();

        let today_date_lbl = gtk4::Label::builder()
            .label(&today.format("%B %-d").to_string())
            .css_classes(["cal-today-title"])
            .halign(gtk4::Align::Start)
            .build();

        banner_col.append(&weekday_banner_lbl);
        banner_col.append(&today_date_lbl);

        let today_pill_fixed = gtk4::Fixed::new();
        let today_btn = gtk4::Button::builder()
            .label("Today")
            .css_classes(["cal-today-pill"])
            .width_request(58)
            .height_request(26)
            .sensitive(false)
            .opacity(0.0)
            .build();
        today_btn.set_cursor_from_name(Some("pointer"));
        today_pill_fixed.put(&today_btn, 2.0, 2.0);
        let today_pill_clip = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .width_request(62)
            .height_request(30)
            .valign(gtk4::Align::Center)
            .child(&today_pill_fixed)
            .build();

        banner_row.append(&banner_col);
        banner_row.append(&today_pill_clip);

        // 2. Month Navigation Header
        let nav_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(2)
            .hexpand(true)
            .build();

        let month_label = gtk4::Label::builder()
            .css_classes(["cal-month-label"])
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();

        let prev_fixed = gtk4::Fixed::builder()
            .width_request(28)
            .height_request(28)
            .build();
        let prev_btn = gtk4::Button::builder()
            .label("󰅁")
            .css_classes(["cal-nav-btn", "mono"])
            .width_request(28)
            .height_request(28)
            .build();
        prev_btn.set_cursor_from_name(Some("pointer"));
        prev_fixed.put(&prev_btn, 0.0, 0.0);

        let next_fixed = gtk4::Fixed::builder()
            .width_request(28)
            .height_request(28)
            .build();
        let next_btn = gtk4::Button::builder()
            .label("󰅂")
            .css_classes(["cal-nav-btn", "mono"])
            .width_request(28)
            .height_request(28)
            .build();
        next_btn.set_cursor_from_name(Some("pointer"));
        next_fixed.put(&next_btn, 0.0, 0.0);

        nav_row.append(&month_label);
        nav_row.append(&prev_fixed);
        nav_row.append(&next_fixed);

        // 3. Weekday headers (S M T W T F S — weekend S in alpha(primary, 0.8))
        let wd_grid = gtk4::Grid::builder()
            .column_spacing(COL_SPACING as i32)
            .column_homogeneous(true)
            .width_request(CARD_INNER_WIDTH as i32)
            .hexpand(false)
            .build();
        for (col, wd) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
            let cls = if col == 0 || col == 6 {
                "cal-wd-weekend"
            } else {
                "cal-wd"
            };
            let lbl = gtk4::Label::builder()
                .label(*wd)
                .css_classes([cls])
                .halign(gtk4::Align::Center)
                .hexpand(true)
                .build();
            wd_grid.attach(&lbl, col as i32, 0, 1, 1);
        }

        // 4. Subpixel Cairo Day Grid (gliding pill, hover/press springs, month slide, real dot colors)
        let grid_area = gtk4::DrawingArea::builder()
            .content_width(CARD_INNER_WIDTH as i32)
            .content_height(182)
            .hexpand(false)
            .halign(gtk4::Align::Start)
            .overflow(gtk4::Overflow::Hidden)
            .build();
        grid_area.set_cursor_from_name(Some("pointer"));

        // 5. Divider + Agenda header (date label slides; sync button stays stationary)
        let divider = gtk4::Box::builder()
            .css_classes(["cal-divider"])
            .height_request(1)
            .margin_top(2)
            .width_request(CARD_INNER_WIDTH as i32)
            .hexpand(false)
            .build();

        let agenda_header_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .width_request(CARD_INNER_WIDTH as i32)
            .hexpand(false)
            .build();

        // ScrolledWindow with PolicyType::External + propagate_natural_width(false) isolates
        // GtkFixed's transformed child bounds so horizontal swipes never widen the calendar grid!
        let agenda_date_fixed = gtk4::Fixed::new();
        let agenda_date_lbl = gtk4::Label::builder()
            .css_classes(["cal-agenda-header"])
            .width_request((CARD_INNER_WIDTH - 30.0) as i32)
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        agenda_date_fixed.put(&agenda_date_lbl, 0.0, 0.0);
        let agenda_date_clip = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .width_request((CARD_INNER_WIDTH - 30.0) as i32)
            .height_request(18)
            .hexpand(true)
            .valign(gtk4::Align::Center)
            .child(&agenda_date_fixed)
            .build();

        let sync_btn = gtk4::Button::builder()
            .label("󰑐")
            .css_classes(["cal-sync-btn", "mono"])
            .width_request(24)
            .height_request(24)
            .tooltip_text("Refresh Google Calendar")
            .build();
        sync_btn.set_cursor_from_name(Some("pointer"));

        agenda_header_row.append(&agenda_date_clip);
        agenda_header_row.append(&sync_btn);

        // 6. Clipped Agenda Content List (swipes out -> swaps -> swipes in without affecting width)
        let agenda_list_fixed = gtk4::Fixed::new();
        let agenda_content_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(5)
            .width_request(CARD_INNER_WIDTH as i32)
            .build();
        agenda_list_fixed.put(&agenda_content_box, 0.0, 0.0);
        let agenda_list_clip = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .width_request(CARD_INNER_WIDTH as i32)
            .hexpand(false)
            .child(&agenda_list_fixed)
            .build();

        root.append(&banner_row);
        root.append(&nav_row);
        root.append(&wd_grid);
        root.append(&grid_area);
        root.append(&divider);
        root.append(&agenda_header_row);
        root.append(&agenda_list_clip);

        let mut anim_state = AnimState {
            view_year: today.year(),
            view_month: today.month(),
            selected_day: None,
            agenda_year: today.year(),
            agenda_month: today.month(),
            agenda_day: Some(today.day()),
            cells: Vec::new(),
            rows: 5,
            hovered_idx: None,
            pressed_idx: None,
            pill_x: Spring::new(0.0),
            pill_y: Spring::new(0.0),
            pill_opacity: Spring::new(0.0),
            pill_initialized: false,
            month_anim_active: false,
            month_anim_elapsed: 0.0,
            month_slide_dir: 1.0,
            agenda_phase: AgendaPhase::Idle,
            agenda_elapsed: 0.0,
            agenda_dir: 1.0,
            today_scale: Spring::new(0.72),
            today_opacity: Spring::new(0.0),
            today_pressed: false,
            prev_scale: Spring::new(1.0),
            prev_pressed: false,
            next_scale: Spring::new(1.0),
            next_pressed: false,
            colors: CalColors::from_palette(palette),
            font_sans: font_sans.to_string(),
            motion,
            cal_state: CalendarState::default(),
            last_frame_us: None,
            tick_running: false,
            last_scroll_ms: 0,
        };
        anim_state.rebuild_cells(today, true);
        let init_h = anim_state.preferred_height();

        let st = Rc::new(RefCell::new(anim_state));

        let view = Rc::new(Self {
            root,
            weekday_banner_lbl,
            today_date_lbl,
            today_pill_fixed,
            today_btn,
            month_label,
            prev_fixed,
            prev_btn,
            next_fixed,
            next_btn,
            grid_area,
            divider,
            agenda_header_row,
            agenda_date_clip,
            agenda_date_fixed,
            agenda_date_lbl,
            sync_btn,
            agenda_list_clip,
            agenda_list_fixed,
            agenda_content_box,
            cal_handle,
            st,
            on_height_change: Rc::new(RefCell::new(None)),
            last_reported_h: Cell::new(init_h),
        });

        // Cairo Draw Handler for the entire Day Grid
        {
            let st_draw = Rc::clone(&view.st);
            view.grid_area.set_draw_func(move |_, cr, w, h| {
                let s = st_draw.borrow();
                draw_day_grid(cr, w as f64, h as f64, &s);
            });
        }

        // Pointer Hover on Day Grid
        {
            let v = Rc::clone(&view);
            let motion_ctrl = gtk4::EventControllerMotion::new();
            let v_move = Rc::clone(&v);
            motion_ctrl.connect_motion(move |_, x, y| {
                let changed = {
                    let mut s = v_move.st.borrow_mut();
                    let w = v_move.grid_area.width().max(1) as f64;
                    let idx = hit_test_cell(x, y, w, s.cells.len());
                    if s.hovered_idx != idx {
                        s.hovered_idx = idx;
                        let pressed_idx = s.pressed_idx;
                        for (i, c) in s.cells.iter_mut().enumerate() {
                            let hovered = idx == Some(i);
                            let pressed = pressed_idx == Some(i) && hovered;
                            c.hover_mix.target = if hovered { 1.0 } else { 0.0 };
                            c.scale.target = if pressed {
                                0.88
                            } else if hovered {
                                1.08
                            } else {
                                1.0
                            };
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
                    for c in &mut s.cells {
                        c.hover_mix.target = 0.0;
                        c.scale.target = 1.0;
                    }
                }
                v_leave.ensure_tick();
            });
            v.grid_area.add_controller(motion_ctrl);
        }

        // Pointer Press/Release on Day Grid
        {
            let v = Rc::clone(&view);
            let click = gtk4::GestureClick::new();
            let v_press = Rc::clone(&v);
            click.connect_pressed(move |_, _, x, y| {
                {
                    let mut s = v_press.st.borrow_mut();
                    let w = v_press.grid_area.width().max(1) as f64;
                    let idx = hit_test_cell(x, y, w, s.cells.len());
                    s.pressed_idx = idx;
                    if let Some(i) = idx
                        && let Some(c) = s.cells.get_mut(i)
                    {
                        c.scale.target = 0.88;
                    }
                }
                v_press.ensure_tick();
            });
            let v_rel = Rc::clone(&v);
            click.connect_released(move |_, _, x, y| {
                let action = {
                    let mut s = v_rel.st.borrow_mut();
                    let w = v_rel.grid_area.width().max(1) as f64;
                    let idx = hit_test_cell(x, y, w, s.cells.len());
                    let pressed = s.pressed_idx.take();
                    let hovered_idx = s.hovered_idx;
                    for (i, c) in s.cells.iter_mut().enumerate() {
                        c.scale.target = if hovered_idx == Some(i) { 1.08 } else { 1.0 };
                    }
                    if idx.is_some() && idx == pressed {
                        idx.and_then(|i| s.cells.get(i).map(|c| (c.in_month, c.day)))
                    } else {
                        None
                    }
                };
                if let Some((in_month, day)) = action {
                    if in_month {
                        v_rel.select_day(day);
                    } else {
                        v_rel.step_month(if day > 15 { -1 } else { 1 });
                    }
                } else {
                    v_rel.ensure_tick();
                }
            });
            v.grid_area.add_controller(click);
        }

        // Mouse Wheel to step months (matches `WheelHandler` in `CalendarShade.qml`)
        {
            let v = Rc::clone(&view);
            let scroll =
                gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
            scroll.connect_scroll(move |_, _, dy| {
                let now_ms = glib::monotonic_time() / 1000;
                let allow = {
                    let mut s = v.st.borrow_mut();
                    if now_ms - s.last_scroll_ms > 180 {
                        s.last_scroll_ms = now_ms;
                        true
                    } else {
                        false
                    }
                };
                if allow && dy.abs() > 0.05 {
                    v.step_month(if dy < 0.0 { -1 } else { 1 });
                }
                glib::Propagation::Stop
            });
            view.root.add_controller(scroll);
        }

        // Press bounce for Prev / Next / Today buttons
        {
            let v = Rc::clone(&view);
            let press = gtk4::GestureClick::new();
            press.set_propagation_phase(gtk4::PropagationPhase::Capture);
            let v1 = Rc::clone(&v);
            press.connect_pressed(move |_, _, _, _| {
                {
                    let mut s = v1.st.borrow_mut();
                    s.prev_pressed = true;
                    s.prev_scale.target = 0.88;
                }
                v1.ensure_tick();
            });
            let v2 = Rc::clone(&v);
            press.connect_released(move |_, _, _, _| {
                {
                    let mut s = v2.st.borrow_mut();
                    s.prev_pressed = false;
                    s.prev_scale.target = 1.0;
                }
                v2.ensure_tick();
            });
            v.prev_btn.add_controller(press);

            let v_click = Rc::clone(&v);
            v.prev_btn.connect_clicked(move |_| v_click.step_month(-1));
        }
        {
            let v = Rc::clone(&view);
            let press = gtk4::GestureClick::new();
            press.set_propagation_phase(gtk4::PropagationPhase::Capture);
            let v1 = Rc::clone(&v);
            press.connect_pressed(move |_, _, _, _| {
                {
                    let mut s = v1.st.borrow_mut();
                    s.next_pressed = true;
                    s.next_scale.target = 0.88;
                }
                v1.ensure_tick();
            });
            let v2 = Rc::clone(&v);
            press.connect_released(move |_, _, _, _| {
                {
                    let mut s = v2.st.borrow_mut();
                    s.next_pressed = false;
                    s.next_scale.target = 1.0;
                }
                v2.ensure_tick();
            });
            v.next_btn.add_controller(press);

            let v_click = Rc::clone(&v);
            v.next_btn.connect_clicked(move |_| v_click.step_month(1));
        }
        {
            let v = Rc::clone(&view);
            let press = gtk4::GestureClick::new();
            press.set_propagation_phase(gtk4::PropagationPhase::Capture);
            let v1 = Rc::clone(&v);
            press.connect_pressed(move |_, _, _, _| {
                {
                    let mut s = v1.st.borrow_mut();
                    s.today_pressed = true;
                    s.today_scale.target = 0.92;
                }
                v1.ensure_tick();
            });
            let v2 = Rc::clone(&v);
            press.connect_released(move |_, _, _, _| {
                let today = Local::now().date_naive();
                {
                    let mut s = v2.st.borrow_mut();
                    s.today_pressed = false;
                    s.update_today_pill_targets(today, false);
                }
                v2.ensure_tick();
            });
            v.today_btn.add_controller(press);

            let v_click = Rc::clone(&v);
            v.today_btn.connect_clicked(move |_| v_click.jump_to_today());
        }
        {
            let ch = Rc::clone(&view.cal_handle);
            view.sync_btn.connect_clicked(move |_| ch.refresh_now());
        }

        view.apply_today_pill_transform(0.72, 0.0);
        view.sync_static_labels(today);
        view.rebuild_agenda_dom(today);
        view
    }

    pub fn set_on_height_change(&self, cb: impl Fn(f64) + 'static) {
        *self.on_height_change.borrow_mut() = Some(Box::new(cb));
    }

    pub fn preferred_height(&self) -> f64 {
        self.st.borrow().preferred_height()
    }

    pub fn update_palette(self: &Rc<Self>, palette: &Palette) {
        let today = Local::now().date_naive();
        {
            let mut s = self.st.borrow_mut();
            s.colors = CalColors::from_palette(palette);
            s.rebuild_cells(today, false);
        }
        self.rebuild_agenda_dom(today);
        self.grid_area.queue_draw();
    }

    pub fn update(self: &Rc<Self>, state: &CalendarState) {
        let today = Local::now().date_naive();
        let syncing = state.syncing;
        {
            let mut s = self.st.borrow_mut();
            s.cal_state = state.clone();
            s.rebuild_cells(today, false);
        }
        if syncing {
            self.sync_btn.add_css_class("syncing");
        } else {
            self.sync_btn.remove_css_class("syncing");
        }
        self.rebuild_agenda_dom(today);
        self.grid_area.queue_draw();
        self.notify_height_if_changed();
    }

    /// Matches `onIsOpenChanged` in `CalendarShade.qml`: reset to today's month & refresh.
    pub fn reset_on_open(self: &Rc<Self>) {
        let today = Local::now().date_naive();
        {
            let mut s = self.st.borrow_mut();
            s.view_year = today.year();
            s.view_month = today.month();
            s.selected_day = None;
            s.agenda_year = today.year();
            s.agenda_month = today.month();
            s.agenda_day = Some(today.day());
            s.month_anim_active = false;
            s.agenda_phase = AgendaPhase::Idle;
            s.rebuild_cells(today, true);
            s.update_today_pill_targets(today, true);
        }
        self.sync_static_labels(today);
        self.apply_agenda_transform(0.0, 1.0);
        self.apply_today_pill_transform(0.72, 0.0);
        self.rebuild_agenda_dom(today);
        self.last_reported_h.set(self.preferred_height());
        self.grid_area.queue_draw();
        self.cal_handle.refresh_now();
    }

    pub fn step_month(self: &Rc<Self>, delta: i32) {
        let today = Local::now().date_naive();
        let dir = if delta >= 0 { 1.0 } else { -1.0 };
        {
            let mut s = self.st.borrow_mut();
            let mut m = s.view_month as i32 + delta;
            let mut y = s.view_year;
            if m < 1 {
                m = 12;
                y -= 1;
            } else if m > 12 {
                m = 1;
                y += 1;
            }
            s.view_year = y;
            s.view_month = m as u32;
            s.selected_day = None;
            s.month_slide_dir = dir;
            s.month_anim_active = true;
            s.month_anim_elapsed = 0.0;
            s.agenda_dir = dir;
            s.agenda_phase = AgendaPhase::Exiting;
            s.agenda_elapsed = 0.0;
            s.rebuild_cells(today, true);
            s.update_today_pill_targets(today, false);
        }
        self.sync_static_labels(today);
        self.notify_height_if_changed();
        self.ensure_tick();
    }

    pub fn jump_to_today(self: &Rc<Self>) {
        let today = Local::now().date_naive();
        {
            let mut s = self.st.borrow_mut();
            let cur_val = s.view_year * 12 + s.view_month as i32;
            let now_val = today.year() * 12 + today.month() as i32;
            let dir = if now_val >= cur_val { 1.0 } else { -1.0 };
            s.view_year = today.year();
            s.view_month = today.month();
            s.selected_day = None;
            s.month_slide_dir = dir;
            s.month_anim_active = true;
            s.month_anim_elapsed = 0.0;
            s.agenda_dir = dir;
            s.agenda_phase = AgendaPhase::Exiting;
            s.agenda_elapsed = 0.0;
            s.rebuild_cells(today, true);
            s.update_today_pill_targets(today, false);
        }
        self.sync_static_labels(today);
        self.notify_height_if_changed();
        self.ensure_tick();
    }

    pub fn select_day(self: &Rc<Self>, day: u32) {
        let today = Local::now().date_naive();
        {
            let mut s = self.st.borrow_mut();
            let prev = s.effective_day(today);
            let next = if s.selected_day == Some(day) {
                None
            } else {
                Some(day)
            };
            let target = next.or_else(|| {
                if s.is_viewing_current_month(today) {
                    Some(today.day())
                } else {
                    None
                }
            });
            let dir = match (prev, target) {
                (Some(p), Some(t)) if t != p => {
                    if t > p {
                        1.0
                    } else {
                        -1.0
                    }
                }
                _ => 1.0,
            };
            s.selected_day = next;
            s.update_pill_targets(today, false);
            s.agenda_dir = dir;
            s.agenda_phase = AgendaPhase::Exiting;
            s.agenda_elapsed = 0.0;
        }
        self.ensure_tick();
    }

    fn sync_static_labels(&self, today: NaiveDate) {
        let s = self.st.borrow();
        self.weekday_banner_lbl
            .set_label(&today.format("%A").to_string());
        self.today_date_lbl
            .set_label(&today.format("%B %-d").to_string());
        let first = NaiveDate::from_ymd_opt(s.view_year, s.view_month, 1).unwrap_or(today);
        self.month_label
            .set_label(&first.format("%B %Y").to_string());
        let gh = s.grid_height() as i32;
        if self.grid_area.content_height() != gh {
            self.grid_area.set_content_height(gh);
        }
        let show_today = !s.is_viewing_current_month(today);
        self.today_btn.set_sensitive(show_today);
    }

    fn rebuild_agenda_dom(&self, today: NaiveDate) {
        let (visible, header_txt, evs, primary) = {
            let s = self.st.borrow();
            (
                s.agenda_visible(),
                s.agenda_header_text(today),
                s.agenda_events(),
                s.colors.primary,
            )
        };

        self.divider.set_visible(visible);
        self.agenda_header_row.set_visible(visible);
        self.agenda_date_clip.set_visible(visible);
        self.agenda_list_clip.set_visible(visible);
        if !visible {
            return;
        }

        self.agenda_date_lbl.set_label(&header_txt);

        while let Some(child) = self.agenda_content_box.first_child() {
            self.agenda_content_box.remove(&child);
        }

        if evs.is_empty() {
            let empty = gtk4::Label::builder()
                .label("No events scheduled")
                .css_classes(["cal-agenda-empty"])
                .halign(gtk4::Align::Start)
                .xalign(0.0)
                .build();
            self.agenda_content_box.append(&empty);
            self.agenda_list_clip.set_height_request(20);
        } else {
            let count = evs.len();
            for ev in evs {
                let card = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Horizontal)
                    .spacing(8)
                    .css_classes(["cal-event-card"])
                    .width_request(CARD_INNER_WIDTH as i32)
                    .build();

                // Left 3px rounded vertical accent bar in the event's real color
                let bar_rgb = if ev.color.is_empty() {
                    primary
                } else {
                    Rgb::from_hex(
                        &ev.color,
                        (
                            (primary.r * 255.0) as u8,
                            (primary.g * 255.0) as u8,
                            (primary.b * 255.0) as u8,
                        ),
                    )
                };
                let bar = gtk4::DrawingArea::builder()
                    .content_width(3)
                    .vexpand(true)
                    .build();
                bar.set_draw_func(move |_, cr, w, h| {
                    cr.set_source_rgb(bar_rgb.r, bar_rgb.g, bar_rgb.b);
                    cairo_helpers::rounded_rect(cr, 0.0, 0.0, w as f64, h as f64, 1.5);
                    let _ = cr.fill();
                });

                let text_col = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Vertical)
                    .spacing(1)
                    .hexpand(true)
                    .valign(gtk4::Align::Center)
                    .build();

                let title_lbl = gtk4::Label::builder()
                    .label(&ev.summary)
                    .css_classes(["cal-event-title"])
                    .xalign(0.0)
                    .ellipsize(gtk4::pango::EllipsizeMode::End)
                    .hexpand(true)
                    .build();

                let time_part = if ev.all_day || ev.time.is_empty() {
                    "All day"
                } else {
                    ev.time.as_str()
                };
                let sub_txt = if ev.location.is_empty() {
                    time_part.to_string()
                } else {
                    format!("{time_part} · {}", ev.location)
                };
                let sub_lbl = gtk4::Label::builder()
                    .label(&sub_txt)
                    .css_classes(["cal-event-sub"])
                    .xalign(0.0)
                    .ellipsize(gtk4::pango::EllipsizeMode::End)
                    .hexpand(true)
                    .build();

                text_col.append(&title_lbl);
                text_col.append(&sub_lbl);

                card.append(&bar);
                card.append(&text_col);
                self.agenda_content_box.append(&card);
            }
            let h = count as i32 * 46 + (count as i32 - 1) * 5;
            self.agenda_list_clip.set_height_request(h);
        }
    }

    fn apply_agenda_transform(&self, tx: f64, opacity: f64) {
        let xf = gtk4::gsk::Transform::new()
            .translate(&gtk4::graphene::Point::new(tx as f32, 0.0));
        self.agenda_date_fixed
            .set_child_transform(&self.agenda_date_lbl, Some(&xf));
        self.agenda_date_lbl.set_opacity(opacity.clamp(0.0, 1.0));
        self.agenda_list_fixed
            .set_child_transform(&self.agenda_content_box, Some(&xf));
        self.agenda_content_box.set_opacity(opacity.clamp(0.0, 1.0));
    }

    fn apply_today_pill_transform(&self, scale: f64, opacity: f64) {
        let w = 58.0f32;
        let h = 26.0f32;
        let sc = crate::cairo_helpers::quantize_gpu_scale(scale, 0.50, 1.15);
        let xf = gtk4::gsk::Transform::new()
            .translate(&gtk4::graphene::Point::new(2.0 + w * 0.5, 2.0 + h * 0.5))
            .scale(sc, sc)
            .translate(&gtk4::graphene::Point::new(-w * 0.5, -h * 0.5));
        self.today_pill_fixed
            .set_child_transform(&self.today_btn, Some(&xf));
        let op = opacity.clamp(0.0, 1.0);
        self.today_btn.set_opacity(op);
        self.today_btn.set_visible(op > 0.01);
    }

    fn apply_nav_scale(fixed: &gtk4::Fixed, btn: &gtk4::Button, scale: f64) {
        let sc = crate::cairo_helpers::quantize_gpu_scale(scale, 0.75, 1.10);
        let xf = gtk4::gsk::Transform::new()
            .translate(&gtk4::graphene::Point::new(14.0, 14.0))
            .scale(sc, sc)
            .translate(&gtk4::graphene::Point::new(-14.0, -14.0));
        fixed.set_child_transform(btn, Some(&xf));
    }

    fn notify_height_if_changed(&self) {
        let h = self.st.borrow().preferred_height();
        if (h - self.last_reported_h.get()).abs() > 0.5 {
            self.last_reported_h.set(h);
            if let Some(cb) = self.on_height_change.borrow().as_ref() {
                cb(h);
            }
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
        let v = Rc::clone(self);
        self.grid_area.add_tick_callback(move |_, clock| {
            let now_us = clock.frame_time();
            let mut swap_agenda_now = false;
            let mut agenda_tx = 0.0;
            let mut agenda_op = 1.0;
            let mut apply_agenda = false;
            let (today_sc, today_op, prev_sc, next_sc, still_moving) = {
                let mut s = v.st.borrow_mut();
                let dt = match s.last_frame_us {
                    Some(prev) => ((now_us - prev) as f64 / 1_000_000.0).clamp(0.001, 0.05),
                    None => 1.0 / 60.0,
                };
                s.last_frame_us = Some(now_us);

                let morph_k = s.motion.morph_stiffness;
                let morph_d = s.motion.morph_damping_ratio;
                let spatial_k = s.motion.pop_stiffness;
                let spatial_d = s.motion.pop_damping_ratio;

                let mut moving = false;

                // 1. Gliding selection pill
                moving |= s.pill_x.step(dt, morph_k, morph_d, 0.05);
                moving |= s.pill_y.step(dt, morph_k, morph_d, 0.05);
                moving |= s.pill_opacity.step(dt, 480.0, 0.92, 0.004);

                // 2. Per-cell hover & press springs
                for c in &mut s.cells {
                    moving |= c.scale.step(dt, spatial_k, spatial_d, 0.002);
                    moving |= c.hover_mix.step(dt, 480.0, 0.95, 0.004);
                }

                // 3. Header Today pill + Prev/Next springs
                moving |= s.today_scale.step(dt, spatial_k, spatial_d, 0.002);
                moving |= s.today_opacity.step(dt, 480.0, 0.95, 0.004);
                moving |= s.prev_scale.step(dt, spatial_k, spatial_d, 0.002);
                moving |= s.next_scale.step(dt, spatial_k, spatial_d, 0.002);

                // 4. Month slide + fade (`210ms OutCubic` / `180ms OutQuad`)
                if s.month_anim_active {
                    s.month_anim_elapsed += dt;
                    if s.month_anim_elapsed >= 0.21 {
                        s.month_anim_active = false;
                        s.month_anim_elapsed = 0.21;
                    } else {
                        moving = true;
                    }
                }

                // 5. Two-phase Agenda Swipe (`110ms InCubic` out -> swap -> `170ms OutCubic` in)
                match s.agenda_phase {
                    AgendaPhase::Idle => {}
                    AgendaPhase::Exiting => {
                        s.agenda_elapsed += dt;
                        let p_x = (s.agenda_elapsed / 0.11).clamp(0.0, 1.0);
                        let p_op = (s.agenda_elapsed / 0.10).clamp(0.0, 1.0);
                        agenda_tx = -s.agenda_dir * 24.0 * (p_x * p_x * p_x); // InCubic
                        agenda_op = 1.0 - (p_op * p_op); // InQuad
                        apply_agenda = true;
                        if s.agenda_elapsed >= 0.11 {
                            let today = Local::now().date_naive();
                            s.agenda_year = s.view_year;
                            s.agenda_month = s.view_month;
                            s.agenda_day = s.effective_day(today);
                            s.agenda_phase = AgendaPhase::Entering;
                            s.agenda_elapsed = 0.0;
                            agenda_tx = s.agenda_dir * 24.0;
                            agenda_op = 0.0;
                            swap_agenda_now = true;
                        }
                        moving = true;
                    }
                    AgendaPhase::Entering => {
                        s.agenda_elapsed += dt;
                        let p_x = (s.agenda_elapsed / 0.17).clamp(0.0, 1.0);
                        let p_op = (s.agenda_elapsed / 0.16).clamp(0.0, 1.0);
                        let inv_x = 1.0 - p_x;
                        let ease_out_cubic = 1.0 - inv_x * inv_x * inv_x;
                        let inv_op = 1.0 - p_op;
                        let ease_out_quad = 1.0 - inv_op * inv_op;
                        agenda_tx = s.agenda_dir * 24.0 * (1.0 - ease_out_cubic);
                        agenda_op = ease_out_quad;
                        apply_agenda = true;
                        if s.agenda_elapsed >= 0.17 {
                            s.agenda_phase = AgendaPhase::Idle;
                            agenda_tx = 0.0;
                            agenda_op = 1.0;
                        } else {
                            moving = true;
                        }
                    }
                }

                if !moving {
                    s.tick_running = false;
                }
                (
                    s.today_scale.val,
                    s.today_opacity.val,
                    s.prev_scale.val,
                    s.next_scale.val,
                    moving,
                )
            };

            if swap_agenda_now {
                let today = Local::now().date_naive();
                v.rebuild_agenda_dom(today);
                v.notify_height_if_changed();
            }
            if apply_agenda {
                v.apply_agenda_transform(agenda_tx, agenda_op);
            }
            v.apply_today_pill_transform(today_sc, today_op);
            Self::apply_nav_scale(&v.prev_fixed, &v.prev_btn, prev_sc);
            Self::apply_nav_scale(&v.next_fixed, &v.next_btn, next_sc);
            v.grid_area.queue_draw();

            if still_moving {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }
}

fn hit_test_cell(x: f64, y: f64, grid_w: f64, cell_count: usize) -> Option<usize> {
    if x < 0.0 || y < 0.0 || grid_w <= 1.0 {
        return None;
    }
    let col_w = (grid_w - COL_SPACING * 6.0) / 7.0;
    let col = (x / (col_w + COL_SPACING)).floor() as isize;
    let row = (y / (CELL_HEIGHT + ROW_SPACING)).floor() as isize;
    if !(0..7).contains(&col) || row < 0 {
        return None;
    }
    let idx = (row as usize) * 7 + (col as usize);
    if idx < cell_count {
        Some(idx)
    } else {
        None
    }
}

fn draw_day_grid(cr: &gtk4::cairo::Context, width: f64, _height: f64, s: &AnimState) {
    let c = s.colors;

    // Month slide offset & opacity (`210ms OutCubic` / `180ms OutQuad`)
    let (slide_x, grid_alpha) = if s.month_anim_active {
        let px = (s.month_anim_elapsed / 0.21).clamp(0.0, 1.0);
        let po = (s.month_anim_elapsed / 0.18).clamp(0.0, 1.0);
        let ease_x = 1.0 - (1.0 - px).powi(3);
        let ease_o = 1.0 - (1.0 - po).powi(2);
        (s.month_slide_dir * 28.0 * (1.0 - ease_x), ease_o)
    } else {
        (0.0, 1.0)
    };

    // 1. Gliding Selection Pill (z: 0, behind day cells — `32x32`, `radius: 11px`, `primaryContainer`)
    if s.pill_opacity.val > 0.01 {
        let pill_a = (s.pill_opacity.val * grid_alpha).clamp(0.0, 1.0);
        let px = s.pill_x.val + slide_x - CIRCLE_SIZE * 0.5;
        let py = s.pill_y.val - CIRCLE_SIZE * 0.5;
        cr.set_source_rgba(
            c.primary_container.r,
            c.primary_container.g,
            c.primary_container.b,
            pill_a,
        );
        cairo_helpers::rounded_rect(cr, px, py, CIRCLE_SIZE, CIRCLE_SIZE, 11.0);
        let _ = cr.fill();
    }

    // 2. Day cells (circles, numbers, real-colored event dots)
    for cell in &s.cells {
        let (cx, cy) = AnimState::cell_center(cell.col, cell.row, width);
        let draw_cx = cx + slide_x;
        let is_selected = cell.in_month && s.selected_day == Some(cell.day) && !cell.is_today;

        let _ = cr.save();
        cr.translate(draw_cx, cy);
        let sc = cell.scale.val.clamp(0.7, 1.25);
        cr.scale(sc, sc);

        // Background circle: Today (solid primary) OR hover circle (surfaceContainerHighest)
        if cell.is_today {
            cr.set_source_rgba(c.primary.r, c.primary.g, c.primary.b, grid_alpha);
            cr.arc(0.0, 0.0, CIRCLE_SIZE * 0.5, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        } else if !is_selected && cell.hover_mix.val > 0.01 {
            cr.set_source_rgba(
                c.surface_highest.r,
                c.surface_highest.g,
                c.surface_highest.b,
                (cell.hover_mix.val * grid_alpha).clamp(0.0, 1.0),
            );
            cr.arc(0.0, 0.0, CIRCLE_SIZE * 0.5, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }

        // Day number text (shifts -2px up when event dots exist)
        let (tr, tg, tb, ta) = if cell.is_today {
            (c.on_primary.r, c.on_primary.g, c.on_primary.b, 1.0)
        } else if is_selected {
            (
                c.on_primary_container.r,
                c.on_primary_container.g,
                c.on_primary_container.b,
                1.0,
            )
        } else if cell.in_month {
            let alpha = if cell.col == 0 || cell.col == 6 {
                0.82
            } else {
                1.0
            };
            (c.on_surface.r, c.on_surface.g, c.on_surface.b, alpha)
        } else {
            (
                c.on_surface_variant.r,
                c.on_surface_variant.g,
                c.on_surface_variant.b,
                0.34,
            )
        };

        let weight = if cell.is_today || is_selected {
            gtk4::cairo::FontWeight::Bold
        } else {
            gtk4::cairo::FontWeight::Normal
        };
        cr.select_font_face(&s.font_sans, gtk4::cairo::FontSlant::Normal, weight);
        cr.set_font_size(11.5);
        let txt = cell.day.to_string();
        if let Ok(ext) = cr.text_extents(&txt) {
            let y_off = if cell.dot_colors.is_empty() { 0.0 } else { -2.0 };
            let tx = -ext.x_bearing() - ext.width() * 0.5;
            let ty = -ext.y_bearing() - ext.height() * 0.5 + y_off;
            cr.set_source_rgba(tr, tg, tb, ta * grid_alpha);
            cr.move_to(tx, ty);
            let _ = cr.show_text(&txt);
        }

        // Colored event dots under the day number (up to 3, 4x4 circles, 2px spacing)
        if !cell.dot_colors.is_empty() {
            let count = cell.dot_colors.len().min(3);
            let total_w = count as f64 * 4.0 + (count as f64 - 1.0) * 2.0;
            let start_x = -total_w * 0.5 + 2.0;
            let dot_y = CIRCLE_SIZE * 0.5 - 5.0; // bottomMargin: 3 + radius 2
            for (i, dot_rgb) in cell.dot_colors.iter().take(3).enumerate() {
                let rgb = if cell.is_today {
                    c.on_primary
                } else {
                    *dot_rgb
                };
                cr.set_source_rgba(rgb.r, rgb.g, rgb.b, grid_alpha);
                cr.arc(
                    start_x + i as f64 * 6.0,
                    dot_y,
                    2.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                let _ = cr.fill();
            }
        }

        let _ = cr.restore();
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    let first = NaiveDate::from_ymd_opt(year, month, 1);
    match (first, next) {
        (Some(a), Some(b)) => (b - a).num_days() as u32,
        _ => 30,
    }
}
