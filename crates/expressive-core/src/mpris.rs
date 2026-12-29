use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use zbus::zvariant::{ObjectPath, OwnedValue, Value};
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerInfo {
    pub bus_name: String,
    pub player_name: String,
    pub desktop_entry: String,
    pub title: String,
    pub is_playing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaState {
    pub bus_name: String,
    pub player_name: String,
    pub desktop_entry: String,
    pub title: String,
    pub artist: String,
    pub art_url: String,
    /// Local filesystem path to the album art (resolved from `file://` or cached from `http(s)://`).
    pub local_art_path: String,
    pub is_playing: bool,
    pub can_go_next: bool,
    pub can_go_previous: bool,
    pub can_seek: bool,
    pub can_raise: bool,
    pub length_sec: f64,
    pub position_sec: f64,
    pub track_id: String,
    pub pid: u32,
    pub volume: Option<f64>,
    pub volume_writable: bool,
    pub players: Vec<PlayerInfo>,
}

impl Default for MediaState {
    fn default() -> Self {
        Self {
            bus_name: String::new(),
            player_name: String::new(),
            desktop_entry: String::new(),
            title: String::new(),
            artist: String::new(),
            art_url: String::new(),
            local_art_path: String::new(),
            is_playing: false,
            can_go_next: false,
            can_go_previous: false,
            can_seek: false,
            can_raise: false,
            length_sec: 0.0,
            position_sec: 0.0,
            track_id: String::new(),
            pid: 0,
            volume: None,
            volume_writable: false,
            players: Vec::new(),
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
    SetVolume(f64),
    SelectPlayer(String),
    Raise,
}

pub struct MprisHandle {
    pub state_rx: watch::Receiver<MediaState>,
    pub cmd_tx: mpsc::UnboundedSender<MediaCommand>,
}

/// Native `zbus` MPRIS2 watcher + multi-player controller (zero `playerctl` forks).
pub fn spawn_mpris(rt: &tokio::runtime::Handle) -> MprisHandle {
    let (state_tx, state_rx) = watch::channel(MediaState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<MediaCommand>();

    rt.spawn(async move {
        let Ok(conn) = Connection::session().await else {
            tracing::warn!("MPRIS: failed to connect to session D-Bus");
            return;
        };

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .build()
            .ok();

        let mut current = MediaState::default();
        let mut selected_bus: Option<String> = None;
        let mut last_playing_bus: Option<String> = None;
        let mut readonly_volume_buses: HashSet<String> = HashSet::new();
        let mut art_cache: HashMap<String, String> = HashMap::new();
        let mut pid_cache: HashMap<String, u32> = HashMap::new();
        let dbus_proxy = Proxy::new(
            &conn,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await
        .ok();
        let mut pending_vol: Option<f64> = None;
        let mut vol_flush_at: Option<tokio::time::Instant> = None;
        let mut tick = tokio::time::interval(Duration::from_millis(850));

        loop {
            let vol_sleep = async {
                match vol_flush_at {
                    Some(deadline) => tokio::time::sleep_until(deadline).await,
                    None => std::future::pending::<()>().await,
                }
            };
            tokio::select! {
                _ = tick.tick() => {
                    if let Ok(mut next) = query_players(&conn, dbus_proxy.as_ref(), &mut pid_cache, &mut selected_bus, &mut last_playing_bus, &mut readonly_volume_buses).await {
                        resolve_art_path(&mut next, &http, &mut art_cache).await;
                        if next != current {
                            current = next;
                            let _ = state_tx.send(current.clone());
                        }
                    }
                }
                _ = vol_sleep => {
                    vol_flush_at = None;
                    if let Some(v) = pending_vol.take()
                        && !current.bus_name.is_empty()
                    {
                        let target_bus = current.bus_name.clone();
                        let prev_vol = current.volume;
                        let clamped = v.clamp(0.0, 1.5);
                        let set_ok = handle_command(&conn, &current, MediaCommand::SetVolume(clamped)).await.is_ok();
                        if !set_ok {
                            readonly_volume_buses.insert(target_bus.clone());
                        }
                        if let Ok(mut next) = query_players(&conn, dbus_proxy.as_ref(), &mut pid_cache, &mut selected_bus, &mut last_playing_bus, &mut readonly_volume_buses).await {
                            if next.bus_name == target_bus
                                && let (Some(before), Some(after)) = (prev_vol, next.volume)
                                && (before - clamped).abs() > 0.03
                                && (after - before).abs() < 0.005
                                && (after - clamped).abs() > 0.02
                            {
                                readonly_volume_buses.insert(target_bus);
                                next.volume_writable = false;
                            }
                            resolve_art_path(&mut next, &http, &mut art_cache).await;
                            current = next;
                            let _ = state_tx.send(current.clone());
                        } else {
                            current.volume = Some(clamped);
                            let _ = state_tx.send(current.clone());
                        }
                    }
                }
                Some(cmd) = cmd_rx.recv() => {
                    match cmd {
                        MediaCommand::SetVolume(v) => {
                            if !v.is_finite() {
                                continue;
                            }
                            let clamped = v.clamp(0.0, 1.5);
                            pending_vol = Some(clamped);
                            if vol_flush_at.is_none() {
                                vol_flush_at = Some(tokio::time::Instant::now() + Duration::from_millis(45));
                            }
                            if !current.bus_name.is_empty() {
                                current.volume = Some(clamped);
                                let _ = state_tx.send(current.clone());
                            }
                        }
                        MediaCommand::SelectPlayer(bus) => {
                            pending_vol = None;
                            vol_flush_at = None;
                            selected_bus = Some(bus.clone());
                            last_playing_bus = Some(bus);
                            if let Ok(mut next) = query_players(&conn, dbus_proxy.as_ref(), &mut pid_cache, &mut selected_bus, &mut last_playing_bus, &mut readonly_volume_buses).await {
                                resolve_art_path(&mut next, &http, &mut art_cache).await;
                                current = next;
                                let _ = state_tx.send(current.clone());
                            }
                        }
                        MediaCommand::Raise => {
                            if !current.bus_name.is_empty() {
                                let _ = handle_command(&conn, &current, MediaCommand::Raise).await;
                            }
                        }
                        other => {
                            if !current.bus_name.is_empty() {
                                let _ = handle_command(&conn, &current, other).await;
                                tokio::time::sleep(Duration::from_millis(60)).await;
                                if let Ok(mut next) = query_players(&conn, dbus_proxy.as_ref(), &mut pid_cache, &mut selected_bus, &mut last_playing_bus, &mut readonly_volume_buses).await {
                                    resolve_art_path(&mut next, &http, &mut art_cache).await;
                                    current = next;
                                    let _ = state_tx.send(current.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
    });

    MprisHandle { state_rx, cmd_tx }
}

async fn resolve_art_path(
    st: &mut MediaState,
    http: &Option<reqwest::Client>,
    cache: &mut HashMap<String, String>,
) {
    let url = st.art_url.trim();
    if url.is_empty() {
        st.local_art_path.clear();
        return;
    }
    if let Some(raw_path) = url.strip_prefix("file://") {
        let decoded = percent_decode(raw_path);
        if std::path::Path::new(&decoded).exists() {
            st.local_art_path = decoded;
            return;
        }
    }
    if std::path::Path::new(url).exists() {
        st.local_art_path = url.to_string();
        return;
    }
    if let Some(cached) = cache.get(url) {
        if std::path::Path::new(cached).exists() {
            st.local_art_path = cached.clone();
            return;
        }
    }
    if (url.starts_with("http://") || url.starts_with("https://"))
        && let Some(client) = http
        && let Ok(resp) = client.get(url).send().await
        && resp.status().is_success()
        && let Ok(bytes) = resp.bytes().await
        && !bytes.is_empty()
    {
        let dir = dirs::runtime_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("expd-art");
        let _ = std::fs::create_dir_all(&dir);
        // Simple FNV-1a filename hash
        let mut h: u64 = 14695981039346656037;
        for b in url.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(1099511628211);
        }
        let path = dir.join(format!("art_{h:016x}.img"));
        if std::fs::write(&path, &bytes).is_ok() {
            let p_str = path.to_string_lossy().to_string();
            cache.insert(url.to_string(), p_str.clone());
            st.local_art_path = p_str;
        }
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(v) = u8::from_str_radix(hex, 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

async fn handle_command(
    conn: &Connection,
    state: &MediaState,
    cmd: MediaCommand,
) -> zbus::Result<()> {
    if matches!(cmd, MediaCommand::Raise) {
        let root_proxy = Proxy::new(
            conn,
            state.bus_name.as_str(),
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2",
        )
        .await?;
        let _: () = root_proxy.call("Raise", &()).await?;
        return Ok(());
    }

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
        MediaCommand::SetVolume(vol) => {
            let clamped = vol.clamp(0.0, 1.5);
            proxy.set_property("Volume", clamped).await?;
        }
        MediaCommand::SelectPlayer(_) | MediaCommand::Raise => {}
    }
    Ok(())
}

fn is_mpris_volume_readonly_bus(bus_name: &str) -> bool {
    let tok = bus_name
        .trim_start_matches("org.mpris.MediaPlayer2.")
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        tok.as_str(),
        "chromium"
            | "chrome"
            | "helium"
            | "brave"
            | "vivaldi"
            | "edge"
            | "opera"
            | "firefox"
            | "zen"
            | "librewolf"
            | "floorp"
    )
}

async fn query_players(
    conn: &Connection,
    dbus_proxy: Option<&Proxy<'_>>,
    pid_cache: &mut HashMap<String, u32>,
    selected_bus: &mut Option<String>,
    last_playing_bus: &mut Option<String>,
    readonly_volume_buses: &mut HashSet<String>,
) -> zbus::Result<MediaState> {
    let owned_dbus;
    let dbus = match dbus_proxy {
        Some(p) => p,
        None => {
            owned_dbus = Proxy::new(
                conn,
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
            )
            .await?;
            &owned_dbus
        }
    };
    let names: Vec<String> = dbus.call("ListNames", &()).await?;
    let mpris_names: Vec<String> = names
        .into_iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .collect();
    pid_cache.retain(|k, _| mpris_names.iter().any(|n| n == k));

    let mut inspected: Vec<MediaState> = Vec::new();
    for bus_name in mpris_names {
        let Ok(st) = inspect_player(conn, dbus, pid_cache, &bus_name).await else {
            continue;
        };
        if !st.is_playing && st.title.is_empty() && !st.can_go_next && !st.can_go_previous {
            continue;
        }
        inspected.push(st);
    }

    if inspected.is_empty() {
        *selected_bus = None;
        *last_playing_bus = None;
        readonly_volume_buses.clear();
        return Ok(MediaState::default());
    }

    readonly_volume_buses.retain(|bus| inspected.iter().any(|p| &p.bus_name == bus));

    // Track playing player for sticky selection (matches `Media.qml` L41-52)
    if let Some(playing) = inspected.iter().find(|p| p.is_playing) {
        *last_playing_bus = Some(playing.bus_name.clone());
    }
    if let Some(sel) = selected_bus.as_ref()
        && !inspected.iter().any(|p| &p.bus_name == sel)
    {
        *selected_bus = None;
    }
    if let Some(last) = last_playing_bus.as_ref()
        && !inspected.iter().any(|p| &p.bus_name == last)
    {
        *last_playing_bus = None;
    }

    let player_summaries: Vec<PlayerInfo> = inspected
        .iter()
        .map(|p| PlayerInfo {
            bus_name: p.bus_name.clone(),
            player_name: p.player_name.clone(),
            desktop_entry: p.desktop_entry.clone(),
            title: p.title.clone(),
            is_playing: p.is_playing,
        })
        .collect();

    // Priority: user-selected -> currently playing -> last playing -> first with title -> first
    let chosen_idx = selected_bus
        .as_ref()
        .and_then(|b| inspected.iter().position(|p| &p.bus_name == b))
        .or_else(|| inspected.iter().position(|p| p.is_playing))
        .or_else(|| {
            last_playing_bus
                .as_ref()
                .and_then(|b| inspected.iter().position(|p| &p.bus_name == b))
        })
        .or_else(|| inspected.iter().position(|p| !p.title.is_empty()))
        .unwrap_or(0);

    let mut chosen = inspected.swap_remove(chosen_idx);
    chosen.volume_writable = chosen.volume.is_some()
        && !is_mpris_volume_readonly_bus(&chosen.bus_name)
        && !readonly_volume_buses.contains(&chosen.bus_name);
    chosen.players = player_summaries;
    Ok(chosen)
}

async fn inspect_player(
    conn: &Connection,
    dbus: &Proxy<'_>,
    pid_cache: &mut HashMap<String, u32>,
    bus_name: &str,
) -> zbus::Result<MediaState> {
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
    let desktop_entry: String = root.get_property("DesktopEntry").await.unwrap_or_default();
    let can_raise: bool = root.get_property("CanRaise").await.unwrap_or(false);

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
    let volume: Option<f64> = player
        .get_property::<f64>("Volume")
        .await
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0);
    let pid: u32 = if let Some(&cached) = pid_cache.get(bus_name) {
        cached
    } else {
        let resolved = dbus
            .call::<_, _, u32>("GetConnectionUnixProcessID", &(bus_name,))
            .await
            .unwrap_or(0);
        if resolved > 0 {
            pid_cache.insert(bus_name.to_string(), resolved);
        }
        resolved
    };

    Ok(MediaState {
        bus_name: bus_name.to_string(),
        player_name: identity,
        desktop_entry,
        title,
        artist,
        art_url,
        local_art_path: String::new(),
        is_playing,
        can_go_next,
        can_go_previous,
        can_seek,
        can_raise,
        length_sec: (length_us as f64 / 1_000_000.0).max(0.0),
        position_sec: (pos_us as f64 / 1_000_000.0).max(0.0),
        track_id,
        pid,
        volume,
        volume_writable: false,
        players: Vec::new(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_mpris_buses_marked_readonly_volume() {
        assert!(is_mpris_volume_readonly_bus(
            "org.mpris.MediaPlayer2.chromium.instance180211"
        ));
        assert!(is_mpris_volume_readonly_bus(
            "org.mpris.MediaPlayer2.firefox.instance_1_23"
        ));
        assert!(is_mpris_volume_readonly_bus(
            "org.mpris.MediaPlayer2.helium.instance99"
        ));
        assert!(!is_mpris_volume_readonly_bus(
            "org.mpris.MediaPlayer2.plasma-browser-integration"
        ));
        assert!(!is_mpris_volume_readonly_bus(
            "org.mpris.MediaPlayer2.spotify"
        ));
        assert!(!is_mpris_volume_readonly_bus(
            "org.mpris.MediaPlayer2.mpv"
        ));
    }
}
