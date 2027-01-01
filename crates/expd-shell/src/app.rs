//! `pop-os/iced` multi-surface daemon orchestrating all Phase 2 surfaces:
//! - Per-output `WallpaperLayer` (`Layer::Background`, unified WGSL dual-slot shader)
//! - Per-output `TopBar` (`Layer::Top`, all 8 modules)
//! - Lazy `OsdPopup` (`Layer::Overlay`, bottom-center, click-through)
//! - Lazy `NotificationToasts` (`Layer::Overlay`, top-right, hover-paused)
//! - Lazy `ShellToolTip` (`Layer::Overlay`, click-through)

use crate::platform::{
    EdgeAnchors, KeyboardFocus, LayerSurfaceSpec, OutputTarget, PlatformOutputEvent,
    PlatformSurface, SurfaceLayer, SurfaceMargins,
};
use crate::views::osd::{OsdPayload, OsdState};
use crate::views::toasts::{ToastMessage, ToastsState};
use crate::views::tooltip::{TooltipState, TooltipSurfaceAction};
use crate::views::topbar::{self, TopBarAnimState, TopBarContext, TopBarMessage};
use crate::views::wallpaper::{DecodedWallpaper, WallpaperController, decode_wallpaper_blocking};
use expd_core::audio::AudioState;
use expd_core::audio_viz::BAND_COUNT;
use expd_core::backlight::BacklightState;
use expd_core::bluetooth::BluetoothState;
use expd_core::config::ShellConfig;
use expd_core::desktop::AppCatalog;
use expd_core::mpris::MediaState;
use expd_core::network::NetworkState;
use expd_core::notifications::NotificationEntry;
use expd_core::runtime::{CoreCommand, CoreRuntime, CoreSignal, MemoryStats};
use expd_core::theme::Palette;
use expd_core::tray::TrayItem;
use expd_core::umbriel::UmbrielState;
use expd_core::upower::BatteryState;
use expd_core::wallpaper::WallpaperState;
use expd_ui::icons::{AppIconCache, IconName};
use expd_ui::motion::MotionScale;
use expd_ui::theme::{ExpdTheme, ThemeAnimator};
use iced::widget::container;
use iced::{Color, Element, Subscription, Task, Theme, window};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::info;

#[derive(Debug, Clone)]
pub enum Message {
    // Platform & clock
    OutputEvent(PlatformOutputEvent),
    WindowOpened(window::Id),
    FrameTick(Instant),
    ClockTick,
    OverlayTimerTick,

    // Core snapshots & signals
    ConfigUpdated(Arc<ShellConfig>),
    PaletteUpdated(Arc<Palette>),
    CompositorUpdated(UmbrielState),
    AudioUpdated(AudioState),
    SpectrumUpdated([f32; BAND_COUNT]),
    BacklightUpdated(BacklightState),
    MediaUpdated(MediaState),
    NetworkUpdated(NetworkState),
    BluetoothUpdated(BluetoothState),
    BatteryUpdated(BatteryState),
    WallpaperUpdated(WallpaperState),
    WallpaperDecoded(String, Option<Arc<DecodedWallpaper>>),
    NotificationsUpdated(Vec<NotificationEntry>),
    DndUpdated(bool),
    TrayUpdated(Vec<TrayItem>),
    AppsUpdated(Arc<AppCatalog>),
    MemoryUpdated(MemoryStats),
    CoreSignal(CoreSignal),

    // View messages
    TopBar(TopBarMessage),
    Toast(ToastMessage),
    Quit,
}

#[derive(Debug, Clone)]
struct OutputSurfaces {
    name: String,
    handle: crate::platform::wayland::OutputHandle,
    topbar_id: window::Id,
    wallpaper_id: Option<window::Id>,
}

pub struct ShellApp {
    core: Arc<CoreRuntime>,
    theme_anim: ThemeAnimator,
    ui_theme: ExpdTheme,
    icon_cache: RefCell<AppIconCache>,

    // Live state snapshots
    cfg: Arc<ShellConfig>,
    compositor: UmbrielState,
    audio: AudioState,
    audio_seen: bool,
    spectrum: [f32; BAND_COUNT],
    backlight: BacklightState,
    backlight_seen: bool,
    media: MediaState,
    network: NetworkState,
    bluetooth: BluetoothState,
    battery: BatteryState,
    wallpaper_state: WallpaperState,
    notif_count: usize,
    dnd: bool,
    tray: Vec<TrayItem>,
    apps: Arc<AppCatalog>,
    memory: MemoryStats,
    now_local: chrono::DateTime<chrono::Local>,

    // Multi-monitor & lazy overlay surfaces
    fallback_topbar_id: Option<window::Id>,
    outputs: HashMap<u32, OutputSurfaces>,
    wallpaper: WallpaperController,
    osd: OsdState,
    toasts: ToastsState,
    tooltip: TooltipState,

    // Transient UI state
    topbar_anim: TopBarAnimState,
    active_shade: Option<String>,
    media_hovered: bool,
    last_frame_at: Option<Instant>,
    last_ws_scroll: Option<Instant>,
}

impl ShellApp {
    pub fn boot(core: Arc<CoreRuntime>) -> (Self, Task<Message>) {
        let cfg = core.snapshots.config.borrow().clone();
        let palette = core.snapshots.palette.borrow().clone();
        let wallpaper_state = core.snapshots.wallpaper.borrow().clone();
        let compositor = core.snapshots.compositor.borrow().clone();
        let audio = core.snapshots.audio.borrow().clone();
        let spectrum = *core.snapshots.spectrum.borrow();
        let backlight = core.snapshots.backlight.borrow().clone();
        let media = core.snapshots.mpris.borrow().clone();
        let network = core.snapshots.network.borrow().clone();
        let bluetooth = core.snapshots.bluetooth.borrow().clone();
        let battery = core.snapshots.battery.borrow().clone();
        let notif_count = core.snapshots.notifications.borrow().len();
        let dnd = *core.snapshots.dnd.borrow();
        let tray = core.snapshots.tray.borrow().clone();
        let apps = core.snapshots.apps.borrow().clone();
        let memory = *core.snapshots.memory.borrow();

        let theme_anim = ThemeAnimator::new(&palette);
        let ui_theme =
            theme_anim.theme_with_fonts(&cfg.appearance.font_sans, &cfg.appearance.font_mono);
        let icon_cache = RefCell::new(AppIconCache::new(cfg.appearance.icon_theme.clone()));
        let mut topbar_anim = TopBarAnimState::default();
        topbar_anim.sync_targets(
            &battery,
            &compositor,
            media.is_playing,
            cfg.media.visualizer_enabled,
            true,
        );

        // Open an initial TopBar on Active output immediately; once Wayland OutputEvents arrive,
        // per-output surfaces cleanly replace it.
        let bar_id = window::Id::unique();
        let mut tasks = vec![open_topbar_task(
            bar_id,
            OutputTarget::Active,
            &cfg,
            core.side_by_side,
        )];

        // Kick off initial wallpaper decode off-thread if not side-by-side.
        let mut wp_ctrl = WallpaperController::default();
        if !core.side_by_side && !wallpaper_state.current.is_empty() {
            wp_ctrl.requested_path = wallpaper_state.current.clone();
            let path = wallpaper_state.current.clone();
            tasks.push(Task::perform(
                async move {
                    let p = path.clone();
                    let decoded = tokio::task::spawn_blocking(move || decode_wallpaper_blocking(&p))
                        .await
                        .ok()
                        .flatten();
                    (path, decoded)
                },
                |(p, d)| Message::WallpaperDecoded(p, d),
            ));
        }

        let app = Self {
            core,
            theme_anim,
            ui_theme,
            icon_cache,
            cfg,
            compositor,
            audio,
            audio_seen: false,
            spectrum,
            backlight,
            backlight_seen: false,
            media,
            network,
            bluetooth,
            battery,
            wallpaper_state,
            notif_count,
            dnd,
            tray,
            apps,
            memory,
            now_local: chrono::Local::now(),
            fallback_topbar_id: Some(bar_id),
            outputs: HashMap::new(),
            wallpaper: wp_ctrl,
            osd: OsdState::default(),
            toasts: ToastsState::default(),
            tooltip: TooltipState::default(),
            topbar_anim,
            active_shade: None,
            media_hovered: false,
            last_frame_at: None,
            last_ws_scroll: None,
        };
        (app, Task::batch(tasks))
    }

    pub fn title(&self, _id: window::Id) -> String {
        "expd".to_string()
    }

    pub fn theme(&self, _id: window::Id) -> Theme {
        self.theme_anim.theme().to_iced_theme()
    }

    pub fn style(&self, theme: &Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: theme.palette().text,
            icon_color: theme.palette().text,
        }
    }

    fn motion_scale(&self) -> MotionScale {
        MotionScale::default()
    }

    fn is_wallpaper_paused(&self) -> bool {
        if self.core.snapshots.lock.borrow().locked {
            return true;
        }
        // Pause animated GIFs when all outputs have a visible fullscreen window.
        let any_fs = self
            .compositor
            .windows
            .iter()
            .any(|w| w.visible && !w.minimized && (w.fullscreen || w.windowed_fullscreen));
        any_fs && self.outputs.len() <= 1
    }

    fn has_active_animations(&self) -> bool {
        self.theme_anim.is_animating()
            || self.topbar_anim.is_animating()
            || self.osd.is_animating()
            || self.toasts.is_animating()
            || self.tooltip.is_animating()
            || (!self.core.side_by_side
                && self
                    .wallpaper
                    .is_animating(self.wallpaper_state.animate, self.is_wallpaper_paused()))
    }

    fn apply_tooltip_action(&mut self, action: TooltipSurfaceAction) -> Task<Message> {
        match action {
            TooltipSurfaceAction::None => Task::none(),
            TooltipSurfaceAction::Close(id) => PlatformSurface::close_layer(id),
            TooltipSurfaceAction::Open {
                output_key,
                from_bottom,
            } => {
                let id = window::Id::unique();
                self.tooltip.surface_id = Some(id);
                let floating = self.cfg.bar.bg_style == "floating";
                let bar_h = self.cfg.bar.height.clamp(26, 64) as i32 + if floating { 8 } else { 0 };
                let sbs_extra = if self.core.side_by_side && from_bottom {
                    8
                } else {
                    0
                };
                let output = output_key
                    .and_then(|k| self.outputs.get(&k))
                    .map(|o| OutputTarget::Output(o.handle.clone()))
                    .unwrap_or(OutputTarget::Active);
                PlatformSurface::open_layer(LayerSurfaceSpec {
                    id,
                    namespace: "expd-tooltip".into(),
                    layer: SurfaceLayer::Overlay,
                    output,
                    anchors: EdgeAnchors {
                        top: !from_bottom,
                        bottom: from_bottom,
                        left: true,
                        right: true,
                    },
                    size: Some((None, Some(52))),
                    exclusive_zone: -1,
                    margins: SurfaceMargins {
                        top: if from_bottom { 0 } else { bar_h + 4 },
                        right: 0,
                        bottom: if from_bottom {
                            bar_h + 4 + sbs_extra
                        } else {
                            0
                        },
                        left: 0,
                    },
                    keyboard: KeyboardFocus::None,
                    input_zones: Some(Vec::new()),
                })
            }
        }
    }

    fn trigger_osd(&mut self, payload: OsdPayload) -> Task<Message> {
        if self.osd.show(payload) {
            let id = window::Id::unique();
            self.osd.surface_id = Some(id);
            PlatformSurface::open_layer(LayerSurfaceSpec {
                id,
                namespace: "expd-osd".into(),
                layer: SurfaceLayer::Overlay,
                output: OutputTarget::Active,
                anchors: EdgeAnchors {
                    top: false,
                    bottom: true,
                    left: false,
                    right: false,
                },
                size: Some((Some(280), Some(64))),
                exclusive_zone: -1,
                margins: SurfaceMargins {
                    bottom: 68,
                    ..Default::default()
                },
                keyboard: KeyboardFocus::None,
                // Click-through!
                input_zones: Some(Vec::new()),
            })
        } else {
            Task::none()
        }
    }

    fn open_toasts_surface(&mut self) -> Task<Message> {
        if self.toasts.surface_id.is_some() {
            return Task::none();
        }
        let id = window::Id::unique();
        self.toasts.surface_id = Some(id);
        let bottom_bar = self.cfg.bar.position == "bottom";
        let bar_h = self.cfg.bar.height as i32;
        PlatformSurface::open_layer(LayerSurfaceSpec {
            id,
            namespace: "expd-toasts".into(),
            layer: SurfaceLayer::Overlay,
            output: OutputTarget::Active,
            anchors: EdgeAnchors {
                top: !bottom_bar,
                bottom: bottom_bar,
                left: false,
                right: true,
            },
            size: Some((Some(372), Some(460))),
            exclusive_zone: -1,
            margins: SurfaceMargins {
                top: if bottom_bar { 8 } else { bar_h + 8 },
                right: 8,
                bottom: if bottom_bar { bar_h + 8 } else { 8 },
                left: 0,
            },
            keyboard: KeyboardFocus::None,
            input_zones: None,
        })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OutputEvent(ev) => match ev {
                PlatformOutputEvent::Created {
                    key,
                    name,
                    handle,
                    ..
                } => {
                    if self.outputs.contains_key(&key) {
                        return Task::none();
                    }
                    let mut tasks = Vec::new();
                    // Close the temporary fallback Active-output TopBar once real outputs arrive.
                    if let Some(fb) = self.fallback_topbar_id.take() {
                        tasks.push(PlatformSurface::close_layer(fb));
                    }
                    let bar_id = window::Id::unique();
                    tasks.push(open_topbar_task(
                        bar_id,
                        OutputTarget::Output(handle.clone()),
                        &self.cfg,
                        self.core.side_by_side,
                    ));
                    let wallpaper_id = if !self.core.side_by_side {
                        let wp_id = window::Id::unique();
                        tasks.push(open_wallpaper_task(
                            wp_id,
                            OutputTarget::Output(handle.clone()),
                        ));
                        Some(wp_id)
                    } else {
                        None
                    };
                    info!("shell: mounted output '{name}' (key={key})");
                    self.outputs.insert(
                        key,
                        OutputSurfaces {
                            name,
                            handle,
                            topbar_id: bar_id,
                            wallpaper_id,
                        },
                    );
                    Task::batch(tasks)
                }
                PlatformOutputEvent::Updated { key, name, .. } => {
                    if let Some(o) = self.outputs.get_mut(&key) {
                        o.name = name;
                    }
                    Task::none()
                }
                PlatformOutputEvent::Removed { key } => {
                    if let Some(old) = self.outputs.remove(&key) {
                        let mut tasks = vec![PlatformSurface::close_layer(old.topbar_id)];
                        if let Some(wp) = old.wallpaper_id {
                            tasks.push(PlatformSurface::close_layer(wp));
                        }
                        return Task::batch(tasks);
                    }
                    Task::none()
                }
            },

            Message::WindowOpened(id) => {
                if self.tooltip.surface_id == Some(id) {
                    self.tooltip.on_surface_opened();
                }
                Task::none()
            }

            Message::FrameTick(now) => {
                let dt = self
                    .last_frame_at
                    .map(|prev| now.saturating_duration_since(prev).as_secs_f32().min(0.05))
                    .unwrap_or(1.0 / 60.0);
                self.last_frame_at = Some(now);

                self.theme_anim.tick(now);
                self.ui_theme = self.theme_anim.theme_with_fonts(
                    &self.cfg.appearance.font_sans,
                    &self.cfg.appearance.font_mono,
                );
                let scale = self.motion_scale();
                self.topbar_anim.tick(dt, scale);
                let paused = self.is_wallpaper_paused();
                self.wallpaper
                    .tick(now, self.wallpaper_state.animate, paused);

                let mut tasks = Vec::new();
                if let Some(closed_osd) = self.osd.tick(now, dt, scale) {
                    tasks.push(PlatformSurface::close_layer(closed_osd));
                }
                if let Some(closed_toasts) = self.toasts.tick(now, dt, scale) {
                    tasks.push(PlatformSurface::close_layer(closed_toasts));
                }
                let tip_act = self.tooltip.tick(now, dt, scale);
                tasks.push(self.apply_tooltip_action(tip_act));
                if !self.has_active_animations() {
                    self.last_frame_at = None;
                }
                Task::batch(tasks)
            }

            Message::OverlayTimerTick => {
                let now = Instant::now();
                let scale = self.motion_scale();
                let mut tasks = Vec::new();
                if let Some(closed_osd) = self.osd.tick(now, 0.0, scale) {
                    tasks.push(PlatformSurface::close_layer(closed_osd));
                }
                if let Some(closed_toasts) = self.toasts.tick(now, 0.0, scale) {
                    tasks.push(PlatformSurface::close_layer(closed_toasts));
                }
                let tip_act = self.tooltip.tick(now, 0.0, scale);
                tasks.push(self.apply_tooltip_action(tip_act));
                Task::batch(tasks)
            }

            Message::ClockTick => {
                self.now_local = chrono::Local::now();
                Task::none()
            }

            Message::ConfigUpdated(cfg) => {
                self.icon_cache
                    .borrow_mut()
                    .set_theme(cfg.appearance.icon_theme.clone());
                self.cfg = cfg;
                self.ui_theme = self.theme_anim.theme_with_fonts(
                    &self.cfg.appearance.font_sans,
                    &self.cfg.appearance.font_mono,
                );
                self.topbar_anim.sync_targets(
                    &self.battery,
                    &self.compositor,
                    self.media.is_playing,
                    self.cfg.media.visualizer_enabled,
                    false,
                );
                Task::none()
            }

            Message::PaletteUpdated(pal) => {
                self.theme_anim.set_target(&pal, false);
                self.ui_theme = self.theme_anim.theme_with_fonts(
                    &self.cfg.appearance.font_sans,
                    &self.cfg.appearance.font_mono,
                );
                Task::none()
            }

            Message::CompositorUpdated(st) => {
                self.compositor = st;
                self.topbar_anim.sync_targets(
                    &self.battery,
                    &self.compositor,
                    self.media.is_playing,
                    self.cfg.media.visualizer_enabled,
                    false,
                );
                Task::none()
            }

            Message::AudioUpdated(next) => {
                let prev = std::mem::replace(&mut self.audio, next);
                if !self.audio_seen {
                    if self.audio.connected {
                        self.audio_seen = true;
                    }
                    return Task::none();
                }
                if !prev.connected || !self.audio.connected {
                    return Task::none();
                }
                if self.audio.muted != prev.muted
                    || (self.audio.volume - prev.volume).abs() >= 0.009
                {
                    let icon = if self.audio.muted || self.audio.volume <= 0.005 {
                        IconName::VolumeMute
                    } else if self.audio.volume < 0.45 {
                        IconName::VolumeLow
                    } else {
                        IconName::VolumeHigh
                    };
                    return self.trigger_osd(OsdPayload {
                        icon,
                        label: "Volume".into(),
                        value: Some(self.audio.volume as f32),
                        muted: self.audio.muted,
                    });
                }
                if self.audio.mic_muted != prev.mic_muted {
                    return self.trigger_osd(OsdPayload {
                        icon: if self.audio.mic_muted {
                            IconName::MicOff
                        } else {
                            IconName::Mic
                        },
                        label: if self.audio.mic_muted {
                            "Microphone muted".into()
                        } else {
                            "Microphone active".into()
                        },
                        value: None,
                        muted: self.audio.mic_muted,
                    });
                }
                Task::none()
            }

            Message::SpectrumUpdated(bands) => {
                self.spectrum = bands;
                Task::none()
            }

            Message::BacklightUpdated(next) => {
                let prev = std::mem::replace(&mut self.backlight, next);
                if !self.backlight_seen {
                    if self.backlight.available {
                        self.backlight_seen = true;
                    }
                    return Task::none();
                }
                let frac = |b: &BacklightState| {
                    if b.max_brightness > 0 {
                        b.brightness as f64 / b.max_brightness as f64
                    } else {
                        0.0
                    }
                };
                let cur_f = frac(&self.backlight);
                if prev.available
                    && self.backlight.available
                    && (cur_f - frac(&prev)).abs() >= 0.009
                {
                    return self.trigger_osd(OsdPayload {
                        icon: IconName::Brightness,
                        label: "Brightness".into(),
                        value: Some(cur_f as f32),
                        muted: false,
                    });
                }
                Task::none()
            }

            Message::MediaUpdated(st) => {
                self.media = st;
                self.topbar_anim.sync_targets(
                    &self.battery,
                    &self.compositor,
                    self.media.is_playing,
                    self.cfg.media.visualizer_enabled,
                    false,
                );
                Task::none()
            }
            Message::NetworkUpdated(st) => {
                self.network = st;
                Task::none()
            }
            Message::BluetoothUpdated(st) => {
                self.bluetooth = st;
                Task::none()
            }
            Message::BatteryUpdated(st) => {
                self.battery = st;
                self.topbar_anim.sync_targets(
                    &self.battery,
                    &self.compositor,
                    self.media.is_playing,
                    self.cfg.media.visualizer_enabled,
                    false,
                );
                Task::none()
            }
            Message::WallpaperUpdated(st) => {
                let next_path = st.current.clone();
                self.wallpaper_state = st;
                if !self.core.side_by_side
                    && !next_path.is_empty()
                    && next_path != self.wallpaper.requested_path
                {
                    self.wallpaper.requested_path = next_path.clone();
                    return Task::perform(
                        async move {
                            let p = next_path.clone();
                            let decoded =
                                tokio::task::spawn_blocking(move || decode_wallpaper_blocking(&p))
                                    .await
                                    .ok()
                                    .flatten();
                            (next_path, decoded)
                        },
                        |(p, d)| Message::WallpaperDecoded(p, d),
                    );
                }
                Task::none()
            }
            Message::WallpaperDecoded(path, decoded) => {
                if path == self.wallpaper.requested_path
                    && let Some(dec) = decoded
                {
                    self.wallpaper
                        .apply_decoded(dec, &self.wallpaper_state.transition);
                }
                Task::none()
            }
            Message::NotificationsUpdated(list) => {
                self.notif_count = list.len();
                Task::none()
            }
            Message::DndUpdated(dnd) => {
                self.dnd = dnd;
                Task::none()
            }
            Message::TrayUpdated(items) => {
                self.tray = items;
                Task::none()
            }
            Message::AppsUpdated(apps) => {
                self.apps = apps;
                Task::none()
            }
            Message::MemoryUpdated(mem) => {
                self.memory = mem;
                Task::none()
            }

            Message::CoreSignal(sig) => match sig {
                CoreSignal::IpcCommand(cmd) => self.handle_ipc(cmd),
                CoreSignal::NotificationAdded(entry) => {
                    if self.dnd {
                        return Task::none();
                    }
                    if self.toasts.push(entry) {
                        return self.open_toasts_surface();
                    }
                    Task::none()
                }
                CoreSignal::NotificationClosed(id) => {
                    self.toasts.dismiss(id);
                    Task::none()
                }
                CoreSignal::Toast { title, body } => {
                    let entry = NotificationEntry {
                        id: rand_local_id(),
                        app_name: "expd".into(),
                        desktop_entry: String::new(),
                        app_icon: String::new(),
                        image_path: String::new(),
                        image_data: None,
                        attachment_path: String::new(),
                        summary: title,
                        body,
                        actions: Vec::new(),
                        has_default_action: false,
                        urgency: 1,
                        time_label: chrono::Local::now().format("%H:%M").to_string(),
                        timeout_ms: 4500,
                    };
                    if self.toasts.push(entry) {
                        return self.open_toasts_surface();
                    }
                    Task::none()
                }
                _ => Task::none(),
            },

            Message::TopBar(msg) => match msg {
                TopBarMessage::ToggleShade(name) => {
                    if self.active_shade.as_deref() == Some(name.as_str()) {
                        self.active_shade = None;
                    } else {
                        self.active_shade = Some(name);
                    }
                    Task::none()
                }
                TopBarMessage::CloseOverlays => {
                    self.active_shade = None;
                    self.tooltip.hide(true);
                    Task::none()
                }
                TopBarMessage::FocusWorkspace { index, output } => {
                    let out = (!output.is_empty()).then_some(output);
                    self.core
                        .dispatch(CoreCommand::FocusWorkspace { index, output: out });
                    Task::none()
                }
                TopBarMessage::PrevWorkspace => {
                    let now = Instant::now();
                    if self
                        .last_ws_scroll
                        .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(110))
                    {
                        return Task::none();
                    }
                    self.last_ws_scroll = Some(now);
                    self.core.dispatch(CoreCommand::PrevWorkspace);
                    Task::none()
                }
                TopBarMessage::NextWorkspace => {
                    let now = Instant::now();
                    if self
                        .last_ws_scroll
                        .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(110))
                    {
                        return Task::none();
                    }
                    self.last_ws_scroll = Some(now);
                    self.core.dispatch(CoreCommand::NextWorkspace);
                    Task::none()
                }
                TopBarMessage::ToggleOverview => {
                    self.core.dispatch(CoreCommand::ToggleOverview);
                    Task::none()
                }
                TopBarMessage::FocusWindow(id) => {
                    self.core.dispatch(CoreCommand::FocusWindow(id));
                    Task::none()
                }
                TopBarMessage::ToggleScratchpad(name) => {
                    self.core.dispatch(CoreCommand::ToggleScratchpad(name));
                    Task::none()
                }
                TopBarMessage::MediaTogglePlay => {
                    self.core.dispatch(CoreCommand::MediaTogglePlay);
                    Task::none()
                }
                TopBarMessage::MediaHover(h) => {
                    self.media_hovered = h;
                    Task::none()
                }
                TopBarMessage::NextKeyboardLayout => {
                    self.core.dispatch(CoreCommand::NextKeyboardLayout);
                    Task::none()
                }
                TopBarMessage::TrayActivate {
                    service,
                    object_path,
                } => {
                    self.tooltip.hide(true);
                    self.core.dispatch(CoreCommand::TrayActivate {
                        service,
                        object_path,
                    });
                    Task::none()
                }
                TopBarMessage::TrayMenu { service, menu_path } => {
                    self.tooltip.hide(true);
                    self.core
                        .dispatch(CoreCommand::TrayFetchMenu { service, menu_path });
                    Task::none()
                }
                TopBarMessage::PillHover(pill) => {
                    self.topbar_anim.set_hovered_pill(pill);
                    Task::none()
                }
                TopBarMessage::TrayEnter {
                    key,
                    label,
                    anchor_x,
                    output_key,
                } => {
                    self.topbar_anim.set_hovered_tray(Some(key));
                    let bottom_bar = self.core.side_by_side || self.cfg.bar.position == "bottom";
                    self.tooltip.show(label, anchor_x, bottom_bar, output_key);
                    Task::none()
                }
                TopBarMessage::TrayExit(key) => {
                    // Only clear if this exiting icon is still the active hovered tray icon
                    // (prevents right-to-left Enter(B)+Exit(A) order from killing B's tooltip).
                    if self.topbar_anim.hovered_tray.as_deref() == Some(key.as_str()) {
                        self.topbar_anim.set_hovered_tray(None);
                        self.tooltip.hide(false);
                    }
                    Task::none()
                }
            },

            Message::Toast(tmsg) => match tmsg {
                ToastMessage::Dismiss(id) => {
                    self.toasts.dismiss(id);
                    self.core.dispatch(CoreCommand::DismissNotification(id));
                    Task::none()
                }
                ToastMessage::InvokeAction { id, action_key } => {
                    self.toasts.dismiss(id);
                    self.core
                        .dispatch(CoreCommand::InvokeNotificationAction { id, action_key });
                    Task::none()
                }
                ToastMessage::HoverChanged { id, hovered } => {
                    self.toasts.set_hovered(id, hovered);
                    Task::none()
                }
            },

            Message::Quit => {
                info!("shell: shutting down cleanly");
                std::process::exit(0);
            }
        }
    }

    fn handle_ipc(&mut self, cmd: String) -> Task<Message> {
        info!("shell: IPC command '{cmd}'");
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        match parts.as_slice() {
            ["quit"] => self.update(Message::Quit),
            ["lock"] => {
                self.core.dispatch(CoreCommand::SessionLock);
                Task::none()
            }
            ["close"] => {
                self.active_shade = None;
                Task::none()
            }
            ["test-notification"] => {
                self.core.dispatch(CoreCommand::SendTestNotification);
                Task::none()
            }
            ["toggle", target] => {
                self.update(Message::TopBar(TopBarMessage::ToggleShade(
                    (*target).to_string(),
                )))
            }
            ["dark"] => {
                self.core.dispatch(CoreCommand::ToggleDarkMode);
                Task::none()
            }
            _ => Task::none(),
        }
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Message> {
        let ui_theme = &self.ui_theme;

        if self.osd.surface_id == Some(id) {
            return self.osd.view(ui_theme);
        }
        if self.toasts.surface_id == Some(id) {
            return self.toasts.view(ui_theme).map(Message::Toast);
        }
        if self.tooltip.surface_id == Some(id) {
            return self.tooltip.view(ui_theme, self.motion_scale());
        }

        // Check per-output surfaces
        for (&key, out) in &self.outputs {
            if out.wallpaper_id == Some(id) {
                return self.wallpaper.view(ui_theme.colors.surface);
            }
            if out.topbar_id == id {
                return self.view_topbar(Some(key), &out.name, ui_theme);
            }
        }

        if self.fallback_topbar_id == Some(id) {
            return self.view_topbar(None, "", ui_theme);
        }

        container(iced::widget::Space::new()).into()
    }

    fn view_topbar<'a>(
        &'a self,
        output_key: Option<u32>,
        output_name: &'a str,
        ui_theme: &'a ExpdTheme,
    ) -> Element<'a, Message> {
        let ctx = TopBarContext {
            output_key,
            output_name,
            cfg: &self.cfg,
            theme: ui_theme,
            compositor: &self.compositor,
            audio: &self.audio,
            spectrum: &self.spectrum,
            media: &self.media,
            network: &self.network,
            bluetooth: &self.bluetooth,
            battery: &self.battery,
            tray: &self.tray,
            notif_count: self.notif_count,
            dnd: self.dnd,
            memory: self.memory,
            apps: &self.apps,
            icon_cache: &self.icon_cache,
            active_shade: self.active_shade.as_deref(),
            media_hovered: self.media_hovered,
            anim: &self.topbar_anim,
            now_local: self.now_local,
            is_bottom_bar: self.core.side_by_side || self.cfg.bar.position == "bottom",
        };
        topbar::view(&ctx).map(Message::TopBar)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let c = &self.core;
        let mut subs = vec![
            PlatformSurface::listen_outputs().map(Message::OutputEvent),
            Subscription::run_with(CoreSub(0, Arc::clone(c)), config_stream),
            Subscription::run_with(CoreSub(1, Arc::clone(c)), palette_stream),
            Subscription::run_with(CoreSub(2, Arc::clone(c)), compositor_stream),
            Subscription::run_with(CoreSub(3, Arc::clone(c)), audio_stream),
            Subscription::run_with(CoreSub(4, Arc::clone(c)), spectrum_stream),
            Subscription::run_with(CoreSub(5, Arc::clone(c)), backlight_stream),
            Subscription::run_with(CoreSub(6, Arc::clone(c)), media_stream),
            Subscription::run_with(CoreSub(7, Arc::clone(c)), network_stream),
            Subscription::run_with(CoreSub(8, Arc::clone(c)), bluetooth_stream),
            Subscription::run_with(CoreSub(9, Arc::clone(c)), battery_stream),
            Subscription::run_with(CoreSub(10, Arc::clone(c)), wallpaper_stream),
            Subscription::run_with(CoreSub(11, Arc::clone(c)), notifications_stream),
            Subscription::run_with(CoreSub(12, Arc::clone(c)), dnd_stream),
            Subscription::run_with(CoreSub(13, Arc::clone(c)), tray_stream),
            Subscription::run_with(CoreSub(14, Arc::clone(c)), apps_stream),
            Subscription::run_with(CoreSub(15, Arc::clone(c)), memory_stream),
            Subscription::run_with(CoreSub(16, Arc::clone(c)), signal_stream),
            Subscription::run_with(self.cfg.bar.clock_show_seconds, clock_stream),
            window::open_events().map(Message::WindowOpened),
        ];

        // Wake overlay timer ONLY while an OSD, toast, or tooltip deadline is pending.
        if self.osd.hide_deadline().is_some()
            || self.toasts.next_deadline().is_some()
            || self.tooltip.has_pending_timer()
        {
            subs.push(iced::time::every(Duration::from_millis(50)).map(|_| Message::OverlayTimerTick));
        }

        // Frame driver ONLY while springs, theme morph, or animated wallpaper are active (0% idle CPU!).
        // Using an 8ms timer avoids the `window::frames()` registration race on Wayland layer surfaces
        // where the first redraw fires before the subscription attaches and animations stall.
        if self.has_active_animations() {
            subs.push(iced::time::every(Duration::from_millis(8)).map(Message::FrameTick));
        }

        Subscription::batch(subs)
    }
}

fn open_topbar_task(
    id: window::Id,
    output: OutputTarget,
    cfg: &ShellConfig,
    side_by_side: bool,
) -> Task<Message> {
    let bottom = cfg.bar.position == "bottom" || side_by_side;
    let floating = cfg.bar.bg_style == "floating";
    let h = cfg.bar.height.clamp(26, 64) + if floating { 8 } else { 0 };
    PlatformSurface::open_layer(LayerSurfaceSpec {
        id,
        namespace: "expd-topbar".into(),
        layer: SurfaceLayer::Top,
        output,
        anchors: EdgeAnchors {
            top: !bottom,
            bottom,
            left: true,
            right: true,
        },
        size: Some((None, Some(h))),
        exclusive_zone: if side_by_side { 0 } else { h as i32 },
        margins: SurfaceMargins {
            bottom: if side_by_side { 8 } else { 0 },
            ..Default::default()
        },
        keyboard: KeyboardFocus::None,
        input_zones: None,
    })
}

fn open_wallpaper_task(id: window::Id, output: OutputTarget) -> Task<Message> {
    PlatformSurface::open_layer(LayerSurfaceSpec {
        id,
        namespace: "expd-wallpaper".into(),
        layer: SurfaceLayer::Background,
        output,
        anchors: EdgeAnchors {
            top: true,
            bottom: true,
            left: true,
            right: true,
        },
        size: None,
        exclusive_zone: -1,
        margins: SurfaceMargins::default(),
        keyboard: KeyboardFocus::None,
        input_zones: Some(Vec::new()),
    })
}

fn rand_local_id() -> u32 {
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(900_000);
    SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

// ───────────────────── CoreRuntime -> iced::Subscription bridges ─────────────────────

struct CoreSub(u8, Arc<CoreRuntime>);

impl std::hash::Hash for CoreSub {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

macro_rules! watch_stream {
    ($fn_name:ident, $field:ident, $msg:path) => {
        fn $fn_name(sub: &CoreSub) -> impl iced::futures::Stream<Item = Message> + use<> {
            let rx = sub.1.snapshots.$field.clone();
            iced::futures::stream::unfold(rx, |mut rx| async move {
                rx.changed().await.ok()?;
                let val = rx.borrow_and_update().clone();
                Some(($msg(val), rx))
            })
        }
    };
}

watch_stream!(config_stream, config, Message::ConfigUpdated);
watch_stream!(palette_stream, palette, Message::PaletteUpdated);
watch_stream!(compositor_stream, compositor, Message::CompositorUpdated);
watch_stream!(audio_stream, audio, Message::AudioUpdated);
watch_stream!(spectrum_stream, spectrum, Message::SpectrumUpdated);
watch_stream!(backlight_stream, backlight, Message::BacklightUpdated);
watch_stream!(media_stream, mpris, Message::MediaUpdated);
watch_stream!(network_stream, network, Message::NetworkUpdated);
watch_stream!(bluetooth_stream, bluetooth, Message::BluetoothUpdated);
watch_stream!(battery_stream, battery, Message::BatteryUpdated);
watch_stream!(wallpaper_stream, wallpaper, Message::WallpaperUpdated);
watch_stream!(notifications_stream, notifications, Message::NotificationsUpdated);
watch_stream!(dnd_stream, dnd, Message::DndUpdated);
watch_stream!(tray_stream, tray, Message::TrayUpdated);
watch_stream!(apps_stream, apps, Message::AppsUpdated);
watch_stream!(memory_stream, memory, Message::MemoryUpdated);

fn signal_stream(sub: &CoreSub) -> impl iced::futures::Stream<Item = Message> + use<> {
    let rx = sub.1.subscribe_signals();
    iced::futures::stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(sig) => return Some((Message::CoreSignal(sig), rx)),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    })
}

/// Minute-aligned `:00` clock subscription (switches to 1s only when `show_seconds == true`).
fn clock_stream(show_seconds: &bool) -> impl iced::futures::Stream<Item = Message> + use<> {
    let secs_mode = *show_seconds;
    iced::futures::stream::unfold(secs_mode, |secs_mode| async move {
        let now = chrono::Local::now();
        let wait = if secs_mode {
            let ms = 1000u64.saturating_sub(now.timestamp_subsec_millis() as u64).max(50);
            Duration::from_millis(ms)
        } else {
            let sec = chrono::Timelike::second(&now) as u64;
            let rem = (60u64.saturating_sub(sec)).max(1);
            Duration::from_secs(rem)
        };
        tokio::time::sleep(wait).await;
        Some((Message::ClockTick, secs_mode))
    })
}

pub fn run_daemon(side_by_side: bool) -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let core = CoreRuntime::start(rt.handle().clone(), side_by_side);
    let init_cfg = core.config_snapshot();
    let sans_family = expd_ui::theme::intern_font_family(&init_cfg.appearance.font_sans, "Poppins");
    let default_font = expd_ui::theme::font_with_weight(sans_family, iced::font::Weight::Normal);

    iced::daemon(
        move || ShellApp::boot(Arc::clone(&core)),
        ShellApp::update,
        ShellApp::view,
    )
    .antialiasing(true)
    .default_font(default_font)
    .title(ShellApp::title)
    .theme(ShellApp::theme)
    .style(ShellApp::style)
    .subscription(ShellApp::subscription)
    .run()?;

    drop(rt);
    Ok(())
}
