//! Exact `v2.1.0` `CalendarShadeContent` (`324px` wide):
//! - Header: weekday (`primary`), Month Day, conditional `Today` jump pill, live 1s clock
//! - Month nav (`<` / `>` + mouse wheel) & 7-column day grid with Today circle,
//!   selected squircle (`r=11`), and up to 3 Google Calendar event dots per day
//! - Google Calendar agenda list (up to 5 event cards) + inline Quick-Add Event Composer

use chrono::{Datelike, Local, NaiveDate, Weekday};
use expd_core::calendar::{CalendarEvent, CalendarState, NewCalendarEvent};
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::theme::{ExpdTheme, with_alpha};
use iced::widget::{
    Space, button, column, container, mouse_area, row, text, text_input,
};
use iced::{Alignment, Background, Border, Color, Element, Length, mouse};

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
        }
    }
}

impl CalendarShadeState {
    pub fn reset_to_today(&mut self) {
        let today = Local::now().date_naive();
        self.view_year = today.year();
        self.view_month = today.month();
        self.selected_day = None;
        self.composer_open = false;
    }

    pub fn step_month(&mut self, delta: i32) {
        let total = self.view_year * 12 + (self.view_month as i32 - 1) + delta;
        self.view_year = total.div_euclid(12);
        self.view_month = (total.rem_euclid(12) + 1) as u32;
        self.selected_day = None;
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

struct DayCell {
    day: u32,
    in_month: bool,
    is_today: bool,
}

fn build_cells(view_year: i32, view_month: u32, today: NaiveDate) -> Vec<DayCell> {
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
        cells.push(DayCell {
            day: prev_days - i,
            in_month: false,
            is_today: false,
        });
    }
    for d in 1..=cur_days {
        cells.push(DayCell {
            day: d,
            in_month: true,
            is_today: is_cur_month && d == today.day(),
        });
    }
    let mut next_d = 1u32;
    while cells.len() % 7 != 0 {
        cells.push(DayCell {
            day: next_d,
            in_month: false,
            is_today: false,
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
    let is_cur_month = state.view_year == today.year() && state.view_month == today.month();
    let clock_text = if use_24h {
        now_local.format("%H:%M:%S").to_string()
    } else {
        now_local.format("%-I:%M:%S %p").to_string()
    };

    // 1. Header: Weekday + Month Day + optional Today pill + Live Clock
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

    if !is_cur_month {
        let today_btn = button(
            container(
                text("Today")
                    .size(11.0)
                    .font(theme.font_sans_semibold),
            )
            .height(Length::Fill)
            .center_y(Length::Fill),
        )
        .height(Length::Fixed(26.0))
        .padding([0.0, 10.0])
        .style(move |_, status| {
            let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hov {
                    c.primary
                } else {
                    c.primary_container
                })),
                text_color: if hov {
                    c.on_primary
                } else {
                    c.on_primary_container
                },
                border: Border {
                    radius: 13.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(CalendarShadeMessage::JumpToday);
        header = header.push(today_btn);
    }

    header = header.push(
        text(clock_text)
            .size(17.0)
            .font(theme.font_sans_bold)
            .color(c.on_surface),
    );

    // 2. Month Nav Row
    let month_label = format!(
        "{} {}",
        MONTH_NAMES[(state.view_month.saturating_sub(1)) as usize],
        state.view_year
    );
    let nav_btn = |icon: IconName, msg: CalendarShadeMessage| {
        button(
            container(vector_icon(icon, 15.0, c.on_surface))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .padding(0)
        .style(move |_, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => c.surface_container_highest,
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: c.on_surface,
                border: Border {
                    radius: 14.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(msg)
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

    // 4. 7-column day grid
    let cells = build_cells(state.view_year, state.view_month, today);
    let mut grid_col = column![].spacing(3).width(Length::Fill);

    for week in cells.chunks(7) {
        let mut week_row = row![].spacing(2).width(Length::Fill);
        for cell in week {
            let is_selected = cell.in_month && state.selected_day == Some(cell.day) && !cell.is_today;
            let day_events: Vec<&CalendarEvent> = if cell.in_month {
                let key = format!("{:04}-{:02}-{:02}", state.view_year, state.view_month, cell.day);
                calendar.events_for_date(&key)
            } else {
                Vec::new()
            };

            let fg = if cell.is_today {
                c.on_primary
            } else if is_selected {
                c.on_primary_container
            } else if cell.in_month {
                c.on_surface
            } else {
                with_alpha(c.on_surface_variant, 0.35)
            };

            let bg = if cell.is_today {
                c.primary
            } else if is_selected {
                c.primary_container
            } else {
                Color::TRANSPARENT
            };
            let bg_hover = if cell.is_today {
                c.primary
            } else if is_selected {
                c.primary_container
            } else if cell.in_month {
                with_alpha(c.surface_container_highest, 0.72)
            } else {
                Color::TRANSPARENT
            };
            let radius = if cell.is_today { 16.0 } else { 11.0 };

            let mut cell_inner = column![
                text(cell.day.to_string())
                    .size(12.0)
                    .font(if cell.is_today || is_selected {
                        theme.font_sans_bold
                    } else {
                        theme.font_sans_medium
                    })
                    .color(fg),
            ]
            .align_x(Alignment::Center)
            .spacing(1);

            if !day_events.is_empty() {
                let mut dots = row![].spacing(2).align_y(Alignment::Center);
                for ev in day_events.iter().take(3) {
                    let dot_col = if cell.is_today {
                        c.on_primary
                    } else {
                        parse_event_color(&ev.color, c.primary)
                    };
                    dots = dots.push(
                        container(Space::new().width(4.0).height(4.0)).style(move |_| {
                            container::Style {
                                background: Some(Background::Color(dot_col)),
                                border: Border {
                                    radius: 2.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        }),
                    );
                }
                cell_inner = cell_inner.push(dots);
            }

            let cell_btn = button(
                container(cell_inner)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fixed(34.0))
            .padding(0)
            .style(move |_, status| {
                let fill = match status {
                    button::Status::Hovered | button::Status::Pressed => bg_hover,
                    _ => bg,
                };
                button::Style {
                    background: Some(Background::Color(fill)),
                    text_color: fg,
                    border: Border {
                        radius: radius.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            });

            let cell_el: Element<'_, CalendarShadeMessage> = if cell.in_month {
                cell_btn.on_press(CalendarShadeMessage::SelectDay(cell.day)).into()
            } else {
                cell_btn.into()
            };
            week_row = week_row.push(cell_el);
        }
        grid_col = grid_col.push(week_row);
    }

    let grid_wheel = mouse_area(grid_col).on_scroll(|delta| match delta {
        mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => {
            if y > 0.0 {
                CalendarShadeMessage::StepMonth(-1)
            } else {
                CalendarShadeMessage::StepMonth(1)
            }
        }
    });

    let mut root_col = column![header, month_nav, dow_row, grid_wheel]
        .spacing(10)
        .width(Length::Fill);

    // 5. Google Calendar Agenda + Quick-Add Composer
    let eff_day = state.effective_day(today);
    if calendar.connected || !calendar.events.is_empty() || state.composer_open {
        let divider = container(Space::new().width(Length::Fill).height(1.0)).style(move |_| {
            container::Style {
                background: Some(Background::Color(with_alpha(c.outline_variant, 0.45))),
                ..Default::default()
            }
        });
        root_col = root_col.push(divider);

        let day_label = match eff_day {
            Some(d) if is_cur_month && d == today.day() => "Today".to_string(),
            Some(d) => {
                if let Some(dt) = NaiveDate::from_ymd_opt(state.view_year, state.view_month, d) {
                    format!(
                        "{}, {} {}",
                        weekday_short(dt.weekday()),
                        MONTH_SHORT[(state.view_month.saturating_sub(1)) as usize],
                        d
                    )
                } else {
                    "Events".to_string()
                }
            }
            None => "Events".to_string(),
        };

        let small_circle_btn = |icon: IconName, active: bool, msg: CalendarShadeMessage| {
            let fg = if active { c.on_primary } else { c.on_surface_variant };
            let bg = if active { c.primary } else { Color::TRANSPARENT };
            button(
                container(vector_icon(icon, 13.0, fg))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .padding(0)
            .style(move |_, status| {
                let fill = if active {
                    c.primary
                } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    c.surface_container_highest
                } else {
                    bg
                };
                button::Style {
                    background: Some(Background::Color(fill)),
                    text_color: fg,
                    border: Border {
                        radius: 12.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(msg)
        };

        let agenda_hdr = row![
            text(day_label)
                .size(12.0)
                .font(theme.font_sans_semibold)
                .color(c.on_surface),
            Space::new().width(Length::Fill),
            small_circle_btn(IconName::Refresh, false, CalendarShadeMessage::Refresh),
            small_circle_btn(
                if state.composer_open {
                    IconName::Close
                } else {
                    IconName::Plus
                },
                state.composer_open,
                CalendarShadeMessage::ToggleComposer,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        root_col = root_col.push(agenda_hdr);

        if state.composer_open {
            root_col = root_col.push(view_composer(state, theme));
        }

        let key = state.selected_date_key(today);
        let events = if eff_day.is_some() {
            calendar.events_for_date(&key)
        } else {
            Vec::new()
        };

        if events.is_empty() {
            root_col = root_col.push(
                text(if calendar.syncing {
                    "Syncing calendar…"
                } else {
                    "No events scheduled"
                })
                .size(11.0)
                .font(theme.font_sans)
                .color(c.on_surface_variant),
            );
        } else {
            let mut ev_col = column![].spacing(6).width(Length::Fill);
            for ev in events.into_iter().take(5) {
                let bar_col = parse_event_color(&ev.color, c.primary);
                let time_str = if ev.all_day || ev.time.is_empty() {
                    "All day".to_string()
                } else {
                    ev.time.clone()
                };
                let mut meta = column![
                    text(ev.summary.as_str())
                        .size(12.0)
                        .font(theme.font_sans_semibold)
                        .color(c.on_surface)
                        .wrapping(text::Wrapping::None),
                    text(time_str)
                        .size(10.0)
                        .font(theme.font_sans)
                        .color(c.on_surface_variant),
                ]
                .spacing(1)
                .width(Length::Fill);

                if !ev.location.is_empty() {
                    meta = meta.push(
                        row![
                            vector_icon(IconName::LocationPin, 10.0, c.on_surface_variant),
                            text(ev.location.as_str())
                                .size(10.0)
                                .font(theme.font_sans)
                                .color(c.on_surface_variant)
                                .wrapping(text::Wrapping::None),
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
                        background: Some(Background::Color(c.surface_container_high)),
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                );
            }
            root_col = root_col.push(ev_col);
        }
    }

    root_col.into()
}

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
