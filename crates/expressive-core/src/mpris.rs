use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use zbus::zvariant::{ObjectPath, OwnedValue, Value};
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, PartialEq)]
pub struct MediaState {
    pub bus_name: String,
    pub player_name: String,
    pub title: String,
    pub artist: String,
    pub art_url: String,
    pub is_playing: bool,
    pub can_go_next: bool,
    pub can_go_previous: bool,
    pub can_seek: bool,
    pub length_sec: f64,
    pub position_sec: f64,
    pub track_id: String,
}

impl Default for MediaState {
    fn default() -> Self {
        Self {
            bus_name: String::new(),
            player_name: String::new(),
            title: String::new(),
            artist: String::new(),
            art_url: String::new(),
            is_playing: false,
            can_go_next: false,
            can_go_previous: false,
            can_seek: false,
            length_sec: 0.0,
            position_sec: 0.0,
            track_id: String::new(),
        }
    }
}

impl MediaState {
    pub fn has_player(&self) -> bool {
        !self.bus_name.is_empty() && !self.title.is_empty()
    }

    pub fn progress(&self) -> f64 {
        if self.length_sec > 0.0 {
            (self.position_sec / self.length_sec).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone)]
pub enum MediaCommand {
    TogglePlay,
    Next,
    Previous,
    SeekFraction(f64),
}

pub struct MprisHandle {
    pub state_rx: watch::Receiver<MediaState>,
    pub cmd_tx: mpsc::UnboundedSender<MediaCommand>,
}

/// Native `zbus` MPRIS2 watcher + controller (zero `playerctl` forks).
pub fn spawn_mpris(rt: &tokio::runtime::Handle) -> MprisHandle {
    let (state_tx, state_rx) = watch::channel(MediaState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<MediaCommand>();

    rt.spawn(async move {
        let Ok(conn) = Connection::session().await else {
            tracing::warn!("MPRIS: failed to connect to session D-Bus");
            return;
        };

        let mut current = MediaState::default();
        let mut tick = tokio::time::interval(Duration::from_millis(850));

        loop {
            tokio::select! {
                _ = tick.tick() => {
                    if let Ok(next) = query_best_player(&conn).await
                        && next != current
                    {
                        current = next;
                        let _ = state_tx.send(current.clone());
                    }
                }
                Some(cmd) = cmd_rx.recv() => {
                    if !current.bus_name.is_empty() {
                        let _ = handle_command(&conn, &current, cmd).await;
                        tokio::time::sleep(Duration::from_millis(60)).await;
                        if let Ok(next) = query_best_player(&conn).await {
                            current = next;
                            let _ = state_tx.send(current.clone());
                        }
                    }
                }
            }
        }
    });

    MprisHandle { state_rx, cmd_tx }
}

async fn handle_command(
    conn: &Connection,
    state: &MediaState,
    cmd: MediaCommand,
) -> zbus::Result<()> {
    let proxy = Proxy::new(
        conn,
        state.bus_name.as_str(),
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
    )
    .await?;

    match cmd {
        MediaCommand::TogglePlay => {
            let _: () = proxy.call("PlayPause", &()).await?;
        }
        MediaCommand::Next => {
            let _: () = proxy.call("Next", &()).await?;
        }
        MediaCommand::Previous => {
            let _: () = proxy.call("Previous", &()).await?;
        }
        MediaCommand::SeekFraction(frac) => {
            if state.can_seek && state.length_sec > 0.0 && !state.track_id.is_empty() {
                let target_us = (frac.clamp(0.0, 1.0) * state.length_sec * 1_000_000.0) as i64;
                if let Ok(obj_path) = ObjectPath::try_from(state.track_id.as_str()) {
                    let _: () = proxy.call("SetPosition", &(obj_path, target_us)).await?;
                }
            }
        }
    }
    Ok(())
}

async fn query_best_player(conn: &Connection) -> zbus::Result<MediaState> {
    let dbus = Proxy::new(
        conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await?;
    let names: Vec<String> = dbus.call("ListNames", &()).await?;
    let mpris_names: Vec<String> = names
        .into_iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .collect();

    let mut fallback: Option<MediaState> = None;

    for bus_name in mpris_names {
        let Ok(st) = inspect_player(conn, &bus_name).await else {
            continue;
        };
        if st.is_playing {
            return Ok(st);
        }
        if fallback.is_none() && !st.title.is_empty() {
            fallback = Some(st);
        }
    }

    Ok(fallback.unwrap_or_default())
}

async fn inspect_player(conn: &Connection, bus_name: &str) -> zbus::Result<MediaState> {
    let player = Proxy::new(
        conn,
        bus_name,
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
    )
    .await?;
    let root = Proxy::new(
        conn,
        bus_name,
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2",
    )
    .await?;

    let status: String = player
        .get_property("PlaybackStatus")
        .await
        .unwrap_or_default();
    let is_playing = status == "Playing";

    let identity: String = root.get_property("Identity").await.unwrap_or_else(|_| {
        bus_name
            .trim_start_matches("org.mpris.MediaPlayer2.")
            .to_string()
    });

    let metadata: HashMap<String, OwnedValue> =
        player.get_property("Metadata").await.unwrap_or_default();

    let title = extract_string(&metadata, "xesam:title").unwrap_or_default();
    let artist = extract_artists(&metadata);
    let art_url = extract_string(&metadata, "mpris:artUrl").unwrap_or_default();
    let track_id = extract_object_path(&metadata, "mpris:trackid").unwrap_or_default();
    let length_us = extract_i64_or_u64(&metadata, "mpris:length").unwrap_or(0);
    let pos_us: i64 = player.get_property("Position").await.unwrap_or(0);

    let can_go_next: bool = player.get_property("CanGoNext").await.unwrap_or(true);
    let can_go_previous: bool = player.get_property("CanGoPrevious").await.unwrap_or(true);
    let can_seek: bool = player.get_property("CanSeek").await.unwrap_or(false);

    Ok(MediaState {
        bus_name: bus_name.to_string(),
        player_name: identity,
        title,
        artist,
        art_url,
        is_playing,
        can_go_next,
        can_go_previous,
        can_seek,
        length_sec: (length_us as f64 / 1_000_000.0).max(0.0),
        position_sec: (pos_us as f64 / 1_000_000.0).max(0.0),
        track_id,
    })
}

fn extract_string(meta: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    let val = meta.get(key)?;
    match &**val {
        Value::Str(s) => Some(s.as_str().to_string()),
        _ => None,
    }
}

fn extract_object_path(meta: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    let val = meta.get(key)?;
    match &**val {
        Value::ObjectPath(p) => Some(p.as_str().to_string()),
        Value::Str(s) => Some(s.as_str().to_string()),
        _ => None,
    }
}

fn extract_artists(meta: &HashMap<String, OwnedValue>) -> String {
    let Some(val) = meta.get("xesam:artist") else {
        return String::new();
    };
    match &**val {
        Value::Array(arr) => arr
            .iter()
            .filter_map(|item| match item {
                Value::Str(s) => Some(s.as_str().to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(", "),
        Value::Str(s) => s.as_str().to_string(),
        _ => String::new(),
    }
}

fn extract_i64_or_u64(meta: &HashMap<String, OwnedValue>, key: &str) -> Option<i64> {
    let val = meta.get(key)?;
    match &**val {
        Value::I64(n) => Some(*n),
        Value::U64(n) => Some(*n as i64),
        Value::I32(n) => Some(*n as i64),
        Value::U32(n) => Some(*n as i64),
        _ => None,
    }
}
