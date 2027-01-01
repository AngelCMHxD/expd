//! `v2.1.0` `CalendarShadeContent` (`324px` wide) with all expressive animations restored
//! while preserving the new non-circle rounded-square day highlights & buttons:
//! - Header: weekday (`primary`), Month Day, spring pop-in/out `Today` pill, live 1s clock
//! - Month nav (`<` / `>` smooth squish buttons + debounced wheel scroll)
//! - 7-column `CalendarDayGrid` widget:
//!   - Month slide (`210ms OutCubic`, `±28px -> 0`) + fade (`180ms OutQuad`)
//!   - Gliding `primary_container` rounded-square selection highlight (`SPATIAL_DEFAULT`)
//!   - Per-cell hover (`1.08×`) & press (`0.88×`) springs + smooth hover fade
//!   - Clicking leading/trailing out-of-month days steps to prev/next month
//!   - Up to 3 Google Calendar event dots per day
//! - Two-phase sliding Google Calendar agenda (`110ms InCubic` out -> swap -> `170ms OutCubic` in)
//!   + inline Quick-Add Event Composer

use chrono::{Datelike, Local, NaiveDate, Weekday};
use expd_core::calendar::{CalendarEvent, CalendarState, NewCalendarEvent};
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, SPATIAL_DEFAULT, SPATIAL_FAST, Spring};
use expd_ui::theme::{ExpdTheme, lerp_color, with_alpha};
use expd_ui::widgets::smooth_pill_button;
use expd_ui::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{Space, button, column, container, row, text, text_input};
use iced::{
    Alignment, Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size,
    Transformation, mouse, window,
};
use std::time::{Duration, Instant};

const MONTH_SLIDE_MS: f32 = 210.0;
const MONTH_FADE_MS: f32 = 180.0;
const AGENDA_OUT_MS: f32 = 110.0;
const AGENDA_OUT_FADE_MS: f32 = 100.0;
const AGENDA_IN_MS: f32 = 170.0;
const AGENDA_IN_FADE_MS: f32 = 160.0;

#[inline]
fn ease_out_quad(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u
}

#[inline]
fn ease_in_quad(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t
}

#[inline]
fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

#[inline]
fn ease_in_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

#[inline]
fn scaled_ms(ms: f32, scale: MotionScale) -> f32 {
    if scale.reduce_motion {
        1.0
    } else {
        (ms / scale.speed.clamp(0.25, 4.0)).max(1.0)
    }
}

#[derive(Debug, Clone)]
pub enum CalendarShadeMessage {
    StepMonth(i32),
    JumpToday,
    SelectDay(u32),
    Refresh,
    ToggleComposer,
    ComposerTitleChanged(String),
    ComposerToggleAllDay(bool),
    ComposerStartChanged(String),
    ComposerEndChanged(String),
    ComposerLocationChanged(String),
    SubmitEvent,
    OpenInGoogleCalendar,
}

#[derive(Debug, Clone, Copy)]
enum AgendaAnimPhase {
    Idle,
    SlideOut { started: Instant, dir: f32 },
    SlideIn { started: Instant, dir: f32 },
}

#[derive(Debug, Clone)]
pub struct CalendarShadeState {
    pub view_year: i32,
    pub view_month: u32,
    pub selected_day: Option<u32>,
    pub composer_open: bool,
    pub composer_all_day: bool,
    pub ev_title: String,
    pub ev_start: String,
    pub ev_end: String,
    pub ev_location: String,

    // Month slide + fade (`210ms OutCubic`, `±28px -> 0`)
    month_slide_at: Option<Instant>,
    month_slide_dir: f32,
    pub month_slide_x: f32,
    pub month_opacity: f32,

    // Two-phase agenda slide (`110ms InCubic` -> swap -> `170ms OutCubic`)
    pub agenda_year: i32,
    pub agenda_month: u32,
    pub agenda_day: Option<u32>,
    agenda_phase: AgendaAnimPhase,
    pub agenda_slide_x: f32,
    pub agenda_opacity: f32,

    // Animated `Today` jump pill (`scale 0.72 <-> 1.0`, `opacity 0 <-> 1`)
    today_pill_scale: Spring,
    today_pill_opacity: Spring,
}

impl Default for CalendarShadeState {
    fn default() -> Self {
        let today = Local::now().date_naive();
        Self {
            view_year: today.year(),
            view_month: today.month(),
            selected_day: None,
            composer_open: false,
            composer_all_day: true,
            ev_title: String::new(),
            ev_start: "09:00".into(),
            ev_end: "10:00".into(),
            ev_location: String::new(),
            month_slide_at: None,
            month_slide_dir: 1.0,
            month_slide_x: 0.0,
            month_opacity: 1.0,
            agenda_year: today.year(),
            agenda_month: today.month(),
            agenda_day: Some(today.day()),
            agenda_phase: AgendaAnimPhase::Idle,
            agenda_slide_x: 0.0,
            agenda_opacity: 1.0,
            today_pill_scale: Spring::new_normalized(0.72, SPATIAL_FAST),
            today_pill_opacity: Spring::new_normalized(0.0, EFFECTS_FAST),
        }
    }
}

impl CalendarShadeState {
    /// Hard reset when the calendar shade opens fresh.
    pub fn reset_to_today(&mut self) {
        let today = Local::now().date_naive();
        self.view_year = today.year();
        self.view_month = today.month();
        self.selected_day = None;
        self.composer_open = false;
        self.month_slide_at = None;
        self.month_slide_x = 0.0;
        self.month_opacity = 1.0;
        self.agenda_year = today.year();
        self.agenda_month = today.month();
        self.agenda_day = Some(today.day());
        self.agenda_phase = AgendaAnimPhase::Idle;
        self.agenda_slide_x = 0.0;
        self.agenda_opacity = 1.0;
        self.today_pill_scale.snap(0.72);
        self.today_pill_opacity.snap(0.0);
    }

    fn sync_today_pill(&mut self, today: NaiveDate) {
        let show = !(self.view_year == today.year() && self.view_month == today.month());
        self.today_pill_scale.set_target(if show { 1.0 } else { 0.72 });
        self.today_pill_opacity
            .set_target(if show { 1.0 } else { 0.0 });
    }

    /// Animated jump back to the current month (triggered by the `Today` pill).
    pub fn jump_to_today(&mut self) {
        let today = Local::now().date_naive();
        let cur_val = self.view_year * 12 + (self.view_month as i32 - 1);
        let now_val = today.year() * 12 + (today.month() as i32 - 1);
        let dir = if now_val >= cur_val { 1.0 } else { -1.0 };

        self.view_year = today.year();
        self.view_month = today.month();
        self.selected_day = None;
        self.start_month_slide(dir);
        self.start_agenda_slide(dir);
        self.sync_today_pill(today);
    }

    pub fn step_month(&mut self, delta: i32) {
        let today = Local::now().date_naive();
        let dir = if delta >= 0 { 1.0 } else { -1.0 };
        let total = self.view_year * 12 + (self.view_month as i32 - 1) + delta;
        self.view_year = total.div_euclid(12);
        self.view_month = (total.rem_euclid(12) + 1) as u32;
        self.selected_day = None;
        self.start_month_slide(dir);
        self.start_agenda_slide(dir);
        self.sync_today_pill(today);
    }

    pub fn select_day(&mut self, day: u32, today: NaiveDate) {
        let prev = self.effective_day(today);
        let next = if self.selected_day == Some(day) {
            None
        } else {
            Some(day)
        };
        let target = next.or_else(|| {
            if self.view_year == today.year() && self.view_month == today.month() {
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
        self.selected_day = next;
        self.start_agenda_slide(dir);
    }

    fn start_month_slide(&mut self, dir: f32) {
        self.month_slide_dir = dir;
        self.month_slide_at = Some(Instant::now());
        self.month_slide_x = dir * 28.0;
        self.month_opacity = 0.0;
    }

    fn start_agenda_slide(&mut self, dir: f32) {
        self.agenda_phase = AgendaAnimPhase::SlideOut {
            started: Instant::now(),
            dir,
        };
    }

    pub fn is_animating(&self) -> bool {
        self.month_slide_at.is_some()
            || !matches!(self.agenda_phase, AgendaAnimPhase::Idle)
            || !self.today_pill_scale.is_settled()
            || !self.today_pill_opacity.is_settled()
    }

    pub fn tick(&mut self, now: Instant, dt: f32, today: NaiveDate, scale: MotionScale) {
        if dt > 0.0 {
            self.today_pill_scale.step(dt, scale);
            self.today_pill_opacity.step(dt, scale);
        }

        if let Some(t0) = self.month_slide_at {
            let ms = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
            let slide_raw = (ms / scaled_ms(MONTH_SLIDE_MS, scale)).clamp(0.0, 1.0);
            let fade_raw = (ms / scaled_ms(MONTH_FADE_MS, scale)).clamp(0.0, 1.0);
            self.month_slide_x = self.month_slide_dir * 28.0 * (1.0 - ease_out_cubic(slide_raw));
            self.month_opacity = ease_out_quad(fade_raw);
            if slide_raw >= 1.0 && fade_raw >= 1.0 {
                self.month_slide_at = None;
                self.month_slide_x = 0.0;
                self.month_opacity = 1.0;
            }
        }

        match self.agenda_phase {
            AgendaAnimPhase::Idle => {}
            AgendaAnimPhase::SlideOut { started, dir } => {
                let ms = now.saturating_duration_since(started).as_secs_f32() * 1000.0;
                let s_raw = (ms / scaled_ms(AGENDA_OUT_MS, scale)).clamp(0.0, 1.0);
                let f_raw = (ms / scaled_ms(AGENDA_OUT_FADE_MS, scale)).clamp(0.0, 1.0);
                self.agenda_slide_x = -dir * 24.0 * ease_in_cubic(s_raw);
                self.agenda_opacity = 1.0 - ease_in_quad(f_raw);
                if s_raw >= 1.0 && f_raw >= 1.0 {
                    // Swap displayed agenda day at the invisible midpoint!
                    self.agenda_year = self.view_year;
                    self.agenda_month = self.view_month;
                    self.agenda_day = self.effective_day(today);
                    self.agenda_slide_x = dir * 24.0;
                    self.agenda_opacity = 0.0;
                    self.agenda_phase = AgendaAnimPhase::SlideIn { started: now, dir };
                }
            }
            AgendaAnimPhase::SlideIn { started, dir } => {
                let ms = now.saturating_duration_since(started).as_secs_f32() * 1000.0;
                let s_raw = (ms / scaled_ms(AGENDA_IN_MS, scale)).clamp(0.0, 1.0);
                let f_raw = (ms / scaled_ms(AGENDA_IN_FADE_MS, scale)).clamp(0.0, 1.0);
                self.agenda_slide_x = dir * 24.0 * (1.0 - ease_out_cubic(s_raw));
                self.agenda_opacity = ease_out_quad(f_raw);
                if s_raw >= 1.0 && f_raw >= 1.0 {
                    self.agenda_slide_x = 0.0;
                    self.agenda_opacity = 1.0;
                    self.agenda_phase = AgendaAnimPhase::Idle;
                }
            }
        }
    }

    pub fn effective_day(&self, today: NaiveDate) -> Option<u32> {
        if let Some(d) = self.selected_day {
            Some(d)
        } else if self.view_year == today.year() && self.view_month == today.month() {
            Some(today.day())
        } else {
            None
        }
    }

    pub fn selected_date_key(&self, today: NaiveDate) -> String {
        let d = self.effective_day(today).unwrap_or(1);
        format!("{:04}-{:02}-{:02}", self.view_year, self.view_month, d)
    }

    pub fn agenda_date_key(&self) -> Option<String> {
        let d = self.agenda_day?;
        Some(format!(
            "{:04}-{:02}-{:02}",
            self.agenda_year, self.agenda_month, d
        ))
    }

    pub fn build_new_event(&self, today: NaiveDate) -> NewCalendarEvent {
        NewCalendarEvent {
            summary: self.ev_title.trim().to_string(),
            date: self.selected_date_key(today),
            all_day: self.composer_all_day,
            start_time: if self.ev_start.trim().is_empty() {
                "09:00".into()
            } else {
                self.ev_start.trim().to_string()
            },
            end_time: if self.ev_end.trim().is_empty() {
                "10:00".into()
            } else {
                self.ev_end.trim().to_string()
            },
            location: self.ev_location.trim().to_string(),
        }
    }
}

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn weekday_full(w: Weekday) -> &'static str {
    match w {
        Weekday::Sun => "Sunday",
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
    }
}

fn weekday_short(w: Weekday) -> &'static str {
    match w {
        Weekday::Sun => "Sun",
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap_or(NaiveDate::MIN);
    let cur = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(NaiveDate::MIN);
    (next - cur).num_days().max(28) as u32
}

fn parse_event_color(hex: &str, fallback: Color) -> Color {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        )
    {
        return Color::from_rgb8(r, g, b);
    }
    fallback
}

struct DayCellData {
    day: u32,
    in_month: bool,
    is_today: bool,
    is_selected: bool,
    col: usize,
    dot_colors: Vec<Color>,
}

fn build_cells(
    view_year: i32,
    view_month: u32,
    selected_day: Option<u32>,
    today: NaiveDate,
    calendar: &CalendarState,
    c_primary: Color,
    c_on_primary: Color,
) -> Vec<DayCellData> {
    let first = NaiveDate::from_ymd_opt(view_year, view_month, 1).unwrap_or(today);
    let start_col = first.weekday().num_days_from_sunday();
    let cur_days = days_in_month(view_year, view_month);
    let (py, pm) = if view_month == 1 {
        (view_year - 1, 12)
    } else {
        (view_year, view_month - 1)
    };
    let prev_days = days_in_month(py, pm);
    let is_cur_month = view_year == today.year() && view_month == today.month();

    let mut cells = Vec::with_capacity(42);
    for i in (0..start_col).rev() {
        let col = cells.len() % 7;
        cells.push(DayCellData {
            day: prev_days - i,
            in_month: false,
            is_today: false,
            is_selected: false,
            col,
            dot_colors: Vec::new(),
        });
    }
    for d in 1..=cur_days {
        let col = cells.len() % 7;
        let is_today = is_cur_month && d == today.day();
        let is_selected = selected_day == Some(d) && !is_today;
        let key = format!("{:04}-{:02}-{:02}", view_year, view_month, d);
        let dot_colors: Vec<Color> = calendar
            .events_for_date(&key)
            .into_iter()
            .take(3)
            .map(|ev| {
                if is_today {
                    c_on_primary
                } else {
                    parse_event_color(&ev.color, c_primary)
                }
            })
            .collect();
        cells.push(DayCellData {
            day: d,
            in_month: true,
            is_today,
            is_selected,
            col,
            dot_colors,
        });
    }
    let mut next_d = 1u32;
    while cells.len() % 7 != 0 {
        let col = cells.len() % 7;
        cells.push(DayCellData {
            day: next_d,
            in_month: false,
            is_today: false,
            is_selected: false,
            col,
            dot_colors: Vec::new(),
        });
        next_d += 1;
    }
    cells
}

pub fn view<'a>(
    state: &'a CalendarShadeState,
    calendar: &'a CalendarState,
    now_local: chrono::DateTime<Local>,
    use_24h: bool,
    theme: &ExpdTheme,
) -> Element<'a, CalendarShadeMessage> {
    let c = theme.colors;
    let today = now_local.date_naive();
    let clock_text = if use_24h {
        now_local.format("%H:%M:%S").to_string()
    } else {
        now_local.format("%-I:%M:%S %p").to_string()
    };

    // 1. Header: Weekday + Month Day + animated pop-in Today pill + Live Clock
    let mut header = row![
        column![
            text(weekday_full(today.weekday()))
                .size(11.0)
                .font(theme.font_sans_semibold)
                .color(c.primary),
            text(format!(
                "{} {}",
                MONTH_NAMES[(today.month().saturating_sub(1)) as usize],
                today.day()
            ))
            .size(17.0)
            .font(theme.font_sans_bold)
            .color(c.on_surface),
        ]
        .spacing(1),
        Space::new().width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let pill_op = state.today_pill_opacity.value().clamp(0.0, 1.0);
    if pill_op > 0.01 {
        let pill_scale = state.today_pill_scale.value().clamp(0.7, 1.08);
        let pill_theme = if pill_op < 0.995 {
            theme.with_opacity(pill_op)
        } else {
            theme.clone()
        };
        let pc = pill_theme.colors;
        let today_btn = smooth_pill_button(
            text("Today")
                .size(11.0)
                .font(theme.font_sans_semibold)
                .color(pc.on_primary_container),
            Length::Shrink,
            26.0,
            10.0,
            pc.primary_container,
            pc.primary,
            CalendarShadeMessage::JumpToday,
        );
        header = header.push(Element::new(ScaleWrap {
            child: today_btn,
            scale: pill_scale,
        }));
    }

    header = header.push(
        text(clock_text)
            .size(17.0)
            .font(theme.font_sans_bold)
            .color(c.on_surface),
    );

    // 2. Month Nav Row (smooth hover + squish `<` / `>` buttons)
    let month_label = format!(
        "{} {}",
        MONTH_NAMES[(state.view_month.saturating_sub(1)) as usize],
        state.view_year
    );
    let nav_btn = |icon: IconName, msg: CalendarShadeMessage| {
        smooth_pill_button(
            vector_icon(icon, 15.0, c.on_surface),
            Length::Fixed(28.0),
            28.0,
            0.0,
            with_alpha(c.surface_container_highest, 0.0),
            c.surface_container_highest,
            msg,
        )
    };

    let month_nav = row![
        text(month_label)
            .size(13.0)
            .font(theme.font_sans_semibold)
            .color(c.on_surface),
        Space::new().width(Length::Fill),
        nav_btn(IconName::ChevronLeft, CalendarShadeMessage::StepMonth(-1)),
        nav_btn(IconName::ChevronRight, CalendarShadeMessage::StepMonth(1)),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    // 3. Day-of-week header
    let mut dow_row = row![].spacing(2).width(Length::Fill);
    for (i, lbl) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
        let col = if i == 0 || i == 6 {
            with_alpha(c.primary, 0.8)
        } else {
            c.on_surface_variant
        };
        dow_row = dow_row.push(
            container(
                text(*lbl)
                    .size(10.0)
                    .font(theme.font_sans_semibold)
                    .color(col),
            )
            .width(Length::Fill)
            .center_x(Length::Fill),
        );
    }

    // 4. Interactive animated 7-column day grid (non-circle rounded-square cells + gliding highlight)
    let grid_op = state.month_opacity.clamp(0.0, 1.0);
    let grid_theme = if grid_op < 0.995 {
        theme.with_opacity(grid_op)
    } else {
        theme.clone()
    };
    let gc = grid_theme.colors;
    let cells = build_cells(
        state.view_year,
        state.view_month,
        state.selected_day,
        today,
        calendar,
        gc.primary,
        gc.on_primary,
    );
    let day_grid = build_day_grid(
        cells,
        state.view_year,
        state.view_month,
        state.month_slide_x,
        &grid_theme,
    );

    let mut root_col = column![header, month_nav, dow_row, day_grid]
        .spacing(10)
        .width(Length::Fill);

    // 5. Google Calendar Agenda + Quick-Add Composer
    if calendar.connected || !calendar.events.is_empty() || state.composer_open {
        let divider = container(Space::new().width(Length::Fill).height(1.0)).style(move |_| {
            container::Style {
                background: Some(Background::Color(with_alpha(c.outline_variant, 0.45))),
                ..Default::default()
            }
        });
        root_col = root_col.push(divider);

        let ag_op = state.agenda_opacity.clamp(0.0, 1.0);
        let ag_theme = if ag_op < 0.995 {
            theme.with_opacity(ag_op)
        } else {
            theme.clone()
        };
        let ac = ag_theme.colors;

        let is_agenda_today = state.agenda_year == today.year()
            && state.agenda_month == today.month()
            && state.agenda_day == Some(today.day());
        let day_label = match state.agenda_day {
            Some(_) if is_agenda_today => "Today · Agenda".to_string(),
            Some(d) => {
                if let Some(dt) = NaiveDate::from_ymd_opt(state.agenda_year, state.agenda_month, d)
                {
                    format!(
                        "{}, {} {} · Agenda",
                        weekday_short(dt.weekday()),
                        MONTH_SHORT[(state.agenda_month.saturating_sub(1)) as usize],
                        d
                    )
                } else {
                    "Agenda".to_string()
                }
            }
            None => "Agenda".to_string(),
        };

        let small_btn = |icon: IconName, active: bool, msg: CalendarShadeMessage| {
            let fg = if active {
                c.on_primary_container
            } else {
                c.on_surface_variant
            };
            let bg_rest = if active {
                c.primary_container
            } else {
                with_alpha(c.surface_container_highest, 0.0)
            };
            let bg_hov = if active {
                c.primary_container
            } else {
                c.surface_container_highest
            };
            smooth_pill_button(
                vector_icon(icon, 13.0, fg),
                Length::Fixed(24.0),
                24.0,
                0.0,
                bg_rest,
                bg_hov,
                msg,
            )
        };

        let sliding_hdr_txt: Element<'_, CalendarShadeMessage> = Element::new(SlideClip {
            child: text(day_label)
                .size(11.5)
                .font(theme.font_sans_semibold)
                .color(ac.on_surface_variant)
                .width(Length::Fill)
                .wrapping(text::Wrapping::Glyph)
                .ellipsize(iced::advanced::text::Ellipsize::End(
                    iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                ))
                .into(),
            dx: state.agenda_slide_x,
        });

        let agenda_hdr = row![
            container(sliding_hdr_txt).width(Length::Fill),
            small_btn(
                if state.composer_open {
                    IconName::Close
                } else {
                    IconName::Plus
                },
                state.composer_open,
                CalendarShadeMessage::ToggleComposer,
            ),
            small_btn(IconName::Refresh, false, CalendarShadeMessage::Refresh),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        root_col = root_col.push(agenda_hdr);

        if state.composer_open {
            root_col = root_col.push(view_composer(state, theme));
        }

        let events: Vec<&CalendarEvent> = state
            .agenda_date_key()
            .map(|k| calendar.events_for_date(&k))
            .unwrap_or_default();

        let agenda_body: Element<'_, CalendarShadeMessage> = if events.is_empty() {
            text(if calendar.syncing {
                "Syncing calendar…"
            } else {
                "No events scheduled"
            })
            .size(11.0)
            .font(theme.font_sans)
            .color(ac.on_surface_variant)
            .into()
        } else {
            let mut ev_col = column![].spacing(6).width(Length::Fill);
            for ev in events.into_iter().take(5) {
                let bar_col = with_alpha(parse_event_color(&ev.color, c.primary), ag_op);
                let time_str = if ev.all_day || ev.time.is_empty() {
                    "All day".to_string()
                } else {
                    ev.time.clone()
                };
                let mut meta = column![
                    text(ev.summary.as_str())
                        .size(12.0)
                        .font(theme.font_sans_semibold)
                        .color(ac.on_surface)
                        .width(Length::Fill)
                        .wrapping(text::Wrapping::Glyph)
                        .ellipsize(iced::advanced::text::Ellipsize::End(
                            iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                        )),
                    text(time_str)
                        .size(10.0)
                        .font(theme.font_sans)
                        .color(ac.on_surface_variant),
                ]
                .spacing(1)
                .width(Length::Fill);

                if !ev.location.is_empty() {
                    meta = meta.push(
                        row![
                            vector_icon(IconName::LocationPin, 10.0, ac.on_surface_variant),
                            text(ev.location.as_str())
                                .size(10.0)
                                .font(theme.font_sans)
                                .color(ac.on_surface_variant)
                                .width(Length::Fill)
                                .wrapping(text::Wrapping::Glyph)
                                .ellipsize(iced::advanced::text::Ellipsize::End(
                                    iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                                )),
                        ]
                        .spacing(3)
                        .align_y(Alignment::Center),
                    );
                }

                ev_col = ev_col.push(
                    container(
                        row![
                            container(Space::new().width(3.0).height(26.0)).style(move |_| {
                                container::Style {
                                    background: Some(Background::Color(bar_col)),
                                    border: Border {
                                        radius: 2.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }
                            }),
                            meta,
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([7.0, 10.0])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(ac.surface_container_high)),
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                );
            }
            ev_col.into()
        };

        root_col = root_col.push(Element::new(SlideClip {
            child: agenda_body,
            dx: state.agenda_slide_x,
        }));
    }

    root_col.into()
}

// ───────────────────── Animated 7-Column Day Grid Widget ─────────────────────

const GRID_COL_GAP: f32 = 2.0;
const GRID_ROW_GAP: f32 = 3.0;
const CELL_H: f32 = 34.0;
const CELL_RADIUS: f32 = 11.0;

struct DayCellAnim {
    scale: Spring,
    hover: Spring,
}

impl Default for DayCellAnim {
    fn default() -> Self {
        Self {
            scale: Spring::new_normalized(1.0, SPATIAL_FAST),
            hover: Spring::new_normalized(0.0, EFFECTS_FAST),
        }
    }
}

struct DayGridState {
    cells: Vec<DayCellAnim>,
    hovered: Option<usize>,
    pressed: Option<usize>,
    // Gliding selection rounded-square highlight
    sel_x: Spring,
    sel_y: Spring,
    sel_op: Spring,
    had_selection: bool,
    last_month_key: (i32, u32),
    last_wheel: Option<Instant>,
    last_frame: Option<Instant>,
    // Cached layout metrics
    cell_w: f32,
}

impl Default for DayGridState {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            hovered: None,
            pressed: None,
            sel_x: Spring::new(0.0, SPATIAL_DEFAULT),
            sel_y: Spring::new(0.0, SPATIAL_DEFAULT),
            sel_op: Spring::new_normalized(0.0, EFFECTS_FAST),
            had_selection: false,
            last_month_key: (0, 0),
            last_wheel: None,
            last_frame: None,
            cell_w: 38.0,
        }
    }
}

impl DayGridState {
    fn ensure_cells(&mut self, n: usize) {
        if self.cells.len() < n {
            self.cells.resize_with(n, DayCellAnim::default);
        } else if self.cells.len() > n {
            self.cells.truncate(n);
        }
    }

    fn is_animating(&self) -> bool {
        !self.sel_x.is_settled()
            || !self.sel_y.is_settled()
            || !self.sel_op.is_settled()
            || self
                .cells
                .iter()
                .any(|c| !c.scale.is_settled() || !c.hover.is_settled())
    }
}

struct CalendarDayGrid<'a> {
    cells: Vec<DayCellData>,
    labels: Vec<Element<'a, CalendarShadeMessage>>,
    month_key: (i32, u32),
    slide_x: f32,
    theme: ExpdTheme,
}

fn build_day_grid<'a>(
    cells: Vec<DayCellData>,
    view_year: i32,
    view_month: u32,
    slide_x: f32,
    theme: &ExpdTheme,
) -> Element<'a, CalendarShadeMessage> {
    let c = theme.colors;
    let labels = cells
        .iter()
        .map(|cell| {
            let fg = if cell.is_today {
                c.on_primary
            } else if cell.is_selected {
                c.on_primary_container
            } else if cell.in_month {
                if cell.col == 0 || cell.col == 6 {
                    with_alpha(c.on_surface, 0.85)
                } else {
                    c.on_surface
                }
            } else {
                with_alpha(c.on_surface_variant, 0.35)
            };
            text(cell.day.to_string())
                .size(12.0)
                .font(if cell.is_today || cell.is_selected {
                    theme.font_sans_bold
                } else {
                    theme.font_sans_medium
                })
                .color(fg)
                .into()
        })
        .collect();

    Element::new(CalendarDayGrid {
        cells,
        labels,
        month_key: (view_year, view_month),
        slide_x,
        theme: theme.clone(),
    })
}

impl<'a> CalendarDayGrid<'a> {
    fn cell_rect_local(idx: usize, cell_w: f32) -> Rectangle {
        let col = (idx % 7) as f32;
        let row = (idx / 7) as f32;
        Rectangle::new(
            Point::new(col * (cell_w + GRID_COL_GAP), row * (CELL_H + GRID_ROW_GAP)),
            Size::new(cell_w, CELL_H),
        )
    }

    fn hit_cell(&self, local: Point, cell_w: f32) -> Option<usize> {
        if local.x < 0.0 || local.y < 0.0 {
            return None;
        }
        let col = (local.x / (cell_w + GRID_COL_GAP)).floor() as usize;
        let row = (local.y / (CELL_H + GRID_ROW_GAP)).floor() as usize;
        if col >= 7 {
            return None;
        }
        let idx = row * 7 + col;
        if idx < self.cells.len() && Self::cell_rect_local(idx, cell_w).contains(local) {
            Some(idx)
        } else {
            None
        }
    }
}

impl<'a> Widget<CalendarShadeMessage, iced::Theme, iced::Renderer> for CalendarDayGrid<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DayGridState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(DayGridState::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.labels.iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.labels);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_mut::<DayGridState>();
        state.ensure_cells(self.cells.len());

        let total_w = limits
            .resolve(Length::Fill, Length::Shrink, Size::new(292.0, CELL_H * 6.0))
            .width;
        let cell_w = ((total_w - GRID_COL_GAP * 6.0) / 7.0).max(20.0);
        state.cell_w = cell_w;

        let rows = (self.cells.len() + 6) / 7;
        let total_h =
            rows as f32 * CELL_H + rows.saturating_sub(1) as f32 * GRID_ROW_GAP;

        // Sync gliding selection highlight target
        let month_changed = state.last_month_key != self.month_key;
        state.last_month_key = self.month_key;
        let sel_idx = self.cells.iter().position(|c| c.is_selected);
        if let Some(si) = sel_idx {
            let sr = Self::cell_rect_local(si, cell_w);
            if !state.had_selection || month_changed {
                state.sel_x.snap(sr.x);
                state.sel_y.snap(sr.y);
            } else {
                state.sel_x.set_target(sr.x);
                state.sel_y.set_target(sr.y);
            }
            state.sel_op.set_target(1.0);
            state.had_selection = true;
        } else {
            state.sel_op.set_target(0.0);
            if month_changed {
                state.sel_op.snap(0.0);
                state.had_selection = false;
            }
        }

        let mut nodes = Vec::with_capacity(self.labels.len());
        let lim = Limits::new(Size::ZERO, Size::new(cell_w, CELL_H));
        for (i, (lbl, cell)) in self.labels.iter_mut().zip(self.cells.iter()).enumerate() {
            let r = Self::cell_rect_local(i, cell_w);
            let mut n = lbl
                .as_widget_mut()
                .layout(&mut tree.children[i], renderer, &lim);
            let nsz = n.size();
            let dy_dots = if cell.dot_colors.is_empty() { 0.0 } else { -3.0 };
            n.move_to_mut(Point::new(
                r.x + (r.width - nsz.width) * 0.5,
                r.y + (r.height - nsz.height) * 0.5 + dy_dots,
            ));
            nodes.push(n);
        }

        Node::with_children(Size::new(total_w, total_h), nodes)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, CalendarShadeMessage>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<DayGridState>();
        state.ensure_cells(self.cells.len());
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let next_hov = cursor
                    .position()
                    .filter(|pos| bounds.contains(*pos))
                    .and_then(|pos| {
                        self.hit_cell(
                            Point::new(pos.x - bounds.x, pos.y - bounds.y),
                            state.cell_w,
                        )
                    });
                if next_hov != state.hovered {
                    if let Some(prev) = state.hovered
                        && prev < state.cells.len()
                    {
                        state.cells[prev].hover.set_target(0.0);
                        if state.pressed != Some(prev) {
                            state.cells[prev].scale.set_target(1.0);
                        }
                    }
                    if let Some(next) = next_hov
                        && next < state.cells.len()
                    {
                        state.cells[next].hover.set_target(1.0);
                        if state.pressed != Some(next) {
                            state.cells[next].scale.set_target(1.08);
                        }
                    }
                    state.hovered = next_hov;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if let Some(prev) = state.hovered.take()
                    && prev < state.cells.len()
                {
                    state.cells[prev].hover.set_target(0.0);
                    if state.pressed != Some(prev) {
                        state.cells[prev].scale.set_target(1.0);
                    }
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position()
                    && bounds.contains(pos)
                    && let Some(idx) = self.hit_cell(
                        Point::new(pos.x - bounds.x, pos.y - bounds.y),
                        state.cell_w,
                    )
                {
                    state.pressed = Some(idx);
                    state.cells[idx].scale.set_target(0.88);
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(pidx) = state.pressed.take() {
                    if pidx < state.cells.len() {
                        let still_over = state.hovered == Some(pidx);
                        state.cells[pidx]
                            .scale
                            .set_target(if still_over { 1.08 } else { 1.0 });
                        if still_over && pidx < self.cells.len() {
                            emit_ui_interaction(UiInteractionEvent::TileClick);
                            let cell = &self.cells[pidx];
                            if cell.in_month {
                                shell.publish(CalendarShadeMessage::SelectDay(cell.day));
                            } else {
                                let delta = if cell.day > 15 { -1 } else { 1 };
                                shell.publish(CalendarShadeMessage::StepMonth(delta));
                            }
                        }
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.is_over(bounds) {
                    let y = match *delta {
                        mouse::ScrollDelta::Lines { y, .. }
                        | mouse::ScrollDelta::Pixels { y, .. } => y,
                    };
                    if y.abs() > 0.01 {
                        let now = Instant::now();
                        let ok = state
                            .last_wheel
                            .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_millis(85));
                        if ok {
                            state.last_wheel = Some(now);
                            shell.publish(CalendarShadeMessage::StepMonth(if y > 0.0 {
                                -1
                            } else {
                                1
                            }));
                        }
                        shell.capture_event();
                    }
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.is_animating() {
                    let dt = match state.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32()
                        }
                        None => 1.0 / 60.0,
                    };
                    state.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let mut moving = false;
                    moving |= state.sel_x.step(dt, ms);
                    moving |= state.sel_y.step(dt, ms);
                    moving |= state.sel_op.step(dt, ms);
                    if state.sel_op.value() <= 0.01 && state.sel_op.target() <= 0.01 {
                        state.had_selection = false;
                    }
                    for ca in &mut state.cells {
                        moving |= ca.scale.step(dt, ms);
                        moving |= ca.hover.step(dt, ms);
                    }
                    if moving {
                        shell.request_redraw();
                    } else {
                        state.last_frame = None;
                    }
                } else {
                    state.last_frame = None;
                }
            }
            _ => {
                if state.is_animating() {
                    shell.request_redraw();
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<DayGridState>();
        if cursor.is_over(layout.bounds()) && state.hovered.is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        _layout: Layout<'_>,
        _renderer: &iced::Renderer,
        _operation: &mut dyn Operation,
    ) {
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let state = tree.state.downcast_ref::<DayGridState>();
        let bounds = layout.bounds();
        let c = self.theme.colors;
        let cell_w = state.cell_w;

        let draw_grid = |renderer: &mut iced::Renderer| {
            // 1. Gliding non-circle rounded-square selection highlight (`radius: 11`)
            let sel_op = state.sel_op.value().clamp(0.0, 1.0);
            if sel_op > 0.01 {
                let sel_rect = Rectangle::new(
                    Point::new(bounds.x + state.sel_x.value(), bounds.y + state.sel_y.value()),
                    Size::new(cell_w, CELL_H),
                );
                renderer.fill_quad(
                    Quad {
                        bounds: sel_rect,
                        border: Border {
                            radius: CELL_RADIUS.into(),
                            ..Default::default()
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(with_alpha(c.primary_container, c.primary_container.a * sel_op)),
                );
            }

            // 2. Day cells (Today highlight, smooth hover highlight, scaled text & event dots)
            for (i, (cell, lbl_layout)) in
                self.cells.iter().zip(layout.children()).enumerate()
            {
                let local_r = Self::cell_rect_local(i, cell_w);
                let r = Rectangle::new(
                    Point::new(bounds.x + local_r.x, bounds.y + local_r.y),
                    local_r.size(),
                );
                let (sc, ht) = state
                    .cells
                    .get(i)
                    .map(|a| (a.scale.value(), a.hover.value().clamp(0.0, 1.0)))
                    .unwrap_or((1.0, 0.0));

                let draw_cell = |renderer: &mut iced::Renderer| {
                    if cell.is_today {
                        renderer.fill_quad(
                            Quad {
                                bounds: r,
                                border: Border {
                                    radius: CELL_RADIUS.into(),
                                    ..Default::default()
                                },
                                shadow: Shadow::default(),
                                snap: true,
                            },
                            Background::Color(c.primary),
                        );
                    } else if !cell.is_selected && ht > 0.005 {
                        let hov_col = lerp_color(
                            with_alpha(c.surface_container_highest, 0.0),
                            with_alpha(c.surface_container_highest, 0.72),
                            ht,
                        );
                        renderer.fill_quad(
                            Quad {
                                bounds: r,
                                border: Border {
                                    radius: CELL_RADIUS.into(),
                                    ..Default::default()
                                },
                                shadow: Shadow::default(),
                                snap: true,
                            },
                            Background::Color(hov_col),
                        );
                    }

                    // Day number
                    self.labels[i].as_widget().draw(
                        &tree.children[i],
                        renderer,
                        theme,
                        style,
                        lbl_layout,
                        cursor,
                        viewport,
                    );

                    // Up to 3 event dots centered near the bottom
                    if !cell.dot_colors.is_empty() {
                        let n = cell.dot_colors.len();
                        let dot_sz = 4.0f32;
                        let gap = 2.0f32;
                        let total = n as f32 * dot_sz + (n.saturating_sub(1)) as f32 * gap;
                        let mut dx = r.x + (r.width - total) * 0.5;
                        let dy = r.y + r.height - dot_sz - 3.0;
                        for &dc in &cell.dot_colors {
                            renderer.fill_quad(
                                Quad {
                                    bounds: Rectangle::new(Point::new(dx, dy), Size::new(dot_sz, dot_sz)),
                                    border: Border {
                                        radius: 2.0.into(),
                                        ..Default::default()
                                    },
                                    shadow: Shadow::default(),
                                    snap: true,
                                },
                                Background::Color(dc),
                            );
                            dx += dot_sz + gap;
                        }
                    }
                };

                if (sc - 1.0).abs() > 0.002 {
                    let cx = r.center_x();
                    let cy = r.center_y();
                    let tx = Transformation::translate(cx, cy)
                        * Transformation::scale(sc)
                        * Transformation::translate(-cx, -cy);
                    renderer.with_transformation(tx, draw_cell);
                } else {
                    draw_cell(renderer);
                }
            }
        };

        // Clip cleanly during horizontal month slide
        if self.slide_x.abs() > 0.15 {
            renderer.with_layer(bounds, |renderer| {
                renderer.with_transformation(
                    Transformation::translate(self.slide_x, 0.0),
                    draw_grid,
                );
            });
        } else {
            draw_grid(renderer);
        }
    }
}

// ───────────────────── Lightweight Transform Wrappers ─────────────────────

struct SlideClip<'a, Message> {
    child: Element<'a, Message>,
    dx: f32,
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for SlideClip<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.child));
    }

    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let node = self
            .child
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        Node::with_children(node.size(), vec![node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.child.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.child.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let ch_l = layout.children().next().unwrap();
        if self.dx.abs() > 0.15 {
            renderer.with_layer(layout.bounds(), |renderer| {
                renderer.with_transformation(Transformation::translate(self.dx, 0.0), |renderer| {
                    self.child.as_widget().draw(
                        &tree.children[0],
                        renderer,
                        theme,
                        style,
                        ch_l,
                        cursor,
                        viewport,
                    );
                });
            });
        } else {
            self.child.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                ch_l,
                cursor,
                viewport,
            );
        }
    }
}

struct ScaleWrap<'a, Message> {
    child: Element<'a, Message>,
    scale: f32,
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for ScaleWrap<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.child));
    }

    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let node = self
            .child
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        Node::with_children(node.size(), vec![node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.child.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.child.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let ch_l = layout.children().next().unwrap();
        if (self.scale - 1.0).abs() > 0.002 {
            let b = layout.bounds();
            let cx = b.center_x();
            let cy = b.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(self.scale)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, |renderer| {
                self.child.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    ch_l,
                    cursor,
                    viewport,
                );
            });
        } else {
            self.child.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                ch_l,
                cursor,
                viewport,
            );
        }
    }
}

// ───────────────────── Quick-Add Event Composer ─────────────────────

fn view_composer<'a>(
    state: &'a CalendarShadeState,
    theme: &ExpdTheme,
) -> Element<'a, CalendarShadeMessage> {
    let c = theme.colors;
    let input_style = move |_t: &iced::Theme, status: text_input::Status| {
        let focused = matches!(status, text_input::Status::Focused { .. });
        text_input::Style {
            background: Background::Color(c.surface_container),
            border: Border {
                color: if focused { c.primary } else { c.outline_variant },
                width: if focused { 1.5 } else { 1.0 },
                radius: 10.0.into(),
            },
            icon: c.on_surface_variant,
            placeholder: with_alpha(c.on_surface_variant, 0.65),
            value: c.on_surface,
            selection: c.primary_container,
        }
    };

    let title_in = text_input("Event title…", &state.ev_title)
        .on_input(CalendarShadeMessage::ComposerTitleChanged)
        .on_submit(CalendarShadeMessage::SubmitEvent)
        .size(12.0)
        .padding([6.0, 10.0])
        .style(input_style);

    let mode_chip = |label: &'static str, active: bool, val: bool| {
        button(text(label).size(11.0).font(theme.font_sans_semibold))
            .padding([4.0, 10.0])
            .style(move |_, _| button::Style {
                background: Some(Background::Color(if active {
                    c.primary_container
                } else {
                    c.surface_container
                })),
                text_color: if active {
                    c.on_primary_container
                } else {
                    c.on_surface_variant
                },
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .on_press(CalendarShadeMessage::ComposerToggleAllDay(val))
    };

    let mut form = column![
        title_in,
        row![
            mode_chip("All day", state.composer_all_day, true),
            mode_chip("Timed", !state.composer_all_day, false),
        ]
        .spacing(6),
    ]
    .spacing(6)
    .width(Length::Fill);

    if !state.composer_all_day {
        form = form.push(
            row![
                text_input("09:00", &state.ev_start)
                    .on_input(CalendarShadeMessage::ComposerStartChanged)
                    .on_submit(CalendarShadeMessage::SubmitEvent)
                    .size(11.0)
                    .padding([5.0, 8.0])
                    .style(input_style),
                text("–").size(12.0).color(c.on_surface_variant),
                text_input("10:00", &state.ev_end)
                    .on_input(CalendarShadeMessage::ComposerEndChanged)
                    .on_submit(CalendarShadeMessage::SubmitEvent)
                    .size(11.0)
                    .padding([5.0, 8.0])
                    .style(input_style),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    let loc_in = text_input("Location (optional)", &state.ev_location)
        .on_input(CalendarShadeMessage::ComposerLocationChanged)
        .on_submit(CalendarShadeMessage::SubmitEvent)
        .size(11.0)
        .padding([5.0, 10.0])
        .style(input_style);

    let actions = row![
        button(
            row![
                vector_icon(IconName::ExternalLink, 11.0, c.on_surface_variant),
                text("Google").size(11.0).font(theme.font_sans_medium),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([5.0, 10.0])
        .style(move |_, status| {
            let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hov {
                    c.surface_container_highest
                } else {
                    c.surface_container
                })),
                text_color: c.on_surface_variant,
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(CalendarShadeMessage::OpenInGoogleCalendar),
        Space::new().width(Length::Fill),
        button(
            text("Add event")
                .size(11.0)
                .font(theme.font_sans_semibold),
        )
        .padding([5.0, 12.0])
        .style(move |_, status| {
            let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hov {
                    with_alpha(c.primary, 0.90)
                } else {
                    c.primary
                })),
                text_color: c.on_primary,
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(CalendarShadeMessage::SubmitEvent),
    ]
    .align_y(Alignment::Center);

    form = form.push(loc_in).push(actions);

    container(form)
        .width(Length::Fill)
        .padding(10.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.surface_container_high)),
            border: Border {
                radius: 16.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}
