use chrono::{DateTime, Duration as ChronoDuration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch, Notify};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalendarEvent {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub summary: String,
    /// `YYYY-MM-DD`
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub end_time: String,
    #[serde(default)]
    pub all_day: bool,
    #[serde(default)]
    pub calendar: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub html_link: String,
    #[serde(default)]
    pub meet_link: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CalendarState {
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub account_email: String,
    #[serde(default)]
    pub events: Vec<CalendarEvent>,
    #[serde(skip)]
    pub syncing: bool,
}

impl CalendarState {
    pub fn events_for_date(&self, date_str: &str) -> Vec<&CalendarEvent> {
        self.events
            .iter()
            .filter(|e| e.date == date_str)
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct NewCalendarEvent {
    pub summary: String,
    /// `YYYY-MM-DD`
    pub date: String,
    pub all_day: bool,
    /// `HH:MM` (used when `all_day == false`)
    pub start_time: String,
    /// `HH:MM` (used when `all_day == false`)
    pub end_time: String,
    pub location: String,
}

pub struct CalendarHandle {
    pub state_rx: watch::Receiver<CalendarState>,
    refresh_tx: mpsc::UnboundedSender<()>,
    enabled: Arc<AtomicBool>,
    wake: Arc<Notify>,
    state_tx: watch::Sender<CalendarState>,
}

impl CalendarHandle {
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, on: bool) {
        let was = self.enabled.swap(on, Ordering::Relaxed);
        if was == on {
            return;
        }
        if !on {
            let _ = self.state_tx.send(CalendarState::default());
        } else {
            let cached = load_cached();
            let _ = self.state_tx.send(cached);
            self.wake.notify_one();
            let _ = self.refresh_tx.send(());
        }
    }

    pub fn refresh_now(&self) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let _ = self.refresh_tx.send(());
    }

    /// Create an event directly in the user's primary Google Calendar via the
    /// GNOME Online Accounts OAuth2 token, then refresh the agenda immediately.
    /// Falls back to opening the pre-filled Google Calendar web composer if the
    /// API request fails (e.g. offline or read-only token).
    pub fn create_event(&self, rt: &tokio::runtime::Handle, ev: NewCalendarEvent) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let refresh_tx = self.refresh_tx.clone();
        rt.spawn(async move {
            match create_goa_event(&ev).await {
                Ok(()) => {
                    tracing::info!("calendar: created event '{}' on {}", ev.summary, ev.date);
                    let _ = refresh_tx.send(());
                }
                Err(err) => {
                    tracing::warn!(
                        "calendar: direct API create failed ({err}), opening Google Calendar web"
                    );
                    open_google_calendar_create(&ev);
                }
            }
        });
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn normalize_hhmm(raw: &str, fallback: &str) -> String {
    let parts: Vec<&str> = raw.trim().split(':').collect();
    if parts.len() == 2
        && let (Ok(h), Ok(m)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>())
        && h < 24
        && m < 60
    {
        return format!("{h:02}:{m:02}");
    }
    fallback.to_string()
}

pub fn build_event_url(url: &str, fallback_date: &str) -> String {
    let trimmed = url.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        return trimmed.to_string();
    }
    if let Ok(d) = NaiveDate::parse_from_str(fallback_date.trim(), "%Y-%m-%d") {
        return format!(
            "https://calendar.google.com/calendar/r/day/{}/{}/{}",
            d.format("%Y"),
            d.format("%-m"),
            d.format("%-d")
        );
    }
    "https://calendar.google.com/calendar/r".to_string()
}

pub fn open_event_url(url: &str, fallback_date: &str) {
    let target = build_event_url(url, fallback_date);
    let _ = std::process::Command::new("xdg-open")
        .arg(&target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

pub fn clean_html_description(raw: &str) -> String {
    let mut s = raw
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    for tag in ["<br>", "<br/>", "<br />", "<BR>", "<BR/>", "<BR />", "</p>", "</P>", "</div>", "</DIV>", "</li>", "</LI>"] {
        s = s.replace(tag, "\n");
    }
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    let mut lines = Vec::new();
    let mut prev_blank = true;
    for line in decoded.lines() {
        let t = line.trim();
        if t.is_empty() {
            if !prev_blank {
                lines.push("");
                prev_blank = true;
            }
        } else {
            lines.push(t);
            prev_blank = false;
        }
    }
    while lines.last() == Some(&"") {
        lines.pop();
    }
    lines.join("\n")
}

pub fn open_google_calendar_create(ev: &NewCalendarEvent) {
    let base = NaiveDate::parse_from_str(&ev.date, "%Y-%m-%d")
        .unwrap_or_else(|_| Local::now().date_naive());
    let dates_param = if ev.all_day {
        let next = base + ChronoDuration::days(1);
        format!("{}/{}", base.format("%Y%m%d"), next.format("%Y%m%d"))
    } else {
        let st = normalize_hhmm(&ev.start_time, "09:00").replace(':', "");
        let et = normalize_hhmm(&ev.end_time, "10:00").replace(':', "");
        let d = base.format("%Y%m%d");
        format!("{d}T{st}00/{d}T{et}00")
    };

    let mut url = format!(
        "https://calendar.google.com/calendar/render?action=TEMPLATE&dates={dates_param}"
    );
    if !ev.summary.is_empty() {
        url.push_str("&text=");
        url.push_str(&url_encode(&ev.summary));
    }
    if !ev.location.is_empty() {
        url.push_str("&location=");
        url.push_str(&url_encode(&ev.location));
    }

    let _ = std::process::Command::new("xdg-open")
        .arg(&url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

async fn get_goa_token() -> anyhow::Result<Option<(String, String)>> {
    let conn = Connection::session().await?;
    let om = Proxy::new(
        &conn,
        "org.gnome.OnlineAccounts",
        "/org/gnome/OnlineAccounts",
        "org.freedesktop.DBus.ObjectManager",
    )
    .await?;

    let Ok(objects) = om.call::<_, _, ManagedObjects>("GetManagedObjects", &()).await else {
        return Ok(None);
    };

    let mut target_path: Option<String> = None;
    let mut email = String::new();

    for (path, ifaces) in &objects {
        if let Some(acct) = ifaces.get("org.gnome.OnlineAccounts.Account") {
            let provider = acct
                .get("ProviderType")
                .and_then(|v| match &**v {
                    Value::Str(s) => Some(s.as_str()),
                    _ => None,
                })
                .unwrap_or("");
            let cal_disabled = acct
                .get("CalendarDisabled")
                .map(|v| matches!(&**v, Value::Bool(true)))
                .unwrap_or(false);
            if provider == "google"
                && !cal_disabled
                && ifaces.contains_key("org.gnome.OnlineAccounts.OAuth2Based")
            {
                target_path = Some(path.as_str().to_string());
                email = acct
                    .get("PresentationIdentity")
                    .and_then(|v| match &**v {
                        Value::Str(s) => Some(s.as_str().to_string()),
                        _ => None,
                    })
                    .unwrap_or_default();
                break;
            }
        }
    }

    let Some(acct_path) = target_path else {
        return Ok(None);
    };

    let oauth = Proxy::new(
        &conn,
        "org.gnome.OnlineAccounts",
        acct_path.as_str(),
        "org.gnome.OnlineAccounts.OAuth2Based",
    )
    .await?;
    let (token, _expires): (String, i32) = oauth.call("GetAccessToken", &()).await?;
    Ok(Some((token, email)))
}

async fn create_goa_event(ev: &NewCalendarEvent) -> anyhow::Result<()> {
    let Some((token, _email)) = get_goa_token().await? else {
        anyhow::bail!("no Google Online Account configured");
    };

    let base = NaiveDate::parse_from_str(&ev.date, "%Y-%m-%d")?;
    let mut body = serde_json::json!({
        "summary": ev.summary,
    });
    if !ev.location.is_empty() {
        body["location"] = serde_json::json!(ev.location);
    }

    if ev.all_day {
        let next = base + ChronoDuration::days(1);
        body["start"] = serde_json::json!({ "date": base.format("%Y-%m-%d").to_string() });
        body["end"] = serde_json::json!({ "date": next.format("%Y-%m-%d").to_string() });
    } else {
        let start_hhmm = normalize_hhmm(&ev.start_time, "09:00");
        let mut end_hhmm = normalize_hhmm(&ev.end_time, "10:00");
        if end_hhmm <= start_hhmm {
            let sh: u32 = start_hhmm[0..2].parse().unwrap_or(9);
            let sm: u32 = start_hhmm[3..5].parse().unwrap_or(0);
            let eh = (sh + 1).min(23);
            let em = if sh == 23 { 59 } else { sm };
            end_hhmm = format!("{eh:02}:{em:02}");
        }
        let offset = Local::now().offset().to_string();
        let d = base.format("%Y-%m-%d");
        body["start"] = serde_json::json!({ "dateTime": format!("{d}T{start_hhmm}:00{offset}") });
        body["end"] = serde_json::json!({ "dateTime": format!("{d}T{end_hhmm}:00{offset}") });
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()?;
    let resp = client
        .post("https://www.googleapis.com/calendar/v3/calendars/primary/events")
        .bearer_auth(&token)
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        anyhow::bail!("HTTP {status}: {text}");
    }
    Ok(())
}

fn cache_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expd")
        .join("calendar-events-v2.json")
}

fn legacy_cache_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expd")
        .join("calendar-events.json")
}

fn load_cached() -> CalendarState {
    let raw = std::fs::read_to_string(cache_path())
        .or_else(|_| std::fs::read_to_string(legacy_cache_path()));
    let Ok(raw) = raw else {
        return CalendarState::default();
    };
    // v2 `CalendarState` JSON
    if let Ok(st) = serde_json::from_str::<CalendarState>(&raw)
        && (!st.events.is_empty() || st.connected)
    {
        return st;
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return CalendarState::default();
    };
    let connected = val
        .get("connected")
        .and_then(|v| v.as_bool())
        .or_else(|| val.get("status").and_then(|v| v.as_str()).map(|s| s == "ok"))
        .unwrap_or(false);
    let email = val
        .get("account")
        .or_else(|| val.get("account_email"))
        .and_then(|v| v.as_str())
        .or_else(|| {
            val.get("accounts")
                .and_then(|a| a.as_array())
                .and_then(|arr| arr.first())
                .and_then(|v| v.as_str())
        })
        .unwrap_or("")
        .to_string();
    let mut events = Vec::new();
    // Support v1 `fetch-calendar.py` `eventsByDate` map format
    if let Some(by_date) = val.get("eventsByDate").and_then(|v| v.as_object()) {
        for (date_key, list) in by_date {
            if let Some(arr) = list.as_array() {
                for ev in arr {
                    let summary = ev
                        .get("title")
                        .or_else(|| ev.get("summary"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Event")
                        .to_string();
                    let time = ev
                        .get("time")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let all_day = ev
                        .get("allDay")
                        .or_else(|| ev.get("all_day"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(time.is_empty() || time.eq_ignore_ascii_case("all day"));
                    let color = ev
                        .get("color")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let calendar = ev
                        .get("calendar")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let location = ev
                        .get("location")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let end_time = ev
                        .get("end_time")
                        .or_else(|| ev.get("endTime"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let description = clean_html_description(
                        ev.get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or(""),
                    );
                    let html_link = ev
                        .get("html_link")
                        .or_else(|| ev.get("htmlLink"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let meet_link = ev
                        .get("meet_link")
                        .or_else(|| ev.get("meetLink"))
                        .or_else(|| ev.get("hangoutLink"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    events.push(CalendarEvent {
                        id: String::new(),
                        summary,
                        date: date_key.clone(),
                        time: if all_day { "All day".into() } else { time },
                        end_time,
                        all_day,
                        calendar,
                        color,
                        location,
                        description,
                        html_link,
                        meet_link,
                    });
                }
            }
        }
    } else if let Some(arr) = val.get("events").and_then(|v| v.as_array()) {
        for ev in arr {
            let date = ev
                .get("date")
                .or_else(|| ev.get("startDate"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let summary = ev
                .get("summary")
                .or_else(|| ev.get("title"))
                .and_then(|v| v.as_str())
                .unwrap_or("Event")
                .to_string();
            let time = ev
                .get("time")
                .or_else(|| ev.get("startTime"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let all_day = ev
                .get("allDay")
                .or_else(|| ev.get("all_day"))
                .and_then(|v| v.as_bool())
                .unwrap_or(time.is_empty());
            let color = ev
                .get("color")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let calendar = ev
                .get("calendar")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let location = ev
                .get("location")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let end_time = ev
                .get("end_time")
                .or_else(|| ev.get("endTime"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let description = clean_html_description(
                ev.get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or(""),
            );
            let html_link = ev
                .get("html_link")
                .or_else(|| ev.get("htmlLink"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let meet_link = ev
                .get("meet_link")
                .or_else(|| ev.get("meetLink"))
                .or_else(|| ev.get("hangoutLink"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !date.is_empty() {
                events.push(CalendarEvent {
                    id: ev
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    summary,
                    date,
                    time,
                    end_time,
                    all_day,
                    calendar,
                    color,
                    location,
                    description,
                    html_link,
                    meet_link,
                });
            }
        }
    }
    sort_events(&mut events);
    CalendarState {
        connected,
        account_email: email,
        events,
        syncing: false,
    }
}

fn sort_events(events: &mut [CalendarEvent]) {
    events.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| (!a.all_day).cmp(&!b.all_day))
            .then_with(|| a.time.cmp(&b.time))
            .then_with(|| a.summary.to_lowercase().cmp(&b.summary.to_lowercase()))
    });
}

/// Native GOA (`org.gnome.OnlineAccounts`) + Google Calendar HTTPS fetcher.
/// Eliminates `scripts/fetch-calendar.py` completely.
pub fn spawn_calendar(rt: &tokio::runtime::Handle, initial_enabled: bool) -> CalendarHandle {
    let initial = if initial_enabled {
        load_cached()
    } else {
        CalendarState::default()
    };
    let (state_tx, state_rx) = watch::channel(initial);
    let (refresh_tx, mut refresh_rx) = mpsc::unbounded_channel::<()>();
    let enabled = Arc::new(AtomicBool::new(initial_enabled));
    let wake = Arc::new(Notify::new());

    let tx_task = state_tx.clone();
    let en_task = Arc::clone(&enabled);
    let wake_task = Arc::clone(&wake);
    rt.spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(900)); // 15 min
        loop {
            if !en_task.load(Ordering::Relaxed) {
                wake_task.notified().await;
                continue;
            }
            tokio::select! {
                _ = tick.tick() => {}
                Some(()) = refresh_rx.recv() => {}
                _ = wake_task.notified() => {}
            }
            if !en_task.load(Ordering::Relaxed) {
                continue;
            }
            {
                let mut cur = tx_task.borrow().clone();
                cur.syncing = true;
                let _ = tx_task.send(cur);
            }
            match fetch_goa_calendar().await {
                Ok(Some(next)) => {
                    if en_task.load(Ordering::Relaxed) {
                        let _ = tx_task.send(next);
                    }
                }
                _ => {
                    if en_task.load(Ordering::Relaxed) {
                        let mut cur = tx_task.borrow().clone();
                        cur.syncing = false;
                        let _ = tx_task.send(cur);
                    }
                }
            }
        }
    });

    CalendarHandle {
        state_rx,
        refresh_tx,
        enabled,
        wake,
        state_tx,
    }
}

type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

async fn fetch_goa_calendar() -> anyhow::Result<Option<CalendarState>> {
    let conn = Connection::session().await?;
    let om = Proxy::new(
        &conn,
        "org.gnome.OnlineAccounts",
        "/org/gnome/OnlineAccounts",
        "org.freedesktop.DBus.ObjectManager",
    )
    .await?;

    let Ok(objects) = om.call::<_, _, ManagedObjects>("GetManagedObjects", &()).await else {
        return Ok(None);
    };

    let mut target_path: Option<String> = None;
    let mut email = String::new();

    for (path, ifaces) in &objects {
        if let Some(acct) = ifaces.get("org.gnome.OnlineAccounts.Account") {
            let provider = acct
                .get("ProviderType")
                .and_then(|v| match &**v {
                    Value::Str(s) => Some(s.as_str()),
                    _ => None,
                })
                .unwrap_or("");
            let cal_disabled = acct
                .get("CalendarDisabled")
                .map(|v| matches!(&**v, Value::Bool(true)))
                .unwrap_or(false);
            if provider == "google"
                && !cal_disabled
                && ifaces.contains_key("org.gnome.OnlineAccounts.OAuth2Based")
            {
                target_path = Some(path.as_str().to_string());
                email = acct
                    .get("PresentationIdentity")
                    .and_then(|v| match &**v {
                        Value::Str(s) => Some(s.as_str().to_string()),
                        _ => None,
                    })
                    .unwrap_or_default();
                break;
            }
        }
    }

    let Some(acct_path) = target_path else {
        return Ok(None);
    };

    let oauth = Proxy::new(
        &conn,
        "org.gnome.OnlineAccounts",
        acct_path.as_str(),
        "org.gnome.OnlineAccounts.OAuth2Based",
    )
    .await?;
    let (token, _expires): (String, i32) = oauth.call("GetAccessToken", &()).await?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()?;

    let cal_list: serde_json::Value = client
        .get("https://www.googleapis.com/calendar/v3/users/me/calendarList")
        .bearer_auth(&token)
        .send()
        .await?
        .json()
        .await?;

    let today = Local::now().date_naive();
    let start = today - ChronoDuration::days(45);
    let end = today + ChronoDuration::days(90);
    let time_min = format!("{start}T00:00:00Z");
    let time_max = format!("{end}T23:59:59Z");

    let mut all_events = Vec::new();
    if let Some(items) = cal_list.get("items").and_then(|v| v.as_array()) {
        for cal in items {
            let selected = cal
                .get("selected")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            if !selected {
                continue;
            }
            let Some(cal_id) = cal.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            let cal_name = cal
                .get("summaryOverride")
                .or_else(|| cal.get("summary"))
                .and_then(|v| v.as_str())
                .unwrap_or("Calendar")
                .to_string();
            let cal_color = cal
                .get("backgroundColor")
                .and_then(|v| v.as_str())
                .unwrap_or("#4285F4")
                .to_string();

            let encoded_id = cal_id.replace('#', "%23").replace('@', "%40");
            let url = format!(
                "https://www.googleapis.com/calendar/v3/calendars/{encoded_id}/events"
            );
            let Ok(resp) = client
                .get(&url)
                .bearer_auth(&token)
                .query(&[
                    ("singleEvents", "true"),
                    ("orderBy", "startTime"),
                    ("maxResults", "250"),
                    ("timeMin", time_min.as_str()),
                    ("timeMax", time_max.as_str()),
                ])
                .send()
                .await
            else {
                continue;
            };
            let Ok(body) = resp.json::<serde_json::Value>().await else {
                continue;
            };
            if let Some(ev_items) = body.get("items").and_then(|v| v.as_array()) {
                for ev in ev_items {
                    if ev.get("status").and_then(|v| v.as_str()) == Some("cancelled") {
                        continue;
                    }
                    let start_obj = ev.get("start");
                    let (date, time, all_day) =
                        if let Some(d) = start_obj.and_then(|s| s.get("date")).and_then(|v| v.as_str())
                        {
                            (d.get(0..10).unwrap_or(d).to_string(), "All day".to_string(), true)
                        } else if let Some(dt) = start_obj
                            .and_then(|s| s.get("dateTime"))
                            .and_then(|v| v.as_str())
                        {
                            if let Ok(parsed) = DateTime::parse_from_rfc3339(dt) {
                                let local = parsed.with_timezone(&Local);
                                (
                                    local.format("%Y-%m-%d").to_string(),
                                    local.format("%H:%M").to_string(),
                                    false,
                                )
                            } else {
                                (
                                    dt.get(0..10).unwrap_or("").to_string(),
                                    dt.get(11..16).unwrap_or("").to_string(),
                                    false,
                                )
                            }
                        } else {
                            continue;
                        };
                    let end_time = if all_day {
                        String::new()
                    } else if let Some(dt) = ev
                        .get("end")
                        .and_then(|s| s.get("dateTime"))
                        .and_then(|v| v.as_str())
                    {
                        if let Ok(parsed) = DateTime::parse_from_rfc3339(dt) {
                            parsed.with_timezone(&Local).format("%H:%M").to_string()
                        } else {
                            dt.get(11..16).unwrap_or("").to_string()
                        }
                    } else {
                        String::new()
                    };
                    let description = clean_html_description(
                        ev.get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or(""),
                    );
                    let html_link = ev
                        .get("htmlLink")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let meet_link = ev
                        .get("hangoutLink")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| {
                            ev.get("conferenceData")
                                .and_then(|c| c.get("entryPoints"))
                                .and_then(|ep| ep.as_array())
                                .and_then(|arr| {
                                    arr.iter().find_map(|p| {
                                        if p.get("entryPointType").and_then(|v| v.as_str())
                                            == Some("video")
                                        {
                                            p.get("uri")
                                                .and_then(|v| v.as_str())
                                                .map(str::trim)
                                                .filter(|s| !s.is_empty())
                                                .map(str::to_string)
                                        } else {
                                            None
                                        }
                                    })
                                })
                        })
                        .unwrap_or_default();
                    let location = ev
                        .get("location")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    all_events.push(CalendarEvent {
                        id: ev
                            .get("id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        summary: ev
                            .get("summary")
                            .and_then(|v| v.as_str())
                            .unwrap_or("(No title)")
                            .trim()
                            .to_string(),
                        date,
                        time,
                        end_time,
                        all_day,
                        calendar: cal_name.clone(),
                        color: cal_color.clone(),
                        location,
                        description,
                        html_link,
                        meet_link,
                    });
                }
            }
        }
    }

    sort_events(&mut all_events);

    let state = CalendarState {
        connected: true,
        account_email: email,
        events: all_events,
        syncing: false,
    };

    if let Some(parent) = cache_path().parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&state) {
        let _ = std::fs::write(cache_path(), json);
    }

    Ok(Some(state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_html_description_strips_tags_and_decodes_entities() {
        let raw = "<p>Sync with <b>team</b> &amp; review&nbsp;roadmap</p><br/><p>Line 2 &lt;ok&gt; &#39;hi&#39;</p>\n\n";
        assert_eq!(
            clean_html_description(raw),
            "Sync with team & review roadmap\n\nLine 2 <ok> 'hi'"
        );
    }

    #[test]
    fn build_event_url_prefers_http_and_falls_back_to_day() {
        assert_eq!(
            build_event_url("https://calendar.google.com/calendar/event?eid=abc", "2026-12-31"),
            "https://calendar.google.com/calendar/event?eid=abc"
        );
        assert_eq!(
            build_event_url("javascript:alert(1)", "2026-04-07"),
            "https://calendar.google.com/calendar/r/day/2026/4/7"
        );
        assert_eq!(
            build_event_url("", "invalid"),
            "https://calendar.google.com/calendar/r"
        );
    }
}
