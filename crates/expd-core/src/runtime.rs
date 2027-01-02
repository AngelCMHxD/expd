//! Pure-Rust daemon orchestrator (`CoreRuntime`), typed `CoreCommand` router,
//! `watch::Receiver<Arc<T>>` stateful snapshots, and `broadcast` ephemeral signals.
//!
//! Replaces `crates/expressive-ffi/src/lib.rs` with zero C-ABI or JSON-view-model glue.

use crate::audio::{AudioHandle, AudioState, spawn_audio};
use crate::audio_viz::{AudioVizHandle, BAND_COUNT, spawn_audio_visualizer};
use crate::backlight::{BacklightHandle, BacklightState, spawn_backlight};
use crate::bangs::{self, BangCatalog, BangEntry, ParsedBang};
use crate::bluetooth::{BluetoothHandle, BluetoothState, spawn_bluetooth};
use crate::calendar::{CalendarHandle, CalendarState, NewCalendarEvent, spawn_calendar};
use crate::clipboard::{ClipboardEntryView, ClipboardHandle};
use crate::compositor::{DynCompositor, UmbrielCompositor};
use crate::config::ShellConfig;
use crate::cursor_catalog::CursorCatalogHandle;
use crate::deps;
use crate::desktop::{self, AppCatalog};
use crate::emoji::EmojiHandle;
use crate::idle::{IdleCallbacks, IdleHandle};
use crate::lock::{LockHandle, LockState};
use crate::logind;
use crate::mpris::{MediaCommand, MediaState, MprisHandle, spawn_mpris};
use crate::network::{NetworkHandle, NetworkState, spawn_network};
use crate::nightlight::NightLightHandle;
use crate::notifications::{
    NotificationEntry, NotificationEvent, NotificationHandle, spawn_notifications,
};
use crate::polkit::{PolkitHandle, PolkitState};
use crate::power_profiles::{PowerProfileHandle, PowerProfileState, spawn_power_profiles};
use crate::sysmon::{SysMonHandle, spawn_sysmon};
use crate::theme::{Palette, spawn_palette_watcher};
use crate::tray::{TrayHandle, TrayItem, TrayMenuEntry, spawn_tray};
use crate::umbriel::UmbrielState;
use crate::upower::{BatteryState, spawn_upower};
use crate::wallpaper::{WallpaperHandle, WallpaperState};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::process::Child;
use tokio::runtime::Handle;
use tokio::sync::{broadcast, watch};
use tracing::{info, warn};

/// Stateful domain snapshots using `watch::Receiver<Arc<T>>` (auto-coalesces bursts,
/// never lags, $O(1)$ read when creating lazy Wayland surfaces).
#[derive(Clone)]
pub struct CoreSnapshots {
    pub config: watch::Receiver<Arc<ShellConfig>>,
    pub palette: watch::Receiver<Arc<Palette>>,
    pub compositor: watch::Receiver<UmbrielState>,
    pub audio: watch::Receiver<AudioState>,
    pub spectrum: watch::Receiver<[f32; BAND_COUNT]>,
    pub backlight: watch::Receiver<BacklightState>,
    pub mpris: watch::Receiver<MediaState>,
    pub network: watch::Receiver<NetworkState>,
    pub bluetooth: watch::Receiver<BluetoothState>,
    pub power: watch::Receiver<PowerProfileState>,
    pub battery: watch::Receiver<BatteryState>,
    pub wallpaper: watch::Receiver<WallpaperState>,
    pub notifications: watch::Receiver<Vec<NotificationEntry>>,
    pub dnd: watch::Receiver<bool>,
    pub tray: watch::Receiver<Vec<TrayItem>>,
    pub calendar: watch::Receiver<CalendarState>,
    pub apps: watch::Receiver<Arc<AppCatalog>>,
    pub lock: watch::Receiver<Arc<LockState>>,
    pub polkit: watch::Receiver<Arc<PolkitState>>,
    pub clipboard: watch::Receiver<Arc<Vec<ClipboardEntryView>>>,
    pub sysmon: watch::Receiver<Arc<Value>>,
    pub cursor_catalog: watch::Receiver<Arc<Value>>,
    pub recording: watch::Receiver<RecordingState>,
    pub memory: watch::Receiver<MemoryStats>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordingState {
    pub active: bool,
    pub path: String,
    pub started_at_unix: u64,
    pub with_audio: bool,
    pub output: String,
    pub local_x: i32,
    pub local_y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MemoryStats {
    pub pss_mib: f64,
    pub rss_mib: f64,
}

#[derive(Debug, Clone)]
pub struct LauncherEvalResult {
    pub math: Option<String>,
    pub bang: Option<ParsedBang>,
    pub suggestions: Vec<BangEntry>,
}

/// Ephemeral one-shot signals delivered over `tokio::sync::broadcast`.
#[derive(Debug, Clone)]
pub enum CoreSignal {
    IpcCommand(String),
    NotificationAdded(NotificationEntry),
    NotificationClosed(u32),
    TrayMenuReady {
        service: String,
        menu_path: String,
        items: Vec<TrayMenuEntry>,
    },
    LauncherEvalReady {
        query: String,
        result: LauncherEvalResult,
    },
    Toast {
        title: String,
        body: String,
    },
    RecordingFinished {
        path: String,
        ok: bool,
    },
}

/// Strongly typed commands dispatched from `expd-shell` / `expd-lua` into `CoreRuntime`.
#[derive(Debug, Clone)]
pub enum CoreCommand {
    // Compositor
    FocusWorkspace { index: i32, output: Option<String> },
    PrevWorkspace,
    NextWorkspace,
    ToggleOverview,
    NextKeyboardLayout,
    SwitchKeyboardLayout(usize),
    FocusWindow(String),
    CloseWindow(String),
    CloseOrHideFocused,
    ToggleScratchpad(String),
    PresentSettingsWindow,

    // Audio & Backlight
    SetVolume(f64),
    ToggleMute,
    SetMicVolume(f64),
    ToggleMicMute,
    SetDefaultSink(String),
    SetDefaultSource(String),
    SetAppVolume(u32, f64),
    SetAppMute { index: u32, muted: bool },
    ToggleAppMute(u32),
    SetCardProfile { card: String, profile: String },
    SetBacklight(f64),

    // Media
    MediaTogglePlay,
    MediaNext,
    MediaPrev,
    MediaSeekFraction(f64),
    MediaSetVolume(f64),
    MediaSelectPlayer(String),
    MediaFocusPlayer,
    SetVisualizerEnabled(bool),

    // Network & Bluetooth & Power
    ToggleWifi,
    ToggleEthernet { device: String, connected: bool },
    ScanWifi,
    DisconnectWifi,
    ConnectWifi { ap_path: String, ssid: String, password: Option<String> },
    StartHotspot { ssid: Option<String>, password: Option<String> },
    StopHotspot,
    ToggleBluetoothPower,
    SetBluetoothDiscovery(bool),
    ConnectBluetooth(String),
    DisconnectBluetooth(String),
    CyclePowerProfile,
    SetPowerProfile(String),

    // Notifications & Tray & Calendar
    ToggleDnd,
    SetDnd(bool),
    DismissNotification(u32),
    ClearAllNotifications,
    InvokeNotificationAction { id: u32, action_key: String },
    SendTestNotification,
    TrayActivate { service: String, object_path: String },
    TrayFetchMenu { service: String, menu_path: String },
    TrayInvokeMenuItem { service: String, menu_path: String, id: i32 },
    CalendarRefresh,
    CalendarCreateEvent(NewCalendarEvent),
    CalendarOpenCreate(NewCalendarEvent),
    SaveQsLayout {
        tiles: Vec<String>,
        spans: HashMap<String, u8>,
    },

    // Theme & Night Light & Wallpaper
    ToggleDarkMode,
    SetNightLight { enabled: bool, temp_k: u32 },
    WallpaperRefresh,
    WallpaperApply(String),
    WallpaperRandom,
    WallpaperToggleAnimate,
    WallpaperToggleAutoRotate,

    // Dock & Launcher
    DockActivateApp { app_id: String, exec: Option<String> },
    DockPinAppAt { app_id: String, index: usize },
    DockUnpinApp(String),
    DockSetMode(String),
    DockToggleGameMode,
    LauncherLaunch { app_id: String, desktop_path: Option<String> },
    LauncherRunShell(String),
    LauncherRunTerminal(String),
    LauncherOpenUrl(String),
    LauncherEvalBangOrMath(String),

    // Clipboard, Capture & Screen Recording
    ClipboardPick(String),
    ClipboardDelete(String),
    ClipboardClear,
    ClipboardCopyText(String),
    ClipboardCopyPng(Vec<u8>),
    CaptureNotify {
        title: String,
        body: String,
    },
    CaptureSetColorFormat(String),
    CaptureAddRecentColor(String),
    StartRecording {
        region: Option<String>,
        output: Option<String>,
        dir: Option<String>,
        with_audio: bool,
        local_x: i32,
        local_y: i32,
        width: i32,
        height: i32,
    },
    StopRecording,

    // Lock, Polkit & Session
    SessionLock,
    SessionLockWithGrace(Duration),
    LockSubmitPassword(String),
    LockRetryFprint,
    LockGraceActivity,
    SessionSuspend,
    SessionReboot,
    SessionPoweroff,
    SessionLogout,
    PolkitSubmit(String),
    PolkitCancel,

    // Sysmon & Cursors
    SysmonSetViewing(bool),
    SysmonSetWidgetsViewing(bool),
    SysmonSetFilter(String),
    SysmonKillProcess { pid: i32, start_time: u64, force: bool },
    CursorCatalogRefresh,
    CursorInstall(String),
    CursorUninstall(String),
}

impl std::fmt::Debug for CoreRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CoreRuntime")
            .field("side_by_side", &self.side_by_side)
            .finish()
    }
}

/// Owned daemon runtime orchestrating all services & reactive cross-service loops.
pub struct CoreRuntime {
    pub rt: Handle,
    pub side_by_side: bool,
    pub snapshots: CoreSnapshots,
    signal_tx: broadcast::Sender<CoreSignal>,

    cfg: Arc<Mutex<ShellConfig>>,
    cfg_tx: watch::Sender<Arc<ShellConfig>>,
    dnd_tx: watch::Sender<bool>,
    dark_mode: Arc<AtomicBool>,
    palette_tx: watch::Sender<Arc<Palette>>,
    catalog: Arc<RwLock<Arc<AppCatalog>>>,
    bangs: Arc<BangCatalog>,
    last_cycled: Mutex<HashMap<String, String>>,
    recorder_child: Arc<Mutex<Option<(Child, String)>>>,
    recording_tx: watch::Sender<RecordingState>,

    pub compositor: DynCompositor,
    pub audio: AudioHandle,
    pub audio_viz: AudioVizHandle,
    pub backlight: BacklightHandle,
    pub mpris: MprisHandle,
    pub network: NetworkHandle,
    pub bluetooth: BluetoothHandle,
    pub power: PowerProfileHandle,
    pub nightlight: Arc<NightLightHandle>,
    pub wallpaper: Arc<WallpaperHandle>,
    pub notifications: Arc<NotificationHandle>,
    pub tray: Arc<TrayHandle>,
    pub calendar: CalendarHandle,
    pub clipboard: Arc<ClipboardHandle>,
    pub emoji: Arc<EmojiHandle>,
    pub lock: Arc<LockHandle>,
    pub polkit: Arc<PolkitHandle>,
    pub sysmon: Arc<SysMonHandle>,
    pub cursor_catalog: Arc<CursorCatalogHandle>,
    pub idle: Arc<IdleHandle>,
}

impl CoreRuntime {
    pub fn start(rt: Handle, side_by_side: bool) -> Arc<Self> {
        crate::paths::ensure_v2_config_backup();
        crate::paths::prune_art_dir(64, Duration::from_secs(24 * 3600));

        let initial_cfg = ShellConfig::load_or_default();
        let dark_mode = Arc::new(AtomicBool::new(initial_cfg.appearance.dark_mode));

        if !side_by_side {
            let dm = initial_cfg.appearance.dark_mode;
            let cursor_theme = initial_cfg.appearance.cursor_theme.clone();
            let cursor_size = initial_cfg.appearance.cursor_size;
            rt.spawn_blocking(move || {
                crate::system_theme::sync_system_color_scheme(dm);
                if !cursor_theme.is_empty() {
                    crate::system_theme::sync_cursor_theme(&cursor_theme, cursor_size);
                }
            });
        }

        let (signal_tx, _) = broadcast::channel(128);
        let (cfg_tx, cfg_rx) = watch::channel(Arc::new(initial_cfg.clone()));
        let palette_watch = spawn_palette_watcher(Arc::clone(&dark_mode));
        let (palette_tx, palette_rx) = watch::channel(palette_watch.borrow().clone());
        {
            let mut src = palette_watch;
            let dst = palette_tx.clone();
            rt.spawn(async move {
                while src.changed().await.is_ok() {
                    let _ = dst.send(src.borrow().clone());
                }
            });
        }

        let compositor: DynCompositor = UmbrielCompositor::spawn(&rt);
        let audio = spawn_audio();
        let audio_viz = spawn_audio_visualizer();
        let backlight = spawn_backlight(&rt);
        let mpris = spawn_mpris(&rt);
        let network = spawn_network(&rt);
        let bluetooth = spawn_bluetooth(&rt);
        let power = spawn_power_profiles(&rt);
        let battery_rx = spawn_upower(&rt);
        let nightlight = NightLightHandle::spawn(
            initial_cfg.night_light.enabled,
            initial_cfg.night_light.temperature_k,
        );
        let wallpaper = WallpaperHandle::spawn(&initial_cfg.wallpaper, &rt);
        let notifications = spawn_notifications(&rt);
        let (dnd_tx, dnd_rx) = watch::channel(notifications.dnd());
        let tray = spawn_tray(&rt);
        let calendar = spawn_calendar(&rt);
        let apps_rx = desktop::spawn_app_watcher();
        let catalog = Arc::new(RwLock::new(apps_rx.borrow().clone()));
        let bangs = BangCatalog::spawn(&rt);
        let emoji = EmojiHandle::new();

        // Lock state -> watch channel
        let (lock_tx, lock_rx) = watch::channel(Arc::new(LockState::default()));
        let lock_tx_cb = lock_tx.clone();
        let lock = LockHandle::spawn(&rt, !side_by_side, move |st| {
            let _ = lock_tx_cb.send(Arc::new(st));
        });
        let _ = lock_tx.send(Arc::new(lock.snapshot()));

        // Polkit state -> watch channel
        let (polkit_tx, polkit_rx) = watch::channel(Arc::new(PolkitState::default()));
        let polkit_tx_cb = polkit_tx.clone();
        let polkit = PolkitHandle::spawn(&rt, side_by_side, move |st| {
            let _ = polkit_tx_cb.send(Arc::new(st));
        });

        // Clipboard -> watch channel
        let (clip_tx, clip_rx) = watch::channel(Arc::new(Vec::<ClipboardEntryView>::new()));
        let clip_tx_cb = clip_tx.clone();
        let clipboard = ClipboardHandle::spawn(&rt, move |entries| {
            let _ = clip_tx_cb.send(Arc::new(entries));
        });
        clipboard.emit_list();

        // Sysmon -> watch channel
        let (sysmon_tx, sysmon_rx) = watch::channel(Arc::new(Value::Null));
        let sysmon_tx_cb = sysmon_tx.clone();
        let sysmon = spawn_sysmon(&rt, move |val| {
            let _ = sysmon_tx_cb.send(Arc::new(val));
        });

        // Cursor catalog -> watch channel
        let (cc_tx, cc_rx) = watch::channel(Arc::new(Value::Null));
        let cc_tx_cb = cc_tx.clone();
        let cursor_catalog = CursorCatalogHandle::new(move |val| {
            let _ = cc_tx_cb.send(Arc::new(val));
        });

        let (recording_tx, recording_rx) = watch::channel(RecordingState::default());
        let (memory_tx, memory_rx) = watch::channel(MemoryStats::default());
        let cfg_arc = Arc::new(Mutex::new(initial_cfg.clone()));

        // Idle timer + PrepareForSleep lock orchestration
        let lock_idle = Arc::clone(&lock);
        let cfg_idle = Arc::clone(&cfg_arc);
        let lock_suspend = Arc::clone(&lock);
        let rt_suspend = rt.clone();
        let idle = IdleHandle::spawn(
            side_by_side,
            initial_cfg.power.idle_lock_sec,
            initial_cfg.power.idle_suspend_sec,
            IdleCallbacks {
                on_lock: Arc::new(move || {
                    let grace_sec = cfg_idle
                        .lock()
                        .map(|c| c.power.idle_lock_grace_sec.min(60))
                        .unwrap_or(0);
                    lock_idle.lock_with_grace(Duration::from_secs(grace_sec as u64));
                }),
                on_resume: Arc::new(|| {}),
                on_suspend: Arc::new(move || {
                    let was_locked = lock_suspend.is_locked();
                    lock_suspend.lock();
                    rt_suspend.spawn(async move {
                        if !was_locked {
                            tokio::time::sleep(Duration::from_millis(400)).await;
                        }
                        let _ = logind::suspend_system().await;
                    });
                }),
            },
        );

        let lock_sleep = Arc::clone(&lock);
        logind::spawn_prepare_for_sleep_watcher(&rt, side_by_side, move || {
            let was_locked = lock_sleep.is_locked();
            lock_sleep.lock();
            was_locked
        });

        // Reactive loop: keep AppCatalog synced
        {
            let mut rx = apps_rx.clone();
            let cat = Arc::clone(&catalog);
            rt.spawn(async move {
                while rx.changed().await.is_ok() {
                    let next = rx.borrow().clone();
                    if let Ok(mut w) = cat.write() {
                        *w = next;
                    }
                }
            });
        }

        // Reactive loop: forward NotificationEvent to CoreSignal
        {
            let mut rx = notifications.subscribe_events();
            let sig = signal_tx.clone();
            rt.spawn(async move {
                while let Ok(ev) = rx.recv().await {
                    match ev {
                        NotificationEvent::Added(entry) => {
                            let _ = sig.send(CoreSignal::NotificationAdded(entry));
                        }
                        NotificationEvent::Closed(id) => {
                            let _ = sig.send(CoreSignal::NotificationClosed(id));
                        }
                    }
                }
            });
        }

        // Reactive loop: 2s self-memory stats poller (PSS/RSS)
        {
            let tx = memory_tx;
            rt.spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_secs(2));
                loop {
                    tick.tick().await;
                    let (pss_mib, rss_mib) = crate::read_self_memory_mib();
                    let _ = tx.send(MemoryStats { pss_mib, rss_mib });
                }
            });
        }

        let snapshots = CoreSnapshots {
            config: cfg_rx,
            palette: palette_rx,
            compositor: compositor.state_rx(),
            audio: audio.state_rx.clone(),
            spectrum: audio_viz.spectrum_rx.clone(),
            backlight: backlight.state_rx.clone(),
            mpris: mpris.state_rx.clone(),
            network: network.state_rx.clone(),
            bluetooth: bluetooth.state_rx.clone(),
            power: power.state_rx.clone(),
            battery: battery_rx,
            wallpaper: wallpaper.state_rx.clone(),
            notifications: notifications.history_rx.clone(),
            dnd: dnd_rx,
            tray: tray.items_rx.clone(),
            calendar: calendar.state_rx.clone(),
            apps: apps_rx,
            lock: lock_rx,
            polkit: polkit_rx,
            clipboard: clip_rx,
            sysmon: sysmon_rx,
            cursor_catalog: cc_rx,
            recording: recording_rx,
            memory: memory_rx,
        };

        let runtime = Arc::new(Self {
            rt: rt.clone(),
            side_by_side,
            snapshots,
            signal_tx: signal_tx.clone(),
            cfg: cfg_arc,
            cfg_tx,
            dnd_tx,
            dark_mode,
            palette_tx,
            catalog,
            bangs,
            last_cycled: Mutex::new(HashMap::new()),
            recorder_child: Arc::new(Mutex::new(None)),
            recording_tx,
            compositor,
            audio,
            audio_viz,
            backlight,
            mpris,
            network,
            bluetooth,
            power,
            nightlight,
            wallpaper,
            notifications,
            tray,
            calendar,
            clipboard,
            emoji,
            lock,
            polkit,
            sysmon,
            cursor_catalog,
            idle,
        });

        // Reactive loop: drive audio_viz active state from MPRIS playback + config
        {
            let mut mpris_rx = runtime.mpris.state_rx.clone();
            let mut cfg_rx_viz = runtime.snapshots.config.clone();
            let rt_weak = Arc::downgrade(&runtime);
            rt.spawn(async move {
                loop {
                    tokio::select! {
                        r = mpris_rx.changed() => if r.is_err() { break; },
                        r = cfg_rx_viz.changed() => if r.is_err() { break; },
                    }
                    let Some(core) = rt_weak.upgrade() else {
                        break;
                    };
                    let playing = mpris_rx.borrow().is_playing;
                    let enabled = cfg_rx_viz.borrow().media.visualizer_enabled;
                    core.audio_viz.set_active(playing && enabled);
                }
            });
        }

        // Start `$XDG_RUNTIME_DIR/expd.sock` IPC server (skipped in `--side-by-side` mode).
        if !side_by_side {
            let sig_ipc = signal_tx;
            let rt_weak = Arc::downgrade(&runtime);
            if let Err(err) = crate::ipc::spawn_ipc_server(&rt, move |cmd| {
                if cmd == "ping" {
                    return "pong".to_string();
                }
                if cmd == "stats" || cmd == "stats --detailed" {
                    let (pss, rss) = crate::read_self_memory_mib();
                    let detailed = cmd.contains("--detailed");
                    if let Some(core) = rt_weak.upgrade() {
                        let windows = core.snapshots.compositor.borrow().windows.len();
                        let notifs = core.snapshots.notifications.borrow().len();
                        let tray_n = core.snapshots.tray.borrow().len();
                        if detailed {
                            return serde_json::json!({
                                "version": env!("CARGO_PKG_VERSION"),
                                "pssMiB": (pss * 10.0).round() / 10.0,
                                "rssMiB": (rss * 10.0).round() / 10.0,
                                "windows": windows,
                                "notifications": notifs,
                                "trayItems": tray_n,
                            })
                            .to_string();
                        }
                    }
                    return format!("pss={pss:.1}MiB rss={rss:.1}MiB");
                }
                if cmd == "close-or-hide"
                    && let Some(core) = rt_weak.upgrade()
                {
                    core.dispatch(CoreCommand::CloseOrHideFocused);
                    return "ok".to_string();
                }
                let _ = sig_ipc.send(CoreSignal::IpcCommand(cmd));
                "ok".to_string()
            }) {
                warn!("runtime: failed to start IPC server: {err}");
            }
        }

        info!(
            "runtime: expd-core v{} initialized (side_by_side={side_by_side})",
            env!("CARGO_PKG_VERSION")
        );
        runtime
    }

    pub fn subscribe_signals(&self) -> broadcast::Receiver<CoreSignal> {
        self.signal_tx.subscribe()
    }

    pub fn config_snapshot(&self) -> Arc<ShellConfig> {
        self.snapshots.config.borrow().clone()
    }

    pub fn catalog_snapshot(&self) -> Arc<AppCatalog> {
        self.catalog
            .read()
            .map(|g| Arc::clone(&*g))
            .unwrap_or_default()
    }

    pub fn deps_json(&self) -> Value {
        deps::deps_json("", "", "")
    }

    /// Synchronous in-process math + DuckDuckGo bang evaluation (< 5 µs) for zero-flicker
    /// keystroke updates in `Launcher`.
    pub fn eval_launcher(&self, query: &str) -> LauncherEvalResult {
        let math = bangs::eval_math(query);
        let bang = self.bangs.parse(query);
        let suggestions = if let Some(rest) = query.trim().strip_prefix('!') {
            self.bangs.suggest(rest, 8)
        } else {
            Vec::new()
        };
        LauncherEvalResult {
            math,
            bang,
            suggestions,
        }
    }

    /// Dispatch a strongly typed command directly into `CoreRuntime`.
    pub fn dispatch(self: &Arc<Self>, cmd: CoreCommand) {
        match cmd {
            CoreCommand::FocusWorkspace { index, output } => {
                self.compositor.focus_workspace(index, output);
            }
            CoreCommand::PrevWorkspace => self.compositor.prev_workspace(),
            CoreCommand::NextWorkspace => self.compositor.next_workspace(),
            CoreCommand::ToggleOverview => self.compositor.toggle_overview(),
            CoreCommand::NextKeyboardLayout => self.compositor.next_keyboard_layout(),
            CoreCommand::SwitchKeyboardLayout(idx) => self.compositor.switch_keyboard_layout(idx),
            CoreCommand::FocusWindow(id) => self.compositor.focus_window(id),
            CoreCommand::CloseWindow(id) => self.compositor.close_window(id),
            CoreCommand::CloseOrHideFocused => self.compositor.close_or_hide_focused(),
            CoreCommand::ToggleScratchpad(name) => self.compositor.toggle_scratchpad(name),
            CoreCommand::PresentSettingsWindow => self.compositor.present_settings_window(),

            CoreCommand::SetVolume(v) => self.audio.set_volume(v),
            CoreCommand::ToggleMute => self.audio.toggle_mute(),
            CoreCommand::SetMicVolume(v) => self.audio.set_mic_volume(v),
            CoreCommand::ToggleMicMute => self.audio.toggle_mic_mute(),
            CoreCommand::SetDefaultSink(s) => self.audio.set_default_sink(s),
            CoreCommand::SetDefaultSource(s) => self.audio.set_default_source(s),
            CoreCommand::SetAppVolume(idx, v) => self.audio.set_app_volume(idx, v),
            CoreCommand::SetAppMute { index, muted } => self.audio.set_app_mute(index, muted),
            CoreCommand::ToggleAppMute(idx) => self.audio.toggle_app_mute(idx),
            CoreCommand::SetCardProfile { card, profile } => {
                self.audio.set_card_profile(card, profile);
            }
            CoreCommand::SetBacklight(v) => self.backlight.set_brightness(v),

            CoreCommand::MediaTogglePlay => {
                let _ = self.mpris.cmd_tx.send(MediaCommand::TogglePlay);
            }
            CoreCommand::MediaNext => {
                let _ = self.mpris.cmd_tx.send(MediaCommand::Next);
            }
            CoreCommand::MediaPrev => {
                let _ = self.mpris.cmd_tx.send(MediaCommand::Previous);
            }
            CoreCommand::MediaSeekFraction(frac) => {
                let _ = self.mpris.cmd_tx.send(MediaCommand::SeekFraction(frac));
            }
            CoreCommand::MediaSetVolume(vol) => {
                let _ = self.mpris.cmd_tx.send(MediaCommand::SetVolume(vol));
            }
            CoreCommand::MediaSelectPlayer(p) => {
                let _ = self.mpris.cmd_tx.send(MediaCommand::SelectPlayer(p));
            }
            CoreCommand::MediaFocusPlayer => self.focus_active_media_player(),
            CoreCommand::SetVisualizerEnabled(enabled) => {
                self.mutate_config(|c| c.media.visualizer_enabled = enabled);
                let playing = self.mpris.state_rx.borrow().is_playing;
                self.audio_viz.set_active(playing && enabled);
            }

            CoreCommand::ToggleWifi => self.network.toggle_wifi(),
            CoreCommand::ToggleEthernet { device, connected } => {
                self.network.toggle_ethernet(device, connected);
            }
            CoreCommand::ScanWifi => self.network.request_scan(),
            CoreCommand::DisconnectWifi => self.network.disconnect_wifi(),
            CoreCommand::ConnectWifi {
                ap_path,
                ssid,
                password,
            } => {
                self.network.connect(ap_path, ssid, password);
            }
            CoreCommand::StartHotspot { ssid, password } => {
                self.network.start_hotspot(ssid, password);
            }
            CoreCommand::StopHotspot => self.network.stop_hotspot(),
            CoreCommand::ToggleBluetoothPower => self.bluetooth.toggle_power(),
            CoreCommand::SetBluetoothDiscovery(on) => self.bluetooth.set_discovery(on),
            CoreCommand::ConnectBluetooth(path) => self.bluetooth.connect(path),
            CoreCommand::DisconnectBluetooth(path) => self.bluetooth.disconnect(path),
            CoreCommand::CyclePowerProfile => self.power.cycle(),
            CoreCommand::SetPowerProfile(p) => self.power.set_profile(p),

            CoreCommand::ToggleDnd => {
                let next = !self.notifications.dnd();
                self.notifications.set_dnd(next);
                let _ = self.dnd_tx.send(next);
            }
            CoreCommand::SetDnd(v) => {
                self.notifications.set_dnd(v);
                let _ = self.dnd_tx.send(v);
            }
            CoreCommand::DismissNotification(id) => {
                let n = Arc::clone(&self.notifications);
                self.rt.spawn(async move { n.dismiss(id).await });
            }
            CoreCommand::ClearAllNotifications => {
                let n = Arc::clone(&self.notifications);
                self.rt.spawn(async move { n.clear_all().await });
            }
            CoreCommand::InvokeNotificationAction { id, action_key } => {
                let n = Arc::clone(&self.notifications);
                self.rt
                    .spawn(async move { n.invoke_action(id, &action_key).await });
            }
            CoreCommand::SendTestNotification => {
                let n = Arc::clone(&self.notifications);
                self.rt.spawn(async move {
                    n.push_local(
                        "expd",
                        "dialog-information",
                        "Test Notification",
                        "Notifications are working.",
                    )
                    .await;
                });
            }
            CoreCommand::TrayActivate {
                service,
                object_path,
            } => self.tray.activate(service, object_path),
            CoreCommand::TrayFetchMenu { service, menu_path } => {
                let sig = self.signal_tx.clone();
                self.rt.spawn(async move {
                    let items = TrayHandle::fetch_menu(&service, &menu_path).await;
                    let _ = sig.send(CoreSignal::TrayMenuReady {
                        service,
                        menu_path,
                        items,
                    });
                });
            }
            CoreCommand::TrayInvokeMenuItem {
                service,
                menu_path,
                id,
            } => self.tray.invoke_menu_item(service, menu_path, id),
            CoreCommand::CalendarRefresh => self.calendar.refresh_now(),
            CoreCommand::CalendarCreateEvent(ev) => self.calendar.create_event(&self.rt, ev),
            CoreCommand::CalendarOpenCreate(ev) => {
                crate::calendar::open_google_calendar_create(&ev);
            }
            CoreCommand::SaveQsLayout { tiles, spans } => {
                self.mutate_config(|c| {
                    c.bar.qs_tiles = tiles;
                    c.bar.qs_tile_spans = spans;
                });
            }

            CoreCommand::ToggleDarkMode => {
                let next = !self.dark_mode.load(Ordering::Relaxed);
                self.dark_mode.store(next, Ordering::Relaxed);
                self.mutate_config(|c| c.appearance.dark_mode = next);
                let _ = self.palette_tx.send(Arc::new(Palette::load(next)));
                if !self.side_by_side {
                    self.rt.spawn_blocking(move || {
                        crate::system_theme::sync_system_color_scheme(next);
                    });
                }
            }
            CoreCommand::SetNightLight { enabled, temp_k } => {
                let clamped = temp_k.clamp(2000, 6500);
                self.nightlight.apply(enabled, clamped);
                self.mutate_config(|c| {
                    c.night_light.enabled = enabled;
                    c.night_light.temperature_k = clamped;
                });
            }
            CoreCommand::WallpaperRefresh => self.wallpaper.refresh_list(),
            CoreCommand::WallpaperApply(p) => {
                let dark = self.dark_mode.load(Ordering::Relaxed);
                self.wallpaper.apply_wallpaper(&p, dark, true);
                self.mutate_config(|c| c.wallpaper.current = p);
            }
            CoreCommand::WallpaperRandom => {
                let dark = self.dark_mode.load(Ordering::Relaxed);
                self.wallpaper.random_next(dark);
                let cur = self.wallpaper.snapshot().current;
                if !cur.is_empty() {
                    self.mutate_config(|c| c.wallpaper.current = cur);
                }
            }
            CoreCommand::WallpaperToggleAnimate => {
                self.wallpaper.toggle_animate();
                let v = self.wallpaper.snapshot().animate;
                self.mutate_config(|c| c.wallpaper.animate = v);
            }
            CoreCommand::WallpaperToggleAutoRotate => {
                let v = self.wallpaper.toggle_auto_rotate();
                self.mutate_config(|c| c.wallpaper.auto_rotate = v);
            }

            CoreCommand::DockActivateApp { app_id, exec } => {
                self.activate_or_launch_app(&app_id, exec.as_deref());
            }
            CoreCommand::DockPinAppAt { app_id, index } => {
                self.mutate_config(|c| {
                    let mut idx = index;
                    if let Some(pos) = c
                        .dock
                        .pinned_apps
                        .iter()
                        .position(|p| p.eq_ignore_ascii_case(&app_id))
                    {
                        c.dock.pinned_apps.remove(pos);
                        if pos < idx {
                            idx = idx.saturating_sub(1);
                        }
                    }
                    let clamped = idx.min(c.dock.pinned_apps.len());
                    c.dock.pinned_apps.insert(clamped, app_id);
                });
            }
            CoreCommand::DockUnpinApp(app_id) => {
                self.mutate_config(|c| {
                    c.dock
                        .pinned_apps
                        .retain(|p| !p.eq_ignore_ascii_case(&app_id));
                });
            }
            CoreCommand::DockSetMode(mode) => {
                let norm = match mode.trim().to_ascii_lowercase().as_str() {
                    "always" => "always",
                    "off" => "off",
                    _ => "popup",
                };
                self.mutate_config(|c| c.dock.mode = norm.to_string());
            }
            CoreCommand::DockToggleGameMode => {
                self.mutate_config(|c| c.dock.game_mode = !c.dock.game_mode);
            }
            CoreCommand::LauncherLaunch {
                app_id,
                desktop_path,
            } => {
                let cat = self.catalog_snapshot();
                let found = desktop_path
                    .as_deref()
                    .and_then(|p| cat.apps.iter().find(|a| a.exec == p))
                    .or_else(|| {
                        cat.apps
                            .iter()
                            .find(|a| a.id.eq_ignore_ascii_case(&app_id))
                    });
                if let Some(app) = found {
                    desktop::launch_desktop_app(app, &[]);
                    let id_key = app.id.clone();
                    self.mutate_config(|c| {
                        *c.launcher.launch_counts.entry(id_key).or_insert(0) += 1;
                    });
                }
            }
            CoreCommand::LauncherRunShell(cmd) => desktop::launch_shell_command(&cmd),
            CoreCommand::LauncherRunTerminal(cmd) => desktop::launch_in_terminal(&cmd),
            CoreCommand::LauncherOpenUrl(url) => desktop::open_url(&url),
            CoreCommand::LauncherEvalBangOrMath(query) => {
                let result = self.eval_launcher(&query);
                let _ = self
                    .signal_tx
                    .send(CoreSignal::LauncherEvalReady { query, result });
            }

            CoreCommand::ClipboardPick(id) => self.clipboard.pick(&id),
            CoreCommand::ClipboardDelete(id) => self.clipboard.delete(&id),
            CoreCommand::ClipboardClear => self.clipboard.clear(),
            CoreCommand::ClipboardCopyText(text) => self.clipboard.copy_text(&text),
            CoreCommand::ClipboardCopyPng(bytes) => self.clipboard.copy_png_bytes(bytes),
            CoreCommand::CaptureNotify { title, body } => {
                let notifs = Arc::clone(&self.notifications);
                self.rt.spawn(async move {
                    notifs
                        .push_local("Expressive Capture", "camera-photo", &title, &body)
                        .await;
                });
            }
            CoreCommand::CaptureSetColorFormat(fmt) => {
                let norm = match fmt.trim().to_ascii_lowercase().as_str() {
                    "rgb" => "rgb",
                    "hsl" => "hsl",
                    _ => "hex",
                };
                self.mutate_config(|c| {
                    c.screenshots.color_picker_format = norm.to_string();
                });
            }
            CoreCommand::CaptureAddRecentColor(hex) => {
                let trimmed = hex.trim().to_ascii_uppercase();
                let valid = (trimmed.len() == 4 || trimmed.len() == 7)
                    && trimmed.starts_with('#')
                    && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit());
                if valid {
                    self.mutate_config(|c| {
                        c.screenshots
                            .recent_colors
                            .retain(|x| !x.eq_ignore_ascii_case(&trimmed));
                        c.screenshots.recent_colors.insert(0, trimmed.clone());
                        c.screenshots.recent_colors.truncate(6);
                    });
                }
            }

            CoreCommand::StartRecording {
                region,
                output,
                dir,
                with_audio,
                local_x,
                local_y,
                width,
                height,
            } => {
                self.start_recording(
                    region, output, dir, with_audio, local_x, local_y, width, height,
                );
            }
            CoreCommand::StopRecording => self.stop_recording(),

            CoreCommand::SessionLock => self.lock.lock(),
            CoreCommand::SessionLockWithGrace(grace) => self.lock.lock_with_grace(grace),
            CoreCommand::LockSubmitPassword(pw) => self.lock.submit_password(pw),
            CoreCommand::LockRetryFprint => self.lock.retry_fprint(),
            CoreCommand::LockGraceActivity => {
                self.lock.unlock_if_in_grace();
            }
            CoreCommand::SessionSuspend => {
                let was_locked = self.lock.is_locked();
                self.lock.lock();
                self.rt.spawn(async move {
                    if !was_locked {
                        tokio::time::sleep(Duration::from_millis(400)).await;
                    }
                    let _ = logind::suspend_system().await;
                });
            }
            CoreCommand::SessionReboot => {
                self.rt.spawn(async {
                    let _ = logind::reboot_system().await;
                });
            }
            CoreCommand::SessionPoweroff => {
                self.rt.spawn(async {
                    let _ = logind::poweroff_system().await;
                });
            }
            CoreCommand::SessionLogout => {
                self.rt.spawn(async {
                    let _ = logind::logout_session().await;
                });
            }
            CoreCommand::PolkitSubmit(resp) => self.polkit.submit(&resp),
            CoreCommand::PolkitCancel => self.polkit.cancel(),

            CoreCommand::SysmonSetViewing(v) => self.sysmon.set_viewing(v),
            CoreCommand::SysmonSetWidgetsViewing(v) => self.sysmon.set_widgets_viewing(v),
            CoreCommand::SysmonSetFilter(f) => self.sysmon.set_filter(f),
            CoreCommand::SysmonKillProcess {
                pid,
                start_time,
                force,
            } => {
                let sig = self.signal_tx.clone();
                let sysmon = Arc::clone(&self.sysmon);
                self.rt.spawn_blocking(move || {
                    match crate::sysmon::kill_process(pid, start_time, force) {
                        Ok(()) => sysmon.set_viewing(true),
                        Err(err) => {
                            let _ = sig.send(CoreSignal::Toast {
                                title: "Process termination failed".into(),
                                body: err,
                            });
                        }
                    }
                });
            }

            CoreCommand::CursorCatalogRefresh => self.cursor_catalog.emit_refresh(),
            CoreCommand::CursorInstall(id) => self.cursor_catalog.install(&self.rt, id),
            CoreCommand::CursorUninstall(id) => {
                let active = self.config_snapshot().appearance.cursor_theme.clone();
                let size = self.config_snapshot().appearance.cursor_size;
                let this = Arc::clone(self);
                self.cursor_catalog
                    .uninstall(&self.rt, id, move |removed_id, ok| {
                        if ok && active.eq_ignore_ascii_case(&removed_id) {
                            this.mutate_config(|c| c.appearance.cursor_theme.clear());
                            crate::system_theme::sync_cursor_theme("", size);
                        }
                    });
            }
        }
    }

    pub fn mutate_config(&self, f: impl FnOnce(&mut ShellConfig)) {
        if let Ok(mut c) = self.cfg.lock() {
            f(&mut c);
            c.power.idle_lock_grace_sec = c.power.idle_lock_grace_sec.min(60);
            c.bar.normalize_top_bar_sections();
            let _ = c.save();
            let snap = Arc::new(c.clone());
            let lock_sec = c.power.idle_lock_sec;
            let suspend_sec = c.power.idle_suspend_sec;
            drop(c);
            self.idle.apply(lock_sec, suspend_sec);
            let _ = self.cfg_tx.send(snap);
        }
    }

    fn activate_or_launch_app(&self, app_id: &str, exec: Option<&str>) {
        let state = self.snapshots.compositor.borrow().clone();
        let needle = app_id.to_ascii_lowercase();
        let mut matching: Vec<&crate::umbriel::WindowInfo> = state
            .windows
            .iter()
            .filter(|w| w.app_id.to_ascii_lowercase() == needle)
            .collect();
        matching.sort_by_key(|w| w.id.parse::<u64>().unwrap_or(u64::MAX));

        if !matching.is_empty() {
            let last = self
                .last_cycled
                .lock()
                .ok()
                .and_then(|m| m.get(&needle).cloned());
            let focused_idx = matching.iter().position(|w| w.focused);
            let next_idx = if let Some(fi) = focused_idx {
                (fi + 1) % matching.len()
            } else if let Some(last_id) = last
                && let Some(li) = matching.iter().position(|w| w.id == last_id)
            {
                (li + 1) % matching.len()
            } else {
                0
            };
            let target_id = matching[next_idx].id.clone();
            if let Ok(mut m) = self.last_cycled.lock() {
                m.insert(needle, target_id.clone());
            }
            self.compositor.focus_window(target_id);
            return;
        }

        let cat = self.catalog_snapshot();
        if let Some(app) = cat
            .apps
            .iter()
            .find(|a| a.id.eq_ignore_ascii_case(app_id))
        {
            desktop::launch_desktop_app(app, &[]);
        } else if let Some(cmd) = exec
            && !cmd.is_empty()
        {
            desktop::launch_shell_command(cmd);
        }
    }

    fn focus_active_media_player(&self) {
        let media = self.mpris.state_rx.borrow().clone();
        if media.bus_name.is_empty() {
            return;
        }
        let comp = self.snapshots.compositor.borrow().clone();
        let p_id = media.desktop_entry.to_ascii_lowercase();
        let p_name = media.player_name.to_ascii_lowercase();
        let title_lo = media.title.to_ascii_lowercase();

        let best = comp
            .windows
            .iter()
            .filter_map(|w| {
                let aid = w.app_id.to_ascii_lowercase();
                let t = w.title.to_ascii_lowercase();
                let mut score = 0i32;
                if !p_id.is_empty() && aid == p_id {
                    score += 100;
                } else if !p_id.is_empty() && aid.contains(&p_id) {
                    score += 60;
                } else if !p_name.is_empty() && (aid.contains(&p_name) || t.contains(&p_name)) {
                    score += 40;
                }
                if !title_lo.is_empty() && t.contains(&title_lo) {
                    score += 80;
                }
                (score > 0).then_some((score, w.id.clone()))
            })
            .max_by_key(|(s, _)| *s);

        if let Some((_, wid)) = best {
            self.compositor.focus_window(wid);
        } else if media.can_raise {
            let _ = self.mpris.cmd_tx.send(MediaCommand::Raise);
        }
    }

    /// Start screen recording with `wf-recorder`:
    /// - Reads default PulseAudio monitor sink directly from `audio.state_rx` (no `pactl` shell-out!)
    /// - Tracks child PID directly so `stop_recording` sends `SIGINT` to our own child (no `pkill`!)
    #[allow(clippy::too_many_arguments)]
    fn start_recording(
        self: &Arc<Self>,
        region: Option<String>,
        output: Option<String>,
        dir_override: Option<String>,
        with_audio: bool,
        local_x: i32,
        local_y: i32,
        width: i32,
        height: i32,
    ) {
        if self.snapshots.recording.borrow().active {
            return;
        }
        let dir = dir_override
            .filter(|s| !s.trim().is_empty())
            .map(|s| crate::util::expand_tilde(&s))
            .unwrap_or_else(|| {
                dirs::video_dir()
                    .unwrap_or_else(|| dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp")))
                    .join("Recordings")
            });
        let _ = std::fs::create_dir_all(&dir);
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let out_path = dir
            .join(format!("recording-{stamp}.mp4"))
            .to_string_lossy()
            .to_string();

        let audio_arg = if with_audio {
            let sink = self.audio.state_rx.borrow().default_sink.clone();
            if sink.is_empty() {
                Some(String::new())
            } else {
                Some(format!("{sink}.monitor"))
            }
        } else {
            None
        };

        let recorder_slot = Arc::clone(&self.recorder_child);
        let rec_tx = self.recording_tx.clone();
        let sig_tx = self.signal_tx.clone();
        let notifs = Arc::clone(&self.notifications);
        let out_name = output.clone().unwrap_or_default();

        self.rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(120)).await;
            let mut cmd = tokio::process::Command::new("wf-recorder");
            if let Some(geom) = region.as_deref()
                && !geom.trim().is_empty()
            {
                cmd.args(["-g", geom.trim()]);
            } else if !out_name.trim().is_empty() {
                cmd.args(["-o", out_name.trim()]);
            }
            if let Some(src) = audio_arg.as_deref() {
                if src.is_empty() {
                    cmd.arg("--audio");
                } else {
                    cmd.arg(format!("--audio={src}"));
                }
            }
            cmd.args(["-f", &out_path])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());

            let child = match cmd.spawn() {
                Ok(c) => c,
                Err(err) => {
                    warn!("capture: failed to start wf-recorder: {err}");
                    let _ = sig_tx.send(CoreSignal::Toast {
                        title: "Screen Recording Failed".into(),
                        body: format!("Could not launch wf-recorder: {err}"),
                    });
                    return;
                }
            };

            let started_at = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = rec_tx.send(RecordingState {
                active: true,
                path: out_path.clone(),
                started_at_unix: started_at,
                with_audio,
                output: out_name,
                local_x,
                local_y,
                width,
                height,
            });
            if let Ok(mut g) = recorder_slot.lock() {
                *g = Some((child, out_path.clone()));
            }

            let t0 = Instant::now();
            loop {
                tokio::time::sleep(Duration::from_millis(200)).await;
                let exited = {
                    let Ok(mut g) = recorder_slot.lock() else {
                        break;
                    };
                    if let Some((ref mut c, _)) = *g {
                        match c.try_wait() {
                            Ok(Some(status)) => {
                                let (_, path) = g.take().unwrap();
                                Some((
                                    status.success() || t0.elapsed() > Duration::from_secs(1),
                                    path,
                                ))
                            }
                            Ok(None) => None,
                            Err(_) => {
                                let (_, path) = g.take().unwrap();
                                Some((false, path))
                            }
                        }
                    } else {
                        break;
                    }
                };
                if let Some((ok, path)) = exited {
                    let _ = rec_tx.send(RecordingState::default());
                    if ok
                        && std::fs::metadata(&path)
                            .map(|m| m.len() > 0)
                            .unwrap_or(false)
                    {
                        crate::clipboard::copy_file_uri(&path);
                        notifs
                            .push_local("Screen Recorder", "media-record", "Recording saved", &path)
                            .await;
                    }
                    let _ = sig_tx.send(CoreSignal::RecordingFinished { path, ok });
                    break;
                }
            }
        });
    }

    fn stop_recording(&self) {
        if let Ok(g) = self.recorder_child.lock()
            && let Some((ref child, _)) = *g
            && let Some(pid) = child.id()
        {
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGINT);
            }
        }
    }
}
