use libpulse_binding as pulse;
use pulse::callbacks::ListResult;
use pulse::context::subscribe::{Facility, InterestMaskSet};
use pulse::context::{Context, FlagSet as ContextFlagSet, State as ContextState};
use pulse::mainloop::threaded::Mainloop;
use pulse::proplist::Proplist;
use pulse::volume::{ChannelVolumes, Volume};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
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
    SetCardProfile(String, String),
    #[doc(hidden)]
    InternalRefresh,
    #[doc(hidden)]
    InternalDisconnected,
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
        let _ = self
            .cmd_tx
            .send(AudioCommand::SetMicVolume(v.clamp(0.0, 1.5)));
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
        let _ = self
            .cmd_tx
            .send(AudioCommand::SetAppVolume(idx, v.clamp(0.0, 1.5)));
    }
    pub fn set_app_mute(&self, idx: u32, muted: bool) {
        let _ = self
            .cmd_tx
            .send(AudioCommand::SetAppMute { index: idx, muted });
    }
    pub fn toggle_app_mute(&self, idx: u32) {
        let _ = self.cmd_tx.send(AudioCommand::ToggleAppMute(idx));
    }
    pub fn set_card_profile(&self, card_name: String, profile_name: String) {
        let _ = self
            .cmd_tx
            .send(AudioCommand::SetCardProfile(card_name, profile_name));
    }
}

struct SharedPulse {
    state: AudioState,
    sink_channels: u8,
    source_channels: u8,
    app_channels: HashMap<u32, u8>,
    tx: watch::Sender<AudioState>,
}

impl SharedPulse {
    fn publish(&self) {
        let _ = self.tx.send(self.state.clone());
    }
}

/// Native `libpulse-binding` event-driven client using `threaded::Mainloop`.
/// Completely blocking when idle (0 Hz CPU wakeups) with sub-millisecond command dispatch.
pub fn spawn_audio() -> AudioHandle {
    let (tx, rx) = watch::channel(AudioState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<AudioCommand>();
    let internal_tx = cmd_tx.clone();

    std::thread::Builder::new()
        .name("pulse-audio".into())
        .spawn(move || {
            loop {
                run_pulse_session(&tx, &internal_tx, &mut cmd_rx);
                if cmd_rx.is_closed() {
                    break;
                }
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
    internal_tx: &mpsc::UnboundedSender<AudioCommand>,
    cmd_rx: &mut mpsc::UnboundedReceiver<AudioCommand>,
) {
    let Some(mut mainloop) = Mainloop::new() else {
        return;
    };
    let mut proplist = Proplist::new().unwrap();
    let _ = proplist.set_str(pulse::proplist::properties::APPLICATION_NAME, "expd");

    let Some(mut context) = Context::new_with_proplist(&mainloop, "expd-audio", &proplist) else {
        return;
    };

    // Signal mainloop wait on state transitions and wake command thread on disconnect.
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<ContextState>();
    let disc_tx = internal_tx.clone();
    let ready_tx = Arc::new(Mutex::new(Some(ready_tx)));
    let ready_tx_cb = Arc::clone(&ready_tx);
    // Track context state via a raw pointer? No — libpulse passes no args to state callback,
    // so check state safely via an Arc<Mutex<...>> or by signaling mainloop directly!
    // We use `mainloop.signal(false)` via an unsafe-free trick: use `Arc<Mutex<Mainloop>>`?
    // Even cleaner: `Context::connect` + `mainloop.lock()` / `mainloop.wait()` is the exact
    // documented pattern for `libpulse_binding::mainloop::threaded::Mainloop`!
    // Let's keep `mainloop` behind `Rc<RefCell<Mainloop>>` (wait: threaded callbacks require `Send`?
    // No, `set_state_callback` requires `FnMut() + 'static` without `Send` in libpulse-binding!).
    // Actually `Context::get_state` inside `mainloop.lock()` loop with `ready_rx` is even simpler:
    let _ = (&ready_rx, &ready_tx_cb, &disc_tx);

    if mainloop.start().is_err() {
        return;
    }

    mainloop.lock();
    let ml_ptr = &mut mainloop as *mut Mainloop as usize;
    let disc_tx2 = internal_tx.clone();
    let ctx_ptr = &context as *const Context as usize;
    context.set_state_callback(Some(Box::new(move || {
        let ctx = unsafe { &*(ctx_ptr as *const Context) };
        let st = ctx.get_state();
        match st {
            ContextState::Ready | ContextState::Failed | ContextState::Terminated => {
                let ml = unsafe { &mut *(ml_ptr as *mut Mainloop) };
                ml.signal(false);
                if matches!(st, ContextState::Failed | ContextState::Terminated) {
                    let _ = disc_tx2.send(AudioCommand::InternalDisconnected);
                }
            }
            _ => {}
        }
    })));

    if context.connect(None, ContextFlagSet::NOFLAGS, None).is_err() {
        context.set_state_callback(None);
        mainloop.unlock();
        mainloop.stop();
        return;
    }

    loop {
        match context.get_state() {
            ContextState::Ready => break,
            ContextState::Failed | ContextState::Terminated => {
                context.set_state_callback(None);
                mainloop.unlock();
                mainloop.stop();
                return;
            }
            _ => mainloop.wait(),
        }
    }

    let shared = Arc::new(Mutex::new(SharedPulse {
        state: AudioState {
            connected: true,
            ..AudioState::default()
        },
        sink_channels: 2,
        source_channels: 2,
        app_channels: HashMap::new(),
        tx: tx.clone(),
    }));

    // Subscribe to real-time PipeWire-Pulse server/sink/source/sink-input/card events.
    let sub_tx = internal_tx.clone();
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
            let _ = sub_tx.send(AudioCommand::InternalRefresh);
        }
    })));
    context.subscribe(
        InterestMaskSet::SINK
            | InterestMaskSet::SOURCE
            | InterestMaskSet::SINK_INPUT
            | InterestMaskSet::CARD
            | InterestMaskSet::SERVER,
        |_| {},
    );

    // Initial full introspection refresh.
    trigger_refresh(&context, &shared);
    mainloop.unlock();

    // Purely blocking command/event loop: 0 Hz idle CPU wakeups!
    while let Some(first_cmd) = cmd_rx.blocking_recv() {
        let mut cmds = vec![first_cmd];
        while let Ok(more) = cmd_rx.try_recv() {
            cmds.push(more);
        }

        let mut want_refresh = false;
        let mut disconnected = false;
        let mut user_cmds = Vec::new();
        for c in cmds {
            match c {
                AudioCommand::InternalRefresh => want_refresh = true,
                AudioCommand::InternalDisconnected => disconnected = true,
                other => user_cmds.push(other),
            }
        }
        if disconnected {
            break;
        }

        mainloop.lock();
        if matches!(
            context.get_state(),
            ContextState::Failed | ContextState::Terminated
        ) {
            mainloop.unlock();
            break;
        }
        for cmd in user_cmds {
            apply_command(&mut context, &shared, internal_tx, cmd);
        }
        if want_refresh {
            trigger_refresh(&context, &shared);
        }
        mainloop.unlock();
    }

    mainloop.lock();
    context.set_subscribe_callback(None);
    context.set_state_callback(None);
    context.disconnect();
    mainloop.unlock();
    mainloop.stop();
}

fn trigger_refresh(context: &Context, shared: &Arc<Mutex<SharedPulse>>) {
    let introspect = context.introspect();

    let sh = Arc::clone(shared);
    introspect.get_server_info(move |info| {
        if let Ok(mut s) = sh.lock() {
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
        }
    });

    let sinks_buf = Arc::new(Mutex::new(Vec::<AudioDevice>::new()));
    let sh_sinks = Arc::clone(shared);
    let sb = Arc::clone(&sinks_buf);
    introspect.get_sink_info_list(move |res| match res {
        ListResult::Item(info) => {
            let name = info.name.as_ref().map(|c| c.to_string()).unwrap_or_default();
            let desc = info
                .description
                .as_ref()
                .map(|c| c.to_string())
                .unwrap_or_else(|| name.clone());
            if let Ok(mut s) = sh_sinks.lock() {
                let is_def = !name.is_empty() && name == s.state.default_sink;
                if is_def {
                    s.state.volume = volume_to_f64(&info.volume);
                    s.state.muted = info.mute;
                    s.sink_channels = info.volume.len();
                }
                if let Ok(mut buf) = sb.lock() {
                    buf.push(AudioDevice {
                        name,
                        description: desc,
                        is_default: is_def,
                    });
                }
            }
        }
        ListResult::End => {
            if let (Ok(mut s), Ok(buf)) = (sh_sinks.lock(), sb.lock()) {
                s.state.sinks = buf.clone();
                s.publish();
            }
        }
        ListResult::Error => {}
    });

    let sources_buf = Arc::new(Mutex::new(Vec::<AudioDevice>::new()));
    let sh_src = Arc::clone(shared);
    let srcb = Arc::clone(&sources_buf);
    introspect.get_source_info_list(move |res| match res {
        ListResult::Item(info) => {
            if info.monitor_of_sink.is_some() {
                return;
            }
            let name = info.name.as_ref().map(|c| c.to_string()).unwrap_or_default();
            let desc = info
                .description
                .as_ref()
                .map(|c| c.to_string())
                .unwrap_or_else(|| name.clone());
            if let Ok(mut s) = sh_src.lock() {
                let is_def = !name.is_empty() && name == s.state.default_source;
                if is_def {
                    s.state.mic_volume = volume_to_f64(&info.volume);
                    s.state.mic_muted = info.mute;
                    s.source_channels = info.volume.len();
                }
                if let Ok(mut buf) = srcb.lock() {
                    buf.push(AudioDevice {
                        name,
                        description: desc,
                        is_default: is_def,
                    });
                }
            }
        }
        ListResult::End => {
            if let (Ok(mut s), Ok(buf)) = (sh_src.lock(), srcb.lock()) {
                s.state.sources = buf.clone();
                s.publish();
            }
        }
        ListResult::Error => {}
    });

    let apps_buf = Arc::new(Mutex::new(Vec::<AppAudioStream>::new()));
    let sh_apps = Arc::clone(shared);
    let ab = Arc::clone(&apps_buf);
    introspect.get_sink_input_info_list(move |res| match res {
        ListResult::Item(info) => {
            let node_name = info.proplist.get_str("node.name");
            let app_name = info
                .proplist
                .get_str(pulse::proplist::properties::APPLICATION_NAME)
                .or_else(|| info.name.as_ref().map(|c| c.to_string()))
                .unwrap_or_else(|| format!("Stream #{}", info.index));
            if matches!(app_name.as_str(), "expd-sounds" | "expd-sfx")
                || matches!(node_name.as_deref(), Some("expd-sounds" | "expd-sfx"))
            {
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
            if let Ok(mut s) = sh_apps.lock() {
                s.app_channels.insert(info.index, info.volume.len());
            }
            if let Ok(mut buf) = ab.lock() {
                buf.push(AppAudioStream {
                    index: info.index,
                    name: app_name,
                    binary,
                    app_id,
                    media_name,
                    pid,
                    volume: volume_to_f64(&info.volume),
                    muted: info.mute,
                });
            }
        }
        ListResult::End => {
            if let (Ok(mut s), Ok(buf)) = (sh_apps.lock(), ab.lock()) {
                s.state.app_streams = buf.clone();
                s.publish();
            }
        }
        ListResult::Error => {}
    });

    let cards_buf = Arc::new(Mutex::new(Vec::<AudioCard>::new()));
    let sh_cards = Arc::clone(shared);
    let cb = Arc::clone(&cards_buf);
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
            if let Ok(mut buf) = cb.lock() {
                buf.push(AudioCard {
                    index: info.index,
                    name,
                    description: desc,
                    active_profile,
                    profiles: profiles.into_iter().map(|(_, p)| p).collect(),
                });
            }
        }
        ListResult::End => {
            if let (Ok(mut s), Ok(buf)) = (sh_cards.lock(), cb.lock()) {
                s.state.cards = buf.clone();
                s.publish();
            }
        }
        ListResult::Error => {}
    });
}

fn apply_command(
    context: &mut Context,
    shared: &Arc<Mutex<SharedPulse>>,
    internal_tx: &mpsc::UnboundedSender<AudioCommand>,
    cmd: AudioCommand,
) {
    let mut introspect = context.introspect();
    match cmd {
        AudioCommand::SetVolume(v) => {
            let Some((sink, ch, was_muted)) = shared
                .lock()
                .ok()
                .map(|s| (s.state.default_sink.clone(), s.sink_channels, s.state.muted))
            else {
                return;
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
            let Some((sink, next_mute)) = shared
                .lock()
                .ok()
                .map(|s| (s.state.default_sink.clone(), !s.state.muted))
            else {
                return;
            };
            if !sink.is_empty() {
                introspect.set_sink_mute_by_name(&sink, next_mute, None);
            }
        }
        AudioCommand::SetMicVolume(v) => {
            let Some((src, ch)) = shared
                .lock()
                .ok()
                .map(|s| (s.state.default_source.clone(), s.source_channels))
            else {
                return;
            };
            if !src.is_empty() {
                let cv = f64_to_cv(v, ch);
                introspect.set_source_volume_by_name(&src, &cv, None);
            }
        }
        AudioCommand::ToggleMicMute => {
            let Some((src, next_mute)) = shared
                .lock()
                .ok()
                .map(|s| (s.state.default_source.clone(), !s.state.mic_muted))
            else {
                return;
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
            let ch = shared
                .lock()
                .ok()
                .and_then(|s| s.app_channels.get(&idx).copied())
                .unwrap_or(2);
            let cv = f64_to_cv(v, ch);
            introspect.set_sink_input_volume(idx, &cv, None);
        }
        AudioCommand::SetAppMute { index, muted } => {
            introspect.set_sink_input_mute(index, muted, None);
        }
        AudioCommand::ToggleAppMute(idx) => {
            let next_mute = shared
                .lock()
                .ok()
                .and_then(|s| s.state.app_streams.iter().find(|a| a.index == idx).map(|a| !a.muted))
                .unwrap_or(true);
            introspect.set_sink_input_mute(idx, next_mute, None);
        }
        AudioCommand::SetCardProfile(card_name, profile_name) => {
            if !card_name.is_empty() && !profile_name.is_empty() {
                let rtx = internal_tx.clone();
                introspect.set_card_profile_by_name(
                    &card_name,
                    &profile_name,
                    Some(Box::new(move |_| {
                        let _ = rtx.send(AudioCommand::InternalRefresh);
                    })),
                );
            }
        }
        AudioCommand::InternalRefresh | AudioCommand::InternalDisconnected => {}
    }
}
