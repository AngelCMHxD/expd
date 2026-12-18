use chrono::{DateTime, Duration as ChronoDuration, Local};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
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
    pub all_day: bool,
    #[serde(default)]
    pub calendar: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub location: String,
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

pub struct CalendarHandle {
    pub state_rx: watch::Receiver<CalendarState>,
    refresh_tx: mpsc::UnboundedSender<()>,
}

impl CalendarHandle {
    pub fn refresh_now(&self) {
        let _ = self.refresh_tx.send(());
    }
}

fn cache_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expressive-shell")
        .join("calendar-events-v2.json")
}

fn legacy_cache_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expressive-shell")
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
                    events.push(CalendarEvent {
                        id: String::new(),
                        summary,
                        date: date_key.clone(),
                        time: if all_day { "All day".into() } else { time },
                        all_day,
                        calendar,
                        color,
                        location,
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
                    all_day,
                    calendar,
                    color,
                    location,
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
pub fn spawn_calendar(rt: &tokio::runtime::Handle) -> CalendarHandle {
    let initial = load_cached();
    let (state_tx, state_rx) = watch::channel(initial);
    let (refresh_tx, mut refresh_rx) = mpsc::unbounded_channel::<()>();

    rt.spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(900)); // 15 min
        loop {
            tokio::select! {
                _ = tick.tick() => {}
                Some(()) = refresh_rx.recv() => {}
            }
            {
                let mut cur = state_tx.borrow().clone();
                cur.syncing = true;
                let _ = state_tx.send(cur);
            }
            match fetch_goa_calendar().await {
                Ok(Some(next)) => {
                    let _ = state_tx.send(next);
                }
                _ => {
                    let mut cur = state_tx.borrow().clone();
                    cur.syncing = false;
                    let _ = state_tx.send(cur);
                }
            }
        }
    });

    CalendarHandle {
        state_rx,
        refresh_tx,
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
                        all_day,
                        calendar: cal_name.clone(),
                        color: cal_color.clone(),
                        location,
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
