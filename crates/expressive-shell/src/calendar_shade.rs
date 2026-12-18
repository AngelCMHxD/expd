use chrono::{Datelike, Local, NaiveDate};
use expressive_core::calendar::{CalendarHandle, CalendarState};
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct CalendarShadeView {
    pub root: gtk4::Box,
    month_label: gtk4::Label,
    grid: gtk4::Grid,
    agenda_title: gtk4::Label,
    agenda_box: gtk4::Box,
    view_year: Cell<i32>,
    view_month: Cell<u32>,
    selected_date: Cell<NaiveDate>,
    state: RefCell<CalendarState>,
}

impl CalendarShadeView {
    pub fn new(cal_handle: Rc<CalendarHandle>) -> Rc<Self> {
        let today = Local::now().date_naive();

        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(14)
            .margin_end(14)
            .hexpand(true)
            .vexpand(true)
            .build();

        // Header: Month Year + Prev / Today / Next / Refresh
        let header = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();

        let month_label = gtk4::Label::builder()
            .css_classes(["qs-title"])
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();

        let prev_btn = gtk4::Button::builder()
            .label("‹")
            .css_classes(["mini-chip"])
            .build();
        let today_btn = gtk4::Button::builder()
            .label("Today")
            .css_classes(["mini-chip"])
            .build();
        let next_btn = gtk4::Button::builder()
            .label("›")
            .css_classes(["mini-chip"])
            .build();
        let refresh_btn = gtk4::Button::builder()
            .label("↻")
            .css_classes(["mini-chip"])
            .tooltip_text("Sync Google Calendar (GOA)")
            .build();

        header.append(&month_label);
        header.append(&prev_btn);
        header.append(&today_btn);
        header.append(&next_btn);
        header.append(&refresh_btn);

        // Weekday header + 6x7 day grid
        let grid = gtk4::Grid::builder()
            .row_spacing(4)
            .column_spacing(4)
            .column_homogeneous(true)
            .build();

        let agenda_title = gtk4::Label::builder()
            .css_classes(["qs-sub"])
            .halign(gtk4::Align::Start)
            .margin_top(4)
            .build();

        let agenda_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .build();
        let agenda_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .child(&agenda_box)
            .build();

        root.append(&header);
        root.append(&grid);
        root.append(&agenda_title);
        root.append(&agenda_scroll);

        let view = Rc::new(Self {
            root,
            month_label,
            grid,
            agenda_title,
            agenda_box,
            view_year: Cell::new(today.year()),
            view_month: Cell::new(today.month()),
            selected_date: Cell::new(today),
            state: RefCell::new(CalendarState::default()),
        });

        {
            let v = Rc::clone(&view);
            prev_btn.connect_clicked(move |_| {
                let (y, m) = (v.view_year.get(), v.view_month.get());
                if m == 1 {
                    v.view_year.set(y - 1);
                    v.view_month.set(12);
                } else {
                    v.view_month.set(m - 1);
                }
                v.rebuild();
            });
        }
        {
            let v = Rc::clone(&view);
            next_btn.connect_clicked(move |_| {
                let (y, m) = (v.view_year.get(), v.view_month.get());
                if m == 12 {
                    v.view_year.set(y + 1);
                    v.view_month.set(1);
                } else {
                    v.view_month.set(m + 1);
                }
                v.rebuild();
            });
        }
        {
            let v = Rc::clone(&view);
            today_btn.connect_clicked(move |_| {
                let now = Local::now().date_naive();
                v.view_year.set(now.year());
                v.view_month.set(now.month());
                v.selected_date.set(now);
                v.rebuild();
            });
        }
        refresh_btn.connect_clicked(move |_| cal_handle.refresh_now());

        view.rebuild();
        view
    }

    pub fn update(self: &Rc<Self>, state: &CalendarState) {
        *self.state.borrow_mut() = state.clone();
        self.rebuild();
    }

    fn rebuild(self: &Rc<Self>) {
        let today = Local::now().date_naive();
        let y = self.view_year.get();
        let m = self.view_month.get();
        let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(today);

        self.month_label
            .set_label(&first.format("%B %Y").to_string());

        while let Some(child) = self.grid.first_child() {
            self.grid.remove(&child);
        }

        for (col, wd) in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"].iter().enumerate() {
            let lbl = gtk4::Label::builder()
                .label(*wd)
                .css_classes(["cal-weekday"])
                .halign(gtk4::Align::Center)
                .build();
            self.grid.attach(&lbl, col as i32, 0, 1, 1);
        }

        let start_col = first.weekday().num_days_from_sunday() as i32;
        let days_in_month = days_in_month(y, m);
        let sel = self.selected_date.get();
        let cal_state = self.state.borrow();

        for day in 1..=days_in_month {
            let Some(date) = NaiveDate::from_ymd_opt(y, m, day) else {
                continue;
            };
            let idx = start_col + (day as i32 - 1);
            let col = idx % 7;
            let row = (idx / 7) + 1;
            let date_str = date.format("%Y-%m-%d").to_string();
            let evs = cal_state.events_for_date(&date_str);

            let cell_box = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(1)
                .halign(gtk4::Align::Center)
                .valign(gtk4::Align::Center)
                .build();
            let num = gtk4::Label::builder()
                .label(&day.to_string())
                .halign(gtk4::Align::Center)
                .build();
            cell_box.append(&num);

            if !evs.is_empty() {
                let dots = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Horizontal)
                    .spacing(2)
                    .halign(gtk4::Align::Center)
                    .build();
                for _ in evs.iter().take(3) {
                    let dot = gtk4::Box::builder()
                        .css_classes(["cal-dot"])
                        .width_request(4)
                        .height_request(4)
                        .build();
                    dots.append(&dot);
                }
                cell_box.append(&dots);
            }

            let mut classes = vec!["cal-day"];
            if date == today {
                classes.push("today");
            }
            if date == sel {
                classes.push("selected");
            }

            let btn = gtk4::Button::builder()
                .child(&cell_box)
                .css_classes(classes)
                .build();
            {
                let v = Rc::clone(self);
                btn.connect_clicked(move |_| {
                    v.selected_date.set(date);
                    v.rebuild();
                });
            }
            self.grid.attach(&btn, col, row, 1, 1);
        }

        // Rebuild Agenda list for selected date
        let sel_str = sel.format("%Y-%m-%d").to_string();
        self.agenda_title
            .set_label(&sel.format("%A, %B %-d").to_string());

        while let Some(child) = self.agenda_box.first_child() {
            self.agenda_box.remove(&child);
        }

        let day_events = cal_state.events_for_date(&sel_str);
        if day_events.is_empty() {
            let empty = gtk4::Label::builder()
                .label("No events scheduled")
                .css_classes(["qs-sub"])
                .halign(gtk4::Align::Start)
                .build();
            self.agenda_box.append(&empty);
        } else {
            for ev in day_events {
                let row = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Horizontal)
                    .spacing(8)
                    .css_classes(["list-row"])
                    .build();
                let time_txt = if ev.all_day || ev.time.is_empty() {
                    "All day".to_string()
                } else {
                    ev.time.clone()
                };
                let t_lbl = gtk4::Label::builder()
                    .label(&time_txt)
                    .css_classes(["mono", "qs-sub"])
                    .width_chars(7)
                    .xalign(0.0)
                    .build();
                let s_lbl = gtk4::Label::builder()
                    .label(&ev.summary)
                    .halign(gtk4::Align::Start)
                    .ellipsize(gtk4::pango::EllipsizeMode::End)
                    .hexpand(true)
                    .build();
                row.append(&t_lbl);
                row.append(&s_lbl);
                self.agenda_box.append(&row);
            }
        }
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
