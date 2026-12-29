use libpulse_binding as pulse;
use pulse::callbacks::ListResult;
use pulse::context::subscribe::{Facility, InterestMaskSet};
use pulse::context::{Context, FlagSet as ContextFlagSet, State as ContextState};
use pulse::mainloop::standard::{IterateResult, Mainloop};
use pulse::proplist::Proplist;
use pulse::volume::{ChannelVolumes, Volume};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};

#[derive(Debug, Clone, PartialEq)]
pub struct AudioDevice {
    pub name: String,
    pub description: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppAudioStream {
    pub index: u32,
    pub name: String,
    pub binary: String,
    pub app_id: String,
    pub media_name: String,
    pub pid: u32,
    pub volume: f64,
    pub muted: bool,
    pub corked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SavedAppVolume {
    pub key: String,
    pub name: String,
    pub binary: String,
    pub volume: f64,
    pub muted: bool,
    pub pending: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioCardProfile {
    pub name: String,
    pub description: String,
    pub available: bool,
    pub sinks: u32,
    pub sources: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioCard {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub active_profile: String,
    pub profiles: Vec<AudioCardProfile>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioState {
    pub connected: bool,
    pub volume: f64,
    pub muted: bool,
    pub mic_volume: f64,
    pub mic_muted: bool,
    pub default_sink: String,
    pub default_source: String,
    pub sinks: Vec<AudioDevice>,
    pub sources: Vec<AudioDevice>,
    pub app_streams: Vec<AppAudioStream>,
    pub saved_app_volumes: Vec<SavedAppVolume>,
    pub cards: Vec<AudioCard>,
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            connected: false,
            volume: 0.5,
            muted: false,
            mic_volume: 0.5,
            mic_muted: false,
            default_sink: String::new(),
            default_source: String::new(),
            sinks: Vec::new(),
            sources: Vec::new(),
            app_streams: Vec::new(),
            saved_app_volumes: Vec::new(),
            cards: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum AudioCommand {
    SetVolume(f64),
    ToggleMute,
    SetMicVolume(f64),
    ToggleMicMute,
    SetDefaultSink(String),
    SetDefaultSource(String),
    SetAppVolume(u32, f64),
    SetAppMute { index: u32, muted: bool },
    ToggleAppMute(u32),
    SetPendingAppVolume {
        key: String,
        name: String,
        binary: String,
        volume: f64,
    },
    TogglePendingAppMute {
        key: String,
        name: String,
        binary: String,
    },
    SetCardProfile(String, String),
}

pub struct AudioHandle {
    pub state_rx: watch::Receiver<AudioState>,
    pub cmd_tx: mpsc::UnboundedSender<AudioCommand>,
}

impl AudioHandle {
    pub fn set_volume(&self, v: f64) {
        let _ = self.cmd_tx.send(AudioCommand::SetVolume(v.clamp(0.0, 1.5)));
    }
    pub fn toggle_mute(&self) {
        let _ = self.cmd_tx.send(AudioCommand::ToggleMute);
    }
    pub fn set_mic_volume(&self, v: f64) {
        let _ = self.cmd_tx.send(AudioCommand::SetMicVolume(v.clamp(0.0, 1.5)));
    }
    pub fn toggle_mic_mute(&self) {
        let _ = self.cmd_tx.send(AudioCommand::ToggleMicMute);
    }
    pub fn set_default_sink(&self, name: String) {
        let _ = self.cmd_tx.send(AudioCommand::SetDefaultSink(name));
    }
    pub fn set_default_source(&self, name: String) {
        let _ = self.cmd_tx.send(AudioCommand::SetDefaultSource(name));
    }
    pub fn set_app_volume(&self, idx: u32, v: f64) {
        let _ = self.cmd_tx.send(AudioCommand::SetAppVolume(idx, v.clamp(0.0, 1.5)));
    }
    pub fn set_app_mute(&self, idx: u32, muted: bool) {
        let _ = self
            .cmd_tx
            .send(AudioCommand::SetAppMute { index: idx, muted });
    }
    pub fn toggle_app_mute(&self, idx: u32) {
        let _ = self.cmd_tx.send(AudioCommand::ToggleAppMute(idx));
    }
    pub fn set_pending_app_volume(&self, key: String, name: String, binary: String, v: f64) {
        if !v.is_finite() {
            return;
        }
        let _ = self.cmd_tx.send(AudioCommand::SetPendingAppVolume {
            key,
            name,
            binary,
            volume: v.clamp(0.0, 1.5),
        });
    }
    pub fn toggle_pending_app_mute(&self, key: String, name: String, binary: String) {
        let _ = self.cmd_tx.send(AudioCommand::TogglePendingAppMute { key, name, binary });
    }
    pub fn set_card_profile(&self, card_name: String, profile_name: String) {
        let _ = self
            .cmd_tx
            .send(AudioCommand::SetCardProfile(card_name, profile_name));
    }
}

struct PendingEnforcement {
    app_key: String,
    index: u32,
    volume: f64,
    muted: bool,
    started_at: Instant,
    last_applied: Option<Instant>,
}

struct SharedPulse {
    state: AudioState,
    sink_channels: u8,
    source_channels: u8,
    app_channels: HashMap<u32, u8>,
    raw_stream_levels: HashMap<u32, (f64, bool)>,
    saved_apps: HashMap<String, SavedAppVolume>,
    enforcements: Vec<PendingEnforcement>,
    needs_refresh: bool,
    tx: watch::Sender<AudioState>,
}

impl SharedPulse {
    fn sync_saved_apps(&mut self) {
        let mut list: Vec<SavedAppVolume> = self.saved_apps.values().cloned().collect();
        list.sort_by(|a, b| a.key.cmp(&b.key));
        self.state.saved_app_volumes = list;
    }

    fn publish(&self) {
        let _ = self.tx.send(self.state.clone());
    }
}

fn normalize_app_key(s: &str) -> String {
    s.trim().to_ascii_lowercase()
}

fn unescape_wp_key(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('s') => out.push(' '),
                Some('o') => out.push('('),
                Some('c') => out.push(')'),
                Some('e') => out.push('='),
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_wireplumber_stream_properties(contents: &str) -> HashMap<String, SavedAppVolume> {
    let mut map = HashMap::new();
    for line in contents.lines() {
        let Some(rest) = line.strip_prefix("Output/Audio:application.name:") else {
            continue;
        };
        let Some((raw_app, json_str)) = rest.split_once('=') else {
            continue;
        };
        let app_name = unescape_wp_key(raw_app).trim().to_string();
        let key = normalize_app_key(&app_name);
        if key.is_empty()
            || key == "expd-sounds"
            || key.starts_with("cpal-pulseaudio-")
            || key.starts_with("pw-loopback-")
        {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str.trim()) else {
            continue;
        };
        let Some(obj) = val.as_object() else {
            continue;
        };
        let linear_vol = obj
            .get("channelVolumes")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                let vals: Vec<f64> = arr
                    .iter()
                    .filter_map(|item| item.as_f64())
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .collect();
                if vals.is_empty() {
                    None
                } else {
                    Some(vals.iter().sum::<f64>() / vals.len() as f64)
                }
            })
            .or_else(|| {
                obj.get("volume")
                    .and_then(|v| v.as_f64())
                    .filter(|v| v.is_finite() && *v >= 0.0)
            });
        let Some(linear_vol) = linear_vol else {
            continue;
        };
        let volume = linear_vol.max(0.0).cbrt().clamp(0.0, 1.5);
        let muted = obj.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
        map.insert(
            key.clone(),
            SavedAppVolume {
                key,
                name: app_name,
                binary: String::new(),
                volume,
                muted,
                pending: false,
            },
        );
    }
    map
}

fn load_wireplumber_stream_properties() -> HashMap<String, SavedAppVolume> {
    let path = dirs::state_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/state")))
        .map(|d| d.join("wireplumber/stream-properties"));
    let Some(path) = path else {
        return HashMap::new();
    };
    match std::fs::read_to_string(path) {
        Ok(contents) => parse_wireplumber_stream_properties(&contents),
        Err(_) => HashMap::new(),
    }
}

fn tokens_match(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    if a.len() >= 3 && b.contains(a) {
        return true;
    }
    if b.len() >= 3 && a.contains(b) {
        return true;
    }
    false
}

fn stream_matches_tokens(stream: &AppAudioStream, key: &str, name: &str, binary: &str) -> bool {
    let s_name = normalize_app_key(&stream.name);
    let s_bin = normalize_app_key(&stream.binary);
    for raw in [key, name, binary] {
        let tok = normalize_app_key(raw);
        if tok.is_empty() || tok == "plasma-browser-integration" {
            continue;
        }
        if tokens_match(&s_name, &tok) || tokens_match(&s_bin, &tok) {
            return true;
        }
    }
    false
}

fn find_saved_key(
    saved_apps: &HashMap<String, SavedAppVolume>,
    key: &str,
    name: &str,
    binary: &str,
) -> Option<String> {
    let k = normalize_app_key(key);
    let n = normalize_app_key(name);
    let b = normalize_app_key(binary);

    for exact in [&k, &n, &b] {
        if !exact.is_empty() && saved_apps.contains_key(exact.as_str()) {
            return Some(exact.clone());
        }
    }

    for (entry_key, entry) in saved_apps {
        let e_name = normalize_app_key(&entry.name);
        let e_bin = normalize_app_key(&entry.binary);
        for tok in [&k, &n, &b] {
            if tok.is_empty() || tok == "plasma-browser-integration" {
                continue;
            }
            if tokens_match(entry_key, tok)
                || tokens_match(&e_name, tok)
                || tokens_match(&e_bin, tok)
            {
                return Some(entry_key.clone());
            }
        }
    }
    None
}

/// Native `libpulse-binding` event-driven client talking directly to PipeWire-Pulse.
/// Eliminates all `wpctl` and `pactl` subprocess forks.
pub fn spawn_audio() -> AudioHandle {
    let (tx, rx) = watch::channel(AudioState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<AudioCommand>();

    std::thread::Builder::new()
        .name("pulse-audio".into())
        .spawn(move || {
            loop {
                run_pulse_session(&tx, &mut cmd_rx);
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        })
        .ok();

    AudioHandle {
        state_rx: rx,
        cmd_tx,
    }
}

fn volume_to_f64(cv: &ChannelVolumes) -> f64 {
    let avg = cv.avg().0 as f64;
    (avg / Volume::NORMAL.0 as f64).clamp(0.0, 1.5)
}

fn f64_to_cv(v: f64, channels: u8) -> ChannelVolumes {
    let raw = (v.clamp(0.0, 1.5) * Volume::NORMAL.0 as f64).round() as u32;
    let mut cv = ChannelVolumes::default();
    cv.set(channels.max(1), Volume(raw));
    cv
}

fn run_pulse_session(
    tx: &watch::Sender<AudioState>,
    cmd_rx: &mut mpsc::UnboundedReceiver<AudioCommand>,
) {
    let Some(mut mainloop) = Mainloop::new() else {
        return;
    };
    let mut proplist = Proplist::new().unwrap();
    let _ = proplist.set_str(pulse::proplist::properties::APPLICATION_NAME, "expd");

    let Some(mut context) = Context::new_with_proplist(&mainloop, "expressive-audio", &proplist)
    else {
        return;
    };
    if context.connect(None, ContextFlagSet::NOFLAGS, None).is_err() {
        return;
    }

    // Wait for Ready
    loop {
        match mainloop.iterate(true) {
            IterateResult::Success(_) => {}
            _ => return,
        }
        match context.get_state() {
            ContextState::Ready => break,
            ContextState::Failed | ContextState::Terminated => return,
            _ => {}
        }
    }

    let initial_saved = load_wireplumber_stream_properties();
    let mut initial_saved_vec: Vec<SavedAppVolume> = initial_saved.values().cloned().collect();
    initial_saved_vec.sort_by(|a, b| a.key.cmp(&b.key));

    let shared = Rc::new(RefCell::new(SharedPulse {
        state: AudioState {
            connected: true,
            saved_app_volumes: initial_saved_vec,
            ..AudioState::default()
        },
        sink_channels: 2,
        source_channels: 2,
        app_channels: HashMap::new(),
        raw_stream_levels: HashMap::new(),
        saved_apps: initial_saved,
        enforcements: Vec::new(),
        needs_refresh: true,
        tx: tx.clone(),
    }));

    // Subscribe to real-time PipeWire-Pulse server/sink/source/sink-input/card events
    {
        let sh = Rc::clone(&shared);
        context.set_subscribe_callback(Some(Box::new(move |fac, _op, _idx| {
            if matches!(
                fac,
                Some(
                    Facility::Sink
                        | Facility::Source
                        | Facility::SinkInput
                        | Facility::Card
                        | Facility::Server
                )
            ) {
                sh.borrow_mut().needs_refresh = true;
            }
        })));
    }
    context.subscribe(
        InterestMaskSet::SINK
            | InterestMaskSet::SOURCE
            | InterestMaskSet::SINK_INPUT
            | InterestMaskSet::CARD
            | InterestMaskSet::SERVER,
        |_| {},
    );

    loop {
        // Trigger full introspection refresh whenever an event arrived
        if shared.borrow().needs_refresh {
            shared.borrow_mut().needs_refresh = false;
            trigger_refresh(&context, &shared);
        }

        // Drain pending UI commands
        while let Ok(cmd) = cmd_rx.try_recv() {
            apply_command(&mut context, &shared, cmd);
        }

        // Non-blocking pump + short sleep keeps latency ~12ms and idle CPU ~0%
        for _ in 0..8 {
            match mainloop.iterate(false) {
                IterateResult::Success(n) if n > 0 => continue,
                IterateResult::Success(_) => break,
                _ => return,
            }
        }

        // Immediately enforce any pending app volume/mute overrides on newly created streams
        if process_pending_enforcements(&mut context, &shared) {
            let _ = mainloop.iterate(false);
        }

        match context.get_state() {
            ContextState::Failed | ContextState::Terminated => return,
            _ => {}
        }

        std::thread::sleep(std::time::Duration::from_millis(12));
    }
}

fn trigger_refresh(context: &Context, shared: &Rc<RefCell<SharedPulse>>) {
    let introspect = context.introspect();

    let sh = Rc::clone(shared);
    introspect.get_server_info(move |info| {
        let mut s = sh.borrow_mut();
        s.state.default_sink = info
            .default_sink_name
            .as_ref()
            .map(|c| c.to_string())
            .unwrap_or_default();
        s.state.default_source = info
            .default_source_name
            .as_ref()
            .map(|c| c.to_string())
            .unwrap_or_default();
        s.publish();
    });

    let sinks_buf = Rc::new(RefCell::new(Vec::<AudioDevice>::new()));
    let sh_sinks = Rc::clone(shared);
    let sb = Rc::clone(&sinks_buf);
    introspect.get_sink_info_list(move |res| match res {
        ListResult::Item(info) => {
            let name = info.name.as_ref().map(|c| c.to_string()).unwrap_or_default();
            let desc = info
                .description
                .as_ref()
                .map(|c| c.to_string())
                .unwrap_or_else(|| name.clone());
            let mut s = sh_sinks.borrow_mut();
            let is_def = !name.is_empty() && name == s.state.default_sink;
            if is_def {
                s.state.volume = volume_to_f64(&info.volume);
                s.state.muted = info.mute;
                s.sink_channels = info.volume.len();
            }
            sb.borrow_mut().push(AudioDevice {
                name,
                description: desc,
                is_default: is_def,
            });
        }
        ListResult::End => {
            let mut s = sh_sinks.borrow_mut();
            s.state.sinks = sb.borrow().clone();
            s.publish();
        }
        ListResult::Error => {}
    });

    let sources_buf = Rc::new(RefCell::new(Vec::<AudioDevice>::new()));
    let sh_src = Rc::clone(shared);
    let srcb = Rc::clone(&sources_buf);
    introspect.get_source_info_list(move |res| match res {
        ListResult::Item(info) => {
            // Skip monitor sources
            if info.monitor_of_sink.is_some() {
                return;
            }
            let name = info.name.as_ref().map(|c| c.to_string()).unwrap_or_default();
            let desc = info
                .description
                .as_ref()
                .map(|c| c.to_string())
                .unwrap_or_else(|| name.clone());
            let mut s = sh_src.borrow_mut();
            let is_def = !name.is_empty() && name == s.state.default_source;
            if is_def {
                s.state.mic_volume = volume_to_f64(&info.volume);
                s.state.mic_muted = info.mute;
                s.source_channels = info.volume.len();
            }
            srcb.borrow_mut().push(AudioDevice {
                name,
                description: desc,
                is_default: is_def,
            });
        }
        ListResult::End => {
            let mut s = sh_src.borrow_mut();
            s.state.sources = srcb.borrow().clone();
            s.publish();
        }
        ListResult::Error => {}
    });

    let apps_buf = Rc::new(RefCell::new(Vec::<AppAudioStream>::new()));
    let sh_apps = Rc::clone(shared);
    let ab = Rc::clone(&apps_buf);
    introspect.get_sink_input_info_list(move |res| match res {
        ListResult::Item(info) => {
            let node_name = info.proplist.get_str("node.name");
            let app_name = info
                .proplist
                .get_str(pulse::proplist::properties::APPLICATION_NAME)
                .or_else(|| info.name.as_ref().map(|c| c.to_string()))
                .unwrap_or_else(|| format!("Stream #{}", info.index));
            if app_name == "expd-sounds" || node_name.as_deref() == Some("expd-sounds") {
                return;
            }
            let binary = info
                .proplist
                .get_str(pulse::proplist::properties::APPLICATION_PROCESS_BINARY)
                .unwrap_or_default();
            let app_id = info
                .proplist
                .get_str(pulse::proplist::properties::APPLICATION_ID)
                .unwrap_or_default();
            let media_name = info
                .proplist
                .get_str(pulse::proplist::properties::MEDIA_NAME)
                .or_else(|| info.name.as_ref().map(|c| c.to_string()))
                .unwrap_or_default();
            let pid = info
                .proplist
                .get_str(pulse::proplist::properties::APPLICATION_PROCESS_ID)
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(0);
            sh_apps
                .borrow_mut()
                .app_channels
                .insert(info.index, info.volume.len());
            ab.borrow_mut().push(AppAudioStream {
                index: info.index,
                name: app_name,
                binary,
                app_id,
                media_name,
                pid,
                volume: volume_to_f64(&info.volume),
                muted: info.mute,
                corked: info.corked,
            });
        }
        ListResult::End => {
            let mut s = sh_apps.borrow_mut();
            let mut apps = ab.borrow().clone();

            s.raw_stream_levels.clear();
            for a in &apps {
                s.raw_stream_levels.insert(a.index, (a.volume, a.muted));
            }

            // Retain only enforcements whose sink-input still exists
            s.enforcements
                .retain(|e| apps.iter().any(|a| a.index == e.index));

            for a in &mut apps {
                // Check if an active enforcement is already tracking this stream index
                if let Some(enf) = s.enforcements.iter().find(|e| e.index == a.index) {
                    a.volume = enf.volume;
                    a.muted = enf.muted;
                    continue;
                }

                // Check if a pending saved app volume matches this newly appeared stream
                let matched_pending_key = s
                    .saved_apps
                    .iter()
                    .find(|(_, saved)| {
                        saved.pending
                            && stream_matches_tokens(a, &saved.key, &saved.name, &saved.binary)
                    })
                    .map(|(k, _)| k.clone());

                if let Some(app_key) = matched_pending_key {
                    let (target_vol, target_mute) = {
                        let saved = s.saved_apps.get_mut(&app_key).unwrap();
                        if !a.name.is_empty() {
                            saved.name = a.name.clone();
                        }
                        if !a.binary.is_empty() {
                            saved.binary = a.binary.clone();
                        }
                        (saved.volume, saved.muted)
                    };
                    s.enforcements.push(PendingEnforcement {
                        app_key,
                        index: a.index,
                        volume: target_vol,
                        muted: target_mute,
                        started_at: Instant::now(),
                        last_applied: None,
                    });
                    a.volume = target_vol;
                    a.muted = target_mute;
                    continue;
                }

                // Otherwise remember the live stream's volume & mute so pausing preserves it
                let existing_key = find_saved_key(&s.saved_apps, &a.name, &a.name, &a.binary);
                let save_key = existing_key.unwrap_or_else(|| {
                    let n = normalize_app_key(&a.name);
                    if !n.is_empty() {
                        n
                    } else {
                        normalize_app_key(&a.binary)
                    }
                });
                if !save_key.is_empty() {
                    s.saved_apps.insert(
                        save_key.clone(),
                        SavedAppVolume {
                            key: save_key,
                            name: a.name.clone(),
                            binary: a.binary.clone(),
                            volume: a.volume,
                            muted: a.muted,
                            pending: false,
                        },
                    );
                }
            }

            s.state.app_streams = apps;
            s.sync_saved_apps();
            s.publish();
        }
        ListResult::Error => {}
    });

    let cards_buf = Rc::new(RefCell::new(Vec::<AudioCard>::new()));
    let sh_cards = Rc::clone(shared);
    let cb = Rc::clone(&cards_buf);
    introspect.get_card_info_list(move |res| match res {
        ListResult::Item(info) => {
            let name = info.name.as_ref().map(|c| c.to_string()).unwrap_or_default();
            if name.is_empty() {
                return;
            }
            let desc = info
                .proplist
                .get_str(pulse::proplist::properties::DEVICE_DESCRIPTION)
                .or_else(|| info.proplist.get_str("device.nick"))
                .or_else(|| info.proplist.get_str("alsa.card_name"))
                .unwrap_or_else(|| name.clone());
            let active_profile = info
                .active_profile
                .as_ref()
                .and_then(|p| p.name.as_ref())
                .map(|c| c.to_string())
                .unwrap_or_default();
            let mut profiles: Vec<(u32, AudioCardProfile)> = info
                .profiles
                .iter()
                .filter_map(|p| {
                    let pname = p.name.as_ref()?.to_string();
                    if pname.is_empty() {
                        return None;
                    }
                    let pdesc = p
                        .description
                        .as_ref()
                        .map(|c| c.to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| pname.clone());
                    Some((
                        p.priority,
                        AudioCardProfile {
                            name: pname,
                            description: pdesc,
                            available: p.available,
                            sinks: p.n_sinks,
                            sources: p.n_sources,
                        },
                    ))
                })
                .collect();
            // Available profiles first (highest priority first), keeping "off" after active choices,
            // and unavailable profiles grouped cleanly at the bottom.
            profiles.sort_by(|(pa, a), (pb, b)| {
                let rank = |p: &AudioCardProfile| -> u8 {
                    if !p.available {
                        2
                    } else if p.name == "off" {
                        1
                    } else {
                        0
                    }
                };
                rank(a)
                    .cmp(&rank(b))
                    .then_with(|| pb.cmp(pa))
                    .then_with(|| a.description.cmp(&b.description))
            });
            cb.borrow_mut().push(AudioCard {
                index: info.index,
                name,
                description: desc,
                active_profile,
                profiles: profiles.into_iter().map(|(_, p)| p).collect(),
            });
        }
        ListResult::End => {
            let mut s = sh_cards.borrow_mut();
            s.state.cards = cb.borrow().clone();
            s.publish();
        }
        ListResult::Error => {}
    });

    let cards_buf = Rc::new(RefCell::new(Vec::<AudioCard>::new()));
    let sh_cards = Rc::clone(shared);
    let cb = Rc::clone(&cards_buf);
    introspect.get_card_info_list(move |res| match res {
        ListResult::Item(info) => {
            let name = info.name.as_ref().map(|c| c.to_string()).unwrap_or_default();
            if name.is_empty() {
                return;
            }
            let desc = info
                .proplist
                .get_str(pulse::proplist::properties::DEVICE_DESCRIPTION)
                .or_else(|| info.proplist.get_str("device.nick"))
                .or_else(|| info.proplist.get_str("alsa.card_name"))
                .unwrap_or_else(|| name.clone());
            let active_profile = info
                .active_profile
                .as_ref()
                .and_then(|p| p.name.as_ref())
                .map(|c| c.to_string())
                .unwrap_or_default();
            let mut profiles: Vec<(u32, AudioCardProfile)> = info
                .profiles
                .iter()
                .filter_map(|p| {
                    let pname = p.name.as_ref()?.to_string();
                    if pname.is_empty() {
                        return None;
                    }
                    let pdesc = p
                        .description
                        .as_ref()
                        .map(|c| c.to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| pname.clone());
                    Some((
                        p.priority,
                        AudioCardProfile {
                            name: pname,
                            description: pdesc,
                            available: p.available,
                            sinks: p.n_sinks,
                            sources: p.n_sources,
                        },
                    ))
                })
                .collect();
            // Available profiles first (highest priority first), keeping "off" after active choices,
            // and unavailable profiles grouped cleanly at the bottom.
            profiles.sort_by(|(pa, a), (pb, b)| {
                let rank = |p: &AudioCardProfile| -> u8 {
                    if !p.available {
                        2
                    } else if p.name == "off" {
                        1
                    } else {
                        0
                    }
                };
                rank(a)
                    .cmp(&rank(b))
                    .then_with(|| pb.cmp(pa))
                    .then_with(|| a.description.cmp(&b.description))
            });
            cb.borrow_mut().push(AudioCard {
                index: info.index,
                name,
                description: desc,
                active_profile,
                profiles: profiles.into_iter().map(|(_, p)| p).collect(),
            });
        }
        ListResult::End => {
            let mut s = sh_cards.borrow_mut();
            s.state.cards = cb.borrow().clone();
            s.publish();
        }
        ListResult::Error => {}
    });
}

fn apply_command(context: &mut Context, shared: &Rc<RefCell<SharedPulse>>, cmd: AudioCommand) {
    let mut introspect = context.introspect();
    match cmd {
        AudioCommand::SetVolume(v) => {
            let (sink, ch, was_muted) = {
                let s = shared.borrow();
                (s.state.default_sink.clone(), s.sink_channels, s.state.muted)
            };
            if !sink.is_empty() {
                let cv = f64_to_cv(v, ch);
                introspect.set_sink_volume_by_name(&sink, &cv, None);
                if v > 0.01 && was_muted {
                    introspect.set_sink_mute_by_name(&sink, false, None);
                }
            }
        }
        AudioCommand::ToggleMute => {
            let (sink, next_mute) = {
                let s = shared.borrow();
                (s.state.default_sink.clone(), !s.state.muted)
            };
            if !sink.is_empty() {
                introspect.set_sink_mute_by_name(&sink, next_mute, None);
            }
        }
        AudioCommand::SetMicVolume(v) => {
            let (src, ch) = {
                let s = shared.borrow();
                (s.state.default_source.clone(), s.source_channels)
            };
            if !src.is_empty() {
                let cv = f64_to_cv(v, ch);
                introspect.set_source_volume_by_name(&src, &cv, None);
            }
        }
        AudioCommand::ToggleMicMute => {
            let (src, next_mute) = {
                let s = shared.borrow();
                (s.state.default_source.clone(), !s.state.mic_muted)
            };
            if !src.is_empty() {
                introspect.set_source_mute_by_name(&src, next_mute, None);
            }
        }
        AudioCommand::SetDefaultSink(name) => {
            context.set_default_sink(&name, |_| {});
        }
        AudioCommand::SetDefaultSource(name) => {
            context.set_default_source(&name, |_| {});
        }
        AudioCommand::SetAppVolume(idx, v) => {
            if !v.is_finite() {
                return;
            }
            let v = v.clamp(0.0, 1.5);
            let ch = {
                let mut s = shared.borrow_mut();
                // Direct user adjustment supersedes any pending enforcement for this stream/app
                let mut cleared_keys = Vec::new();
                s.enforcements.retain(|e| {
                    if e.index == idx {
                        cleared_keys.push(e.app_key.clone());
                        false
                    } else {
                        true
                    }
                });
                for k in cleared_keys {
                    if let Some(saved) = s.saved_apps.get_mut(&k) {
                        saved.pending = false;
                        saved.volume = v;
                    }
                }
                if let Some(stream) = s.state.app_streams.iter().find(|a| a.index == idx).cloned()
                    && let Some(k) =
                        find_saved_key(&s.saved_apps, &stream.name, &stream.name, &stream.binary)
                    && let Some(saved) = s.saved_apps.get_mut(&k)
                {
                    saved.volume = v;
                    saved.pending = false;
                }
                s.sync_saved_apps();
                s.app_channels.get(&idx).copied().unwrap_or(2)
            };
            let cv = f64_to_cv(v, ch);
            introspect.set_sink_input_volume(idx, &cv, None);
        }
        AudioCommand::SetAppMute { index, muted } => {
            {
                let mut s = shared.borrow_mut();
                let mut cleared_keys = Vec::new();
                s.enforcements.retain(|e| {
                    if e.index == index {
                        cleared_keys.push(e.app_key.clone());
                        false
                    } else {
                        true
                    }
                });
                for k in cleared_keys {
                    if let Some(saved) = s.saved_apps.get_mut(&k) {
                        saved.pending = false;
                        saved.muted = muted;
                    }
                }
                if let Some(stream) = s.state.app_streams.iter().find(|a| a.index == index).cloned()
                    && let Some(k) =
                        find_saved_key(&s.saved_apps, &stream.name, &stream.name, &stream.binary)
                    && let Some(saved) = s.saved_apps.get_mut(&k)
                {
                    saved.muted = muted;
                    saved.pending = false;
                }
                s.sync_saved_apps();
            }
            introspect.set_sink_input_mute(index, muted, None);
        }
        AudioCommand::ToggleAppMute(idx) => {
            let next_mute = {
                let mut s = shared.borrow_mut();
                let next = s
                    .state
                    .app_streams
                    .iter()
                    .find(|a| a.index == idx)
                    .map(|a| !a.muted)
                    .unwrap_or(true);
                let mut cleared_keys = Vec::new();
                s.enforcements.retain(|e| {
                    if e.index == idx {
                        cleared_keys.push(e.app_key.clone());
                        false
                    } else {
                        true
                    }
                });
                for k in cleared_keys {
                    if let Some(saved) = s.saved_apps.get_mut(&k) {
                        saved.pending = false;
                        saved.muted = next;
                    }
                }
                if let Some(stream) = s.state.app_streams.iter().find(|a| a.index == idx).cloned()
                    && let Some(k) =
                        find_saved_key(&s.saved_apps, &stream.name, &stream.name, &stream.binary)
                    && let Some(saved) = s.saved_apps.get_mut(&k)
                {
                    saved.muted = next;
                    saved.pending = false;
                }
                s.sync_saved_apps();
                next
            };
            introspect.set_sink_input_mute(idx, next_mute, None);
        }
        AudioCommand::SetPendingAppVolume {
            key,
            name,
            binary,
            volume,
        } => {
            if !volume.is_finite() {
                return;
            }
            let clamped = volume.clamp(0.0, 1.5);
            let matching_live: Vec<(u32, u8, bool)> = {
                let s = shared.borrow();
                s.state
                    .app_streams
                    .iter()
                    .filter(|a| stream_matches_tokens(a, &key, &name, &binary))
                    .map(|a| {
                        (
                            a.index,
                            s.app_channels.get(&a.index).copied().unwrap_or(2),
                            a.muted,
                        )
                    })
                    .collect()
            };

            if !matching_live.is_empty() {
                let live_indices: Vec<u32> = matching_live.iter().map(|(idx, _, _)| *idx).collect();
                for (idx, ch, was_muted) in matching_live {
                    let cv = f64_to_cv(clamped, ch);
                    introspect.set_sink_input_volume(idx, &cv, None);
                    if clamped > 0.01 && was_muted {
                        introspect.set_sink_input_mute(idx, false, None);
                    }
                }
                let mut s = shared.borrow_mut();
                let mut cleared_keys = Vec::new();
                s.enforcements.retain(|e| {
                    if live_indices.contains(&e.index) {
                        cleared_keys.push(e.app_key.clone());
                        false
                    } else {
                        true
                    }
                });
                for k in cleared_keys {
                    if let Some(saved) = s.saved_apps.get_mut(&k) {
                        saved.pending = false;
                        saved.volume = clamped;
                        if clamped > 0.01 {
                            saved.muted = false;
                        }
                    }
                }
                if let Some(existing_key) = find_saved_key(&s.saved_apps, &key, &name, &binary)
                    && let Some(saved) = s.saved_apps.get_mut(&existing_key)
                {
                    saved.volume = clamped;
                    if clamped > 0.01 {
                        saved.muted = false;
                    }
                    saved.pending = false;
                }
                s.sync_saved_apps();
                s.publish();
            } else {
                let mut s = shared.borrow_mut();
                let save_key = find_saved_key(&s.saved_apps, &key, &name, &binary)
                    .unwrap_or_else(|| {
                        let k = normalize_app_key(&key);
                        if !k.is_empty() {
                            k
                        } else {
                            let n = normalize_app_key(&name);
                            if !n.is_empty() {
                                n
                            } else {
                                normalize_app_key(&binary)
                            }
                        }
                    });
                if !save_key.is_empty() {
                    let prev_muted = s
                        .saved_apps
                        .get(&save_key)
                        .map(|e| e.muted)
                        .unwrap_or(false);
                    let prev_name = s
                        .saved_apps
                        .get(&save_key)
                        .map(|e| e.name.clone())
                        .unwrap_or_default();
                    let prev_bin = s
                        .saved_apps
                        .get(&save_key)
                        .map(|e| e.binary.clone())
                        .unwrap_or_default();
                    let next_muted = if clamped > 0.01 { false } else { prev_muted };
                    s.saved_apps.insert(
                        save_key.clone(),
                        SavedAppVolume {
                            key: save_key,
                            name: if !name.is_empty() { name } else { prev_name },
                            binary: if !binary.is_empty() { binary } else { prev_bin },
                            volume: clamped,
                            muted: next_muted,
                            pending: true,
                        },
                    );
                    s.sync_saved_apps();
                    s.publish();
                }
            }
        }
        AudioCommand::TogglePendingAppMute { key, name, binary } => {
            let matching_live: Vec<(u32, bool)> = {
                let s = shared.borrow();
                s.state
                    .app_streams
                    .iter()
                    .filter(|a| stream_matches_tokens(a, &key, &name, &binary))
                    .map(|a| (a.index, a.muted))
                    .collect()
            };

            if !matching_live.is_empty() {
                let next_mute = !matching_live[0].1;
                let live_indices: Vec<u32> = matching_live.iter().map(|(idx, _)| *idx).collect();
                for (idx, _) in matching_live {
                    introspect.set_sink_input_mute(idx, next_mute, None);
                }
                let mut s = shared.borrow_mut();
                let mut cleared_keys = Vec::new();
                s.enforcements.retain(|e| {
                    if live_indices.contains(&e.index) {
                        cleared_keys.push(e.app_key.clone());
                        false
                    } else {
                        true
                    }
                });
                for k in cleared_keys {
                    if let Some(saved) = s.saved_apps.get_mut(&k) {
                        saved.pending = false;
                        saved.muted = next_mute;
                    }
                }
                if let Some(existing_key) = find_saved_key(&s.saved_apps, &key, &name, &binary)
                    && let Some(saved) = s.saved_apps.get_mut(&existing_key)
                {
                    saved.muted = next_mute;
                    saved.pending = false;
                }
                s.sync_saved_apps();
                s.publish();
            } else {
                let mut s = shared.borrow_mut();
                let save_key = find_saved_key(&s.saved_apps, &key, &name, &binary)
                    .unwrap_or_else(|| {
                        let k = normalize_app_key(&key);
                        if !k.is_empty() {
                            k
                        } else {
                            let n = normalize_app_key(&name);
                            if !n.is_empty() {
                                n
                            } else {
                                normalize_app_key(&binary)
                            }
                        }
                    });
                if !save_key.is_empty() {
                    let existing = s.saved_apps.get(&save_key).cloned();
                    let next_muted = existing.as_ref().map(|e| !e.muted).unwrap_or(true);
                    let vol = existing.as_ref().map(|e| e.volume).unwrap_or(1.0);
                    let prev_name = existing
                        .as_ref()
                        .map(|e| e.name.clone())
                        .unwrap_or_default();
                    let prev_bin = existing
                        .as_ref()
                        .map(|e| e.binary.clone())
                        .unwrap_or_default();
                    s.saved_apps.insert(
                        save_key.clone(),
                        SavedAppVolume {
                            key: save_key,
                            name: if !name.is_empty() { name } else { prev_name },
                            binary: if !binary.is_empty() { binary } else { prev_bin },
                            volume: vol,
                            muted: next_muted,
                            pending: true,
                        },
                    );
                    s.sync_saved_apps();
                    s.publish();
                }
            }
        }
        AudioCommand::SetCardProfile(card_name, profile_name) => {
            if !card_name.is_empty() && !profile_name.is_empty() {
                let sh = Rc::clone(shared);
                introspect.set_card_profile_by_name(
                    &card_name,
                    &profile_name,
                    Some(Box::new(move |_| {
                        sh.borrow_mut().needs_refresh = true;
                    })),
                );
            }
        }
    }
}

fn process_pending_enforcements(
    context: &mut Context,
    shared: &Rc<RefCell<SharedPulse>>,
) -> bool {
    let now = Instant::now();
    let mut actions: Vec<(u32, u8, f64, bool)> = Vec::new();
    let mut finished_keys: Vec<String> = Vec::new();

    {
        let mut s = shared.borrow_mut();
        if s.enforcements.is_empty() {
            return false;
        }
        let raw_levels = s.raw_stream_levels.clone();
        let channels = s.app_channels.clone();

        s.enforcements.retain_mut(|enf| {
            let elapsed = now.saturating_duration_since(enf.started_at);
            let raw = raw_levels.get(&enf.index).copied();
            let matches_raw = raw
                .map(|(v, m)| (v - enf.volume).abs() < 0.015 && m == enf.muted)
                .unwrap_or(false);

            if elapsed >= Duration::from_millis(650)
                || (enf.last_applied.is_some()
                    && matches_raw
                    && elapsed >= Duration::from_millis(180))
            {
                finished_keys.push(enf.app_key.clone());
                return false;
            }

            let should_apply = match enf.last_applied {
                None => true,
                Some(prev) => !matches_raw && now.saturating_duration_since(prev) >= Duration::from_millis(90),
            };
            if should_apply {
                let ch = channels.get(&enf.index).copied().unwrap_or(2);
                actions.push((enf.index, ch, enf.volume, enf.muted));
                enf.last_applied = Some(now);
            }
            true
        });

        if !finished_keys.is_empty() {
            for k in &finished_keys {
                if !s.enforcements.iter().any(|e| &e.app_key == k)
                    && let Some(saved) = s.saved_apps.get_mut(k)
                {
                    saved.pending = false;
                }
            }
            s.sync_saved_apps();
            s.publish();
        }
    }

    if actions.is_empty() {
        return false;
    }

    let mut introspect = context.introspect();
    for (idx, ch, vol, muted) in actions {
        let cv = f64_to_cv(vol, ch);
        introspect.set_sink_input_volume(idx, &cv, None);
        introspect.set_sink_input_mute(idx, muted, None);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wireplumber_stream_properties_with_cubic_scaling() {
        let sample = r#"[stream-properties]
Output/Audio:application.name:Helium={"volume":1.000000, "channelVolumes":[0.125000, 0.125000], "channelMap":["FL", "FR"], "mute":true}
Output/Audio:application.name:PipeWire\sALSA\s\osonora\c={"volume":0.064000, "channelVolumes":[0.064000, 0.064000], "mute":false}
Output/Audio:application.name:expd-sounds={"volume":1.000000, "channelVolumes":[1.000000, 1.000000], "mute":false}
Input/Audio:application.name:Helium={"volume":0.500000, "channelVolumes":[0.500000], "mute":false}
Output/Audio:application.name:cpal-pulseaudio-24428={"volume":1.000000, "channelVolumes":[1.000000, 1.000000], "mute":false}
"#;
        let parsed = parse_wireplumber_stream_properties(sample);
        assert_eq!(parsed.len(), 2);

        let helium = parsed.get("helium").expect("helium parsed");
        assert_eq!(helium.name, "Helium");
        assert!((helium.volume - 0.5).abs() < 1e-4);
        assert!(helium.muted);
        assert!(!helium.pending);

        let sonora = parsed.get("pipewire alsa (sonora)").expect("sonora parsed");
        assert_eq!(sonora.name, "PipeWire ALSA (sonora)");
        assert!((sonora.volume - 0.4).abs() < 1e-4);
        assert!(!sonora.muted);
    }

    #[test]
    fn matches_streams_without_cross_matching_other_apps() {
        let helium_stream = AppAudioStream {
            index: 10,
            name: "Helium".into(),
            binary: "helium".into(),
            app_id: String::new(),
            media_name: "Playback".into(),
            pid: 180673,
            volume: 1.0,
            muted: false,
            corked: false,
        };
        let firefox_stream = AppAudioStream {
            index: 11,
            name: "Firefox".into(),
            binary: "firefox".into(),
            app_id: String::new(),
            media_name: "AudioStream".into(),
            pid: 199000,
            volume: 1.0,
            muted: false,
            corked: false,
        };
        assert!(stream_matches_tokens(
            &helium_stream,
            "helium",
            "Helium",
            "helium"
        ));
        assert!(!stream_matches_tokens(
            &firefox_stream,
            "helium",
            "Helium",
            "helium"
        ));
    }
}
