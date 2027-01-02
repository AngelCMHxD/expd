//! `pop-os/iced` multi-surface daemon orchestrating all Phase 2 surfaces:
//! - Per-output `WallpaperLayer` (`Layer::Background`, unified WGSL dual-slot shader)
//! - Per-output `TopBar` (`Layer::Top`, all 8 modules)
//! - Lazy `OsdPopup` (`Layer::Overlay`, bottom-center, click-through)
//! - Lazy `NotificationToasts` (`Layer::Overlay`, top-right, hover-paused)
//! - Lazy `ShellToolTip` (`Layer::Overlay`, click-through)

use crate::platform::{
    EdgeAnchors, InputRect, KeyboardFocus, LayerSurfaceSpec, OutputTarget, PlatformOutputEvent,
    PlatformSurface, SurfaceLayer, SurfaceMargins,
};
use crate::views::bottom::launcher::{
    LauncherMessage, LauncherRowKind, launcher_list_scroll_id, launcher_scroll_id,
    launcher_search_id, launcher_search_scroll_id,
};
use crate::views::bottom::session::{SessionAction, SessionOverlayMessage};
use crate::views::bottom::wallpaper_picker::{
    WallpaperPickerMessage, decode_thumbnail_blocking,
};
use crate::views::bottom::{
    self, BottomShadeContext, BottomShadeKind, BottomShadeMessage, BottomShadeState,
    BottomShadeSurfaceAction,
};
use crate::views::capture::{
    CaptureEffect, CaptureMessage, CaptureMode, CaptureOutputSlot, CaptureState,
    CapturedDesktopData, RecordingPillAction, RecordingPillMessage, RecordingPillState,
};
use crate::views::clipboard::{
    self, ClipboardMessage, ClipboardPopupState, ClipboardSurfaceAction, clipboard_search_id,
};
use crate::views::context_menu::{
    ContextMenuItem, ContextMenuKind, ContextMenuMessage, ContextMenuRequest, ContextMenuState,
    ContextMenuSurfaceAction, ContextMenuTrigger,
};
use crate::views::dock::{
    self, DOCK_ALWAYS_SURFACE_H, DOCK_POPUP_SURFACE_H, DockContext, DockInstanceState,
    DockMessage, DockSharedState, target_pill_width,
};
use crate::views::emoji::{
    self, EmojiMessage, EmojiPopupState, EmojiSurfaceAction, emoji_scroll_id, emoji_search_id,
};
use crate::views::osd::{OsdPayload, OsdState};
use crate::views::shades::calendar::CalendarShadeMessage;
use crate::views::shades::keyboard::KeyboardShadeMessage;
use crate::views::shades::media::{MediaShadeMessage, match_player_stream};
use crate::views::shades::notifications::{NotificationsShadeMessage, notif_scroll_id};
use crate::views::shades::quick_settings::{QsMessage, QsPage};
use crate::views::shades::{
    self, ShadeKind, ShadeMessage, ShadeSurfaceAction, TopShadeContext, TopShadeState,
};
use crate::views::toasts::{
    TOAST_SURFACE_H, TOAST_SURFACE_W, ToastMessage, ToastsState,
};
use crate::views::tooltip::{TooltipState, TooltipSurfaceAction};
use crate::views::topbar::{self, TopBarAnimState, TopBarContext, TopBarMessage};
use crate::views::wallpaper::{DecodedWallpaper, WallpaperController, decode_wallpaper_blocking};
use expd_core::audio::AudioState;
use expd_core::audio_viz::BAND_COUNT;
use expd_core::backlight::BacklightState;
use expd_core::bluetooth::BluetoothState;
use expd_core::calendar::CalendarState;
use expd_core::capture_image::{FrozenFrame, OutputCaptureInput, RectI32};
use expd_core::clipboard::ClipboardEntryView;
use expd_core::config::ShellConfig;
use expd_core::desktop::AppCatalog;
use expd_core::mpris::MediaState;
use expd_core::network::NetworkState;
use expd_core::notifications::NotificationEntry;
use expd_core::power_profiles::PowerProfileState;
use expd_core::runtime::{CoreCommand, CoreRuntime, CoreSignal, MemoryStats, RecordingState};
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
    GifFrameTick(Instant),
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
    PowerUpdated(PowerProfileState),
    BatteryUpdated(BatteryState),
    WallpaperUpdated(WallpaperState),
    WallpaperDecoded(String, Option<Arc<DecodedWallpaper>>),
    NotificationsUpdated(Vec<NotificationEntry>),
    DndUpdated(bool),
    TrayUpdated(Vec<TrayItem>),
    CalendarUpdated(CalendarState),
    AppsUpdated(Arc<AppCatalog>),
    ClipboardUpdated(Arc<Vec<ClipboardEntryView>>),
    RecordingUpdated(RecordingState),
    MemoryUpdated(MemoryStats),
    CoreSignal(CoreSignal),

    // View messages
    TopBar(TopBarMessage),
    Dock(DockMessage),
    Shade(ShadeMessage),
    BottomShade(BottomShadeMessage),
    WallpaperThumbDecoded(String, Option<iced::widget::image::Handle>),
    ClipboardPopup(ClipboardMessage),
    EmojiPopup(EmojiMessage),
    ContextMenu(ContextMenuMessage),
    Capture(CaptureMessage),
    CaptureFreezeReady(Result<CapturedDesktopData, String>),
    CaptureSaved {
        saved_path: Option<String>,
        copied: bool,
        png_bytes: Option<Vec<u8>>,
        err: Option<String>,
    },
    RecordingPill(RecordingPillMessage),
    Toast(ToastMessage),
    ModifiersChanged(iced::keyboard::Modifiers),
    KeyPressed {
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
        text: Option<String>,
        captured: bool,
    },
    EscapePressed,
    Quit,
}

#[derive(Debug, Clone)]
struct OutputSurfaces {
    name: String,
    logical_pos: (i32, i32),
    logical_size: (u32, u32),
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
    power: PowerProfileState,
    battery: BatteryState,
    wallpaper_state: WallpaperState,
    notifications: Vec<NotificationEntry>,
    dnd: bool,
    tray: Vec<TrayItem>,
    calendar: CalendarState,
    apps: Arc<AppCatalog>,
    clipboard_entries: Arc<Vec<ClipboardEntryView>>,
    memory: MemoryStats,
    now_local: chrono::DateTime<chrono::Local>,

    // Multi-monitor & lazy overlay surfaces
    fallback_topbar_id: Option<window::Id>,
    outputs: HashMap<u32, OutputSurfaces>,
    dock_shared: DockSharedState,
    docks: HashMap<Option<u32>, DockInstanceState>,
    dock_mounted_mode: String,
    dock_mounted_all_monitors: bool,
    wallpaper: WallpaperController,
    osd: OsdState,
    toasts: ToastsState,
    tooltip: TooltipState,
    tooltip_margin_override: Option<i32>,
    shade: TopShadeState,
    bottom_shade: BottomShadeState,
    clipboard_popup: ClipboardPopupState,
    emoji_popup: EmojiPopupState,
    context_menu: ContextMenuState,
    capture: CaptureState,
    recording_pill: RecordingPillState,
    context_menu_bottom_margin: Option<i32>,
    pending_tray_menu: Option<(String, String, f32, Option<u32>)>,

    // Transient UI state
    topbar_anim: TopBarAnimState,
    media_hovered: bool,
    media_anchor_x: Option<f32>,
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
        let power = core.snapshots.power.borrow().clone();
        let battery = core.snapshots.battery.borrow().clone();
        let notifications = core.snapshots.notifications.borrow().clone();
        let dnd = *core.snapshots.dnd.borrow();
        let tray = core.snapshots.tray.borrow().clone();
        let calendar = core.snapshots.calendar.borrow().clone();
        let apps = core.snapshots.apps.borrow().clone();
        let clipboard_entries = core.snapshots.clipboard.borrow().clone();
        let memory = *core.snapshots.memory.borrow();

        let mut dock_shared = DockSharedState::default();
        dock_shared.sync_from_compositor(&cfg, &compositor);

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

        let mut docks: HashMap<Option<u32>, DockInstanceState> = HashMap::new();
        let dock_mounted_mode = cfg.dock.mode.clone();
        let dock_mounted_all_monitors = cfg.dock.all_monitors;
        if cfg.dock.mode != "off" {
            let dock_id = window::Id::unique();
            let is_popup = cfg.dock.mode == "popup";
            let mut inst = DockInstanceState::new(dock_id, String::new(), (1920, 1080), is_popup);
            let pill_w = target_pill_width(
                cfg.dock.pinned_apps.len(),
                dock_shared.unpinned_order.len(),
                1920.0,
            );
            inst.sync_state(&cfg, &compositor, false, false, pill_w, Instant::now());
            let zone = inst.compute_input_zone(&cfg, core.side_by_side, pill_w);
            let _ = inst.take_input_zone_update(&cfg, core.side_by_side, pill_w);
            tasks.push(open_dock_task(
                dock_id,
                OutputTarget::Active,
                &cfg,
                core.side_by_side,
                inst.suppressed,
                Some(zone),
            ));
            docks.insert(None, inst);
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
            backlight_seen: backlight.available,
            backlight,
            media,
            network,
            bluetooth,
            power,
            battery,
            wallpaper_state,
            notifications,
            dnd,
            tray,
            calendar,
            apps,
            clipboard_entries,
            memory,
            now_local: chrono::Local::now(),
            fallback_topbar_id: Some(bar_id),
            outputs: HashMap::new(),
            dock_shared,
            docks,
            dock_mounted_mode,
            dock_mounted_all_monitors,
            wallpaper: wp_ctrl,
            osd: OsdState::default(),
            toasts: ToastsState::default(),
            tooltip: TooltipState::default(),
            tooltip_margin_override: None,
            shade: TopShadeState::default(),
            bottom_shade: BottomShadeState::default(),
            clipboard_popup: ClipboardPopupState::default(),
            emoji_popup: EmojiPopupState::default(),
            context_menu: ContextMenuState::default(),
            capture: CaptureState::default(),
            recording_pill: RecordingPillState::default(),
            context_menu_bottom_margin: None,
            pending_tray_menu: None,
            topbar_anim,
            media_hovered: false,
            media_anchor_x: None,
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
            || self.shade.is_animating(self.media.is_playing)
            || self.bottom_shade.is_animating()
            || self.clipboard_popup.is_animating()
            || self.emoji_popup.is_animating()
            || self.context_menu.is_animating()
            || self.capture.is_animating()
            || self.recording_pill.is_animating()
            || self.docks.values().any(DockInstanceState::is_animating)
            || (!self.core.side_by_side && self.wallpaper.is_transitioning())
    }

    fn apply_shade_action(&mut self, action: ShadeSurfaceAction) -> Task<Message> {
        match action {
            ShadeSurfaceAction::None => Task::none(),
            ShadeSurfaceAction::Close(id) => PlatformSurface::close_layer(id),
            ShadeSurfaceAction::UpdateKeyboard { id, exclusive } => {
                PlatformSurface::set_keyboard_focus(
                    id,
                    if exclusive {
                        KeyboardFocus::Exclusive
                    } else {
                        KeyboardFocus::OnDemand
                    },
                )
            }
            ShadeSurfaceAction::Open {
                output_key,
                exclusive_keyboard,
            } => {
                let id = window::Id::unique();
                self.shade.surface_id = Some(id);
                let bottom_bar = self.core.side_by_side || self.cfg.bar.position == "bottom";
                let floating = self.cfg.bar.bg_style == "floating";
                let bar_h = self.cfg.bar.height.clamp(26, 64) as i32 + if floating { 8 } else { 0 };
                let sbs_extra = if self.core.side_by_side { 8 } else { 0 };
                let output = output_key
                    .and_then(|k| self.outputs.get(&k))
                    .map(|o| OutputTarget::Output(o.handle.clone()))
                    .unwrap_or(OutputTarget::Active);
                PlatformSurface::open_layer(LayerSurfaceSpec {
                    id,
                    namespace: "expd-shade".into(),
                    layer: SurfaceLayer::Overlay,
                    output,
                    anchors: EdgeAnchors {
                        top: true,
                        bottom: true,
                        left: true,
                        right: true,
                    },
                    size: None,
                    exclusive_zone: -1,
                    margins: SurfaceMargins {
                        top: if bottom_bar { 0 } else { bar_h },
                        right: 0,
                        bottom: if bottom_bar { bar_h + sbs_extra } else { 0 },
                        left: 0,
                    },
                    keyboard: if exclusive_keyboard {
                        KeyboardFocus::Exclusive
                    } else {
                        KeyboardFocus::OnDemand
                    },
                    input_zones: None,
                })
            }
        }
    }

    fn stop_bt_discovery_if_needed(&self) {
        if self.bluetooth.discovering {
            self.core.dispatch(CoreCommand::SetBluetoothDiscovery(false));
        }
    }

    fn close_shade(&mut self) -> Task<Message> {
        if self.shade.active == Some(ShadeKind::QuickSettings)
            && self.shade.qs.page == QsPage::Bluetooth
        {
            self.stop_bt_discovery_if_needed();
        }
        let act = self.shade.close();
        self.apply_shade_action(act)
    }

    fn open_or_toggle_shade(
        &mut self,
        kind: ShadeKind,
        qs_page: Option<QsPage>,
        anchor_x: Option<f32>,
        output_key: Option<u32>,
        force_open: bool,
    ) -> Task<Message> {
        // Stop Bluetooth discovery when leaving BT page
        if self.shade.active == Some(ShadeKind::QuickSettings)
            && self.shade.qs.page == QsPage::Bluetooth
            && (kind != ShadeKind::QuickSettings || qs_page != Some(QsPage::Bluetooth))
        {
            self.stop_bt_discovery_if_needed();
        }
        // Dismiss tooltip, context menu, bottom shade, clipboard, and emoji popups
        self.tooltip.hide(true);
        let mut extra_tasks = Vec::new();
        if self.context_menu.is_open() {
            let act = self.context_menu.close();
            extra_tasks.push(self.apply_context_menu_action(act));
        }
        if self.bottom_shade.is_open() {
            extra_tasks.push(self.close_bottom_shade());
        }
        if self.clipboard_popup.is_open() {
            let act = self.clipboard_popup.close();
            extra_tasks.push(self.apply_clipboard_action(act));
        }
        if self.emoji_popup.is_open() {
            let act = self.emoji_popup.close();
            extra_tasks.push(self.apply_emoji_action(act));
        }
        let prev_active = self.shade.active;
        let act = if force_open {
            self.shade.open(
                kind,
                qs_page,
                anchor_x,
                output_key,
                &self.cfg,
                &self.notifications,
            )
        } else {
            self.shade.toggle(
                kind,
                qs_page,
                anchor_x,
                output_key,
                &self.cfg,
                &self.notifications,
            )
        };
        if self.shade.active == Some(ShadeKind::Calendar) && prev_active != Some(ShadeKind::Calendar)
        {
            self.core.dispatch(CoreCommand::CalendarRefresh);
        }
        if self.shade.active == Some(ShadeKind::Media) && prev_active != Some(ShadeKind::Media) {
            self.shade.media.sync_from_media(&self.media, true);
        }
        extra_tasks.push(self.apply_shade_action(act));
        Task::batch(extra_tasks)
    }

    fn apply_bottom_shade_action(&mut self, action: BottomShadeSurfaceAction) -> Task<Message> {
        match action {
            BottomShadeSurfaceAction::None => Task::none(),
            BottomShadeSurfaceAction::Close(id) => PlatformSurface::close_layer(id),
            BottomShadeSurfaceAction::Open { output_key } => {
                let id = window::Id::unique();
                self.bottom_shade.surface_id = Some(id);
                let dock_mode = self.cfg.dock.mode.as_str();
                let base_bottom = match dock_mode {
                    "off" => 0,
                    "popup" => DOCK_POPUP_SURFACE_H as i32,
                    _ => DOCK_ALWAYS_SURFACE_H as i32,
                };
                let margin_bottom = if self.core.side_by_side {
                    base_bottom.max(34)
                } else {
                    base_bottom
                };
                let margin_top = if self.core.side_by_side { 0 } else { 34 };
                let output = output_key
                    .and_then(|k| self.outputs.get(&k))
                    .map(|o| OutputTarget::Output(o.handle.clone()))
                    .unwrap_or(OutputTarget::Active);
                PlatformSurface::open_layer(LayerSurfaceSpec {
                    id,
                    namespace: "expd-launcher".into(),
                    layer: SurfaceLayer::Overlay,
                    output,
                    anchors: EdgeAnchors {
                        top: true,
                        bottom: true,
                        left: true,
                        right: true,
                    },
                    size: None,
                    exclusive_zone: -1,
                    margins: SurfaceMargins {
                        top: margin_top,
                        right: 0,
                        bottom: margin_bottom,
                        left: 0,
                    },
                    keyboard: KeyboardFocus::Exclusive,
                    input_zones: None,
                })
            }
        }
    }

    fn close_bottom_shade(&mut self) -> Task<Message> {
        let act = self.bottom_shade.close();
        let close_task = self.apply_bottom_shade_action(act);
        let dock_task = self.sync_all_docks(Instant::now());
        Task::batch([close_task, dock_task])
    }

    fn open_or_toggle_bottom_shade(
        &mut self,
        kind: BottomShadeKind,
        output_key: Option<u32>,
        force_open: bool,
    ) -> Task<Message> {
        self.tooltip.hide(true);
        let mut tasks = Vec::new();
        if self.shade.is_open() {
            tasks.push(self.close_shade());
        }
        if self.context_menu.is_open() {
            let act = self.context_menu.close();
            tasks.push(self.apply_context_menu_action(act));
        }
        if self.clipboard_popup.is_open() {
            let act = self.clipboard_popup.close();
            tasks.push(self.apply_clipboard_action(act));
        }
        if self.emoji_popup.is_open() {
            let act = self.emoji_popup.close();
            tasks.push(self.apply_emoji_action(act));
        }

        let target_out = output_key.or_else(|| self.focused_output_key());
        let act = if force_open {
            self.bottom_shade
                .open(kind, target_out, &self.apps, &self.cfg)
        } else {
            self.bottom_shade
                .toggle(kind, target_out, &self.apps, &self.cfg)
        };
        tasks.push(self.apply_bottom_shade_action(act));
        tasks.push(self.sync_all_docks(Instant::now()));

        if self.bottom_shade.active == Some(BottomShadeKind::Launcher) {
            tasks.push(iced::widget::operation::focus(launcher_search_id()));
        } else if self.bottom_shade.active == Some(BottomShadeKind::Wallpapers) {
            self.core.dispatch(CoreCommand::WallpaperRefresh);
            tasks.push(self.queue_wallpaper_thumb_batch());
        }
        Task::batch(tasks)
    }

    fn queue_wallpaper_thumb_batch(&mut self) -> Task<Message> {
        const MAX_IN_FLIGHT: usize = 2;
        if self.bottom_shade.active != Some(BottomShadeKind::Wallpapers)
            || self.bottom_shade.is_animating()
        {
            return Task::none();
        }
        let next = self
            .bottom_shade
            .wallpapers
            .next_paths_to_decode(&self.wallpaper_state.wallpapers, MAX_IN_FLIGHT);
        if next.is_empty() {
            return Task::none();
        }
        let tasks: Vec<Task<Message>> = next
            .into_iter()
            .map(|p| {
                Task::perform(
                    async move {
                        let p2 = p.clone();
                        let h = tokio::task::spawn_blocking(move || decode_thumbnail_blocking(&p2))
                            .await
                            .ok()
                            .flatten();
                        (p, h)
                    },
                    |(p, h)| Message::WallpaperThumbDecoded(p, h),
                )
            })
            .collect();
        Task::batch(tasks)
    }

    fn apply_clipboard_action(&mut self, action: ClipboardSurfaceAction) -> Task<Message> {
        match action {
            ClipboardSurfaceAction::None => Task::none(),
            ClipboardSurfaceAction::Close(id) => PlatformSurface::close_layer(id),
            ClipboardSurfaceAction::Open => {
                let id = window::Id::unique();
                self.clipboard_popup.surface_id = Some(id);
                let output = self
                    .focused_output_key()
                    .and_then(|k| self.outputs.get(&k))
                    .map(|o| OutputTarget::Output(o.handle.clone()))
                    .unwrap_or(OutputTarget::Active);
                PlatformSurface::open_layer(LayerSurfaceSpec {
                    id,
                    namespace: "expd-clipboard".into(),
                    layer: SurfaceLayer::Overlay,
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
                    keyboard: KeyboardFocus::Exclusive,
                    input_zones: None,
                })
            }
        }
    }

    fn toggle_clipboard_popup(&mut self) -> Task<Message> {
        self.tooltip.hide(true);
        let mut tasks = Vec::new();
        if !self.clipboard_popup.is_open() {
            if self.shade.is_open() {
                tasks.push(self.close_shade());
            }
            if self.bottom_shade.is_open() {
                tasks.push(self.close_bottom_shade());
            }
            if self.emoji_popup.is_open() {
                let act = self.emoji_popup.close();
                tasks.push(self.apply_emoji_action(act));
            }
            if self.context_menu.is_open() {
                let act = self.context_menu.close();
                tasks.push(self.apply_context_menu_action(act));
            }
        }
        let act = self.clipboard_popup.toggle();
        tasks.push(self.apply_clipboard_action(act));
        if self.clipboard_popup.is_open() {
            tasks.push(iced::widget::operation::focus(clipboard_search_id()));
        }
        Task::batch(tasks)
    }

    fn apply_emoji_action(&mut self, action: EmojiSurfaceAction) -> Task<Message> {
        match action {
            EmojiSurfaceAction::None => Task::none(),
            EmojiSurfaceAction::Close(id) => PlatformSurface::close_layer(id),
            EmojiSurfaceAction::SetKeyboard { id, exclusive } => {
                let focus_task = PlatformSurface::set_keyboard_focus(
                    id,
                    if exclusive {
                        KeyboardFocus::Exclusive
                    } else {
                        KeyboardFocus::None
                    },
                );
                if exclusive {
                    Task::batch([focus_task, iced::widget::operation::focus(emoji_search_id())])
                } else {
                    focus_task
                }
            }
            EmojiSurfaceAction::Open => {
                let id = window::Id::unique();
                self.emoji_popup.surface_id = Some(id);
                let output = self
                    .focused_output_key()
                    .and_then(|k| self.outputs.get(&k))
                    .map(|o| OutputTarget::Output(o.handle.clone()))
                    .unwrap_or(OutputTarget::Active);
                PlatformSurface::open_layer(LayerSurfaceSpec {
                    id,
                    namespace: "expd-emoji".into(),
                    layer: SurfaceLayer::Overlay,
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
                    keyboard: KeyboardFocus::Exclusive,
                    input_zones: None,
                })
            }
        }
    }

    fn toggle_emoji_popup(&mut self) -> Task<Message> {
        self.tooltip.hide(true);
        let mut tasks = Vec::new();
        if !self.emoji_popup.is_open() {
            if self.shade.is_open() {
                tasks.push(self.close_shade());
            }
            if self.bottom_shade.is_open() {
                tasks.push(self.close_bottom_shade());
            }
            if self.clipboard_popup.is_open() {
                let act = self.clipboard_popup.close();
                tasks.push(self.apply_clipboard_action(act));
            }
            if self.context_menu.is_open() {
                let act = self.context_menu.close();
                tasks.push(self.apply_context_menu_action(act));
            }
        }
        let act = self.emoji_popup.toggle(&self.core.emoji);
        tasks.push(self.apply_emoji_action(act));
        if self.emoji_popup.is_open() {
            tasks.push(iced::widget::operation::focus(emoji_search_id()));
        }
        Task::batch(tasks)
    }

    fn open_capture(&mut self, mode: CaptureMode) -> Task<Message> {
        self.tooltip.hide(true);
        let mut tasks = Vec::new();
        let mut had_overlay = false;
        if self.shade.is_open() {
            had_overlay = true;
            tasks.push(self.close_shade());
        }
        if self.bottom_shade.is_open() {
            had_overlay = true;
            tasks.push(self.close_bottom_shade());
        }
        if self.clipboard_popup.is_open() {
            had_overlay = true;
            let act = self.clipboard_popup.close();
            tasks.push(self.apply_clipboard_action(act));
        }
        if self.emoji_popup.is_open() {
            had_overlay = true;
            let act = self.emoji_popup.close();
            tasks.push(self.apply_emoji_action(act));
        }
        if self.context_menu.is_open() {
            had_overlay = true;
            let act = self.context_menu.close();
            tasks.push(self.apply_context_menu_action(act));
        }
        if self.capture.is_open() {
            let eff = self.capture.finish_close();
            tasks.push(self.apply_capture_effect(eff));
        }

        // Enumerate monitors in deterministic order, picking primary (0,0) or focused output
        let focused_name = self.compositor.focused_output().to_string();
        let mut keys: Vec<u32> = self.outputs.keys().copied().collect();
        keys.sort_unstable();
        let primary_key = keys
            .iter()
            .copied()
            .find(|k| self.outputs.get(k).is_some_and(|o| o.logical_pos == (0, 0)))
            .or_else(|| {
                keys.iter()
                    .copied()
                    .find(|k| self.outputs.get(k).is_some_and(|o| o.name == focused_name))
            })
            .or_else(|| keys.first().copied());

        let slots: Vec<CaptureOutputSlot> = if keys.is_empty() {
            vec![CaptureOutputSlot {
                output_key: None,
                output_name: focused_name,
                surface_id: window::Id::unique(),
                virtual_x: 0.0,
                virtual_y: 0.0,
                width: 1920.0,
                height: 1080.0,
                is_primary: true,
                frozen_handle: None,
            }]
        } else {
            keys.into_iter()
                .filter_map(|k| {
                    let o = self.outputs.get(&k)?;
                    Some(CaptureOutputSlot {
                        output_key: Some(k),
                        output_name: o.name.clone(),
                        surface_id: window::Id::unique(),
                        virtual_x: o.logical_pos.0 as f32,
                        virtual_y: o.logical_pos.1 as f32,
                        width: o.logical_size.0.max(1) as f32,
                        height: o.logical_size.1.max(1) as f32,
                        is_primary: Some(k) == primary_key,
                        frozen_handle: None,
                    })
                })
                .collect()
        };

        let eff = self.capture.begin_session(mode, slots, &self.cfg);
        if mode == CaptureMode::Record {
            tasks.push(self.apply_capture_effect(eff));
            tasks.push(self.open_capture_surfaces());
        } else if had_overlay && matches!(eff, CaptureEffect::BeginFreezeNow) {
            // Give closing shades/launcher surfaces ~220ms to unmap cleanly before screencopy
            self.capture.freeze_in_flight = false;
            self.capture.pending_freeze_at =
                Some(Instant::now() + Duration::from_millis(220));
        } else {
            tasks.push(self.apply_capture_effect(eff));
        }
        Task::batch(tasks)
    }

    fn open_capture_surfaces(&mut self) -> Task<Message> {
        // Assign fresh surface IDs if retaking (old IDs were closed)
        let mut tasks = Vec::with_capacity(self.capture.outputs.len());
        for slot in &mut self.capture.outputs {
            let output = slot
                .output_key
                .and_then(|k| self.outputs.get(&k))
                .map(|o| OutputTarget::Output(o.handle.clone()))
                .unwrap_or(OutputTarget::Active);
            let kb = if slot.is_primary {
                KeyboardFocus::Exclusive
            } else {
                KeyboardFocus::OnDemand
            };
            tasks.push(PlatformSurface::open_layer(LayerSurfaceSpec {
                id: slot.surface_id,
                namespace: "expd-capture".into(),
                layer: SurfaceLayer::Overlay,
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
                keyboard: kb,
                input_zones: None,
            }));
        }
        Task::batch(tasks)
    }

    fn spawn_capture_freeze_task(&mut self) -> Task<Message> {
        // Refresh surface IDs for retake so new Wayland layer surfaces open cleanly
        for slot in &mut self.capture.outputs {
            slot.surface_id = window::Id::unique();
        }
        let specs: Vec<(String, RectI32)> = self
            .capture
            .outputs
            .iter()
            .map(|o| {
                (
                    o.output_name.clone(),
                    RectI32 {
                        x: o.virtual_x.round() as i32,
                        y: o.virtual_y.round() as i32,
                        width: o.width.round().max(1.0) as i32,
                        height: o.height.round().max(1.0) as i32,
                    },
                )
            })
            .collect();

        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let mut raw_captures: Vec<(String, RectI32, u32, u32, Vec<u8>)> =
                        Vec::with_capacity(specs.len());
                    for (name, placement) in specs {
                        let target = (!name.is_empty()).then_some(name.as_str());
                        match expd_core::screencopy::capture_output_rgba_ex(target, false) {
                            Ok((w, h, rgba)) => {
                                raw_captures.push((name, placement, w, h, rgba));
                            }
                            Err(err) => {
                                return Err(err.to_string());
                            }
                        }
                    }

                    // Build native-resolution virtual bounds scaled by each monitor's scale factor
                    let mut inputs_storage: Vec<(RectI32, u32, u32)> =
                        Vec::with_capacity(raw_captures.len());
                    for (_, placement, w, h, _) in &raw_captures {
                        // Use native pixel dimensions for single-monitor lossless capture,
                        // or composite in physical pixels across monitors
                        let sx = *w as f32 / placement.width.max(1) as f32;
                        let sy = *h as f32 / placement.height.max(1) as f32;
                        let nat_rect = RectI32 {
                            x: (placement.x as f32 * sx).round() as i32,
                            y: (placement.y as f32 * sy).round() as i32,
                            width: *w as i32,
                            height: *h as i32,
                        };
                        inputs_storage.push((nat_rect, *w, *h));
                    }

                    let mut logical_bounds = RectI32::default();
                    for (_, placement, _, _, _) in &raw_captures {
                        logical_bounds = logical_bounds.union(*placement);
                    }

                    let comp_inputs: Vec<OutputCaptureInput<'_>> = raw_captures
                        .iter()
                        .zip(inputs_storage.iter())
                        .map(|((_, _, _, _, rgba), (nat_rect, w, h))| OutputCaptureInput {
                            placement: *nat_rect,
                            src_width: *w,
                            src_height: *h,
                            rgba: rgba.as_slice(),
                        })
                        .collect();

                    let frozen = FrozenFrame::composite(&comp_inputs)
                        .ok_or_else(|| "empty screencopy composite".to_string())?;

                    let per_output: Vec<(String, iced::widget::image::Handle)> = raw_captures
                        .into_iter()
                        .map(|(name, _, w, h, rgba)| {
                            (name, iced::widget::image::Handle::from_rgba(w, h, rgba))
                        })
                        .collect();

                    Ok(CapturedDesktopData {
                        virtual_bounds: logical_bounds,
                        frozen: Arc::new(frozen),
                        per_output,
                    })
                })
                .await
                .unwrap_or_else(|e| Err(format!("capture task join error: {e}")))
            },
            Message::CaptureFreezeReady,
        )
    }

    fn apply_capture_effect(&mut self, eff: CaptureEffect) -> Task<Message> {
        match eff {
            CaptureEffect::None => Task::none(),
            CaptureEffect::CloseSurfaces(ids) => Task::batch(
                ids.into_iter()
                    .map(PlatformSurface::close_layer),
            ),
            CaptureEffect::BeginFreezeNow => self.spawn_capture_freeze_task(),
            CaptureEffect::FocusInput(id) => iced::widget::operation::focus(id),
            CaptureEffect::CommitScreenshot { save, copy } => {
                self.commit_capture_screenshot(save, copy)
            }
            CaptureEffect::CommitRecord => {
                let (region, output, local_x, local_y, width, height) =
                    self.capture.record_region_spec();
                let close_eff = self.capture.finish_close();
                let close_task = self.apply_capture_effect(close_eff);
                self.core.dispatch(CoreCommand::StartRecording {
                    region,
                    output: Some(output),
                    dir: Some(self.cfg.screenshots.dir.clone()),
                    with_audio: true,
                    local_x,
                    local_y,
                    width,
                    height,
                });
                close_task
            }
            CaptureEffect::CopyColor {
                hex,
                formatted,
                keep_open,
            } => {
                self.core
                    .dispatch(CoreCommand::ClipboardCopyText(formatted.clone()));
                self.core
                    .dispatch(CoreCommand::CaptureAddRecentColor(hex.clone()));
                self.core.dispatch(CoreCommand::CaptureNotify {
                    title: format!("Copied {formatted}"),
                    body: format!("{hex} added to recent colors"),
                });
                if keep_open {
                    Task::none()
                } else {
                    let close_eff = self.capture.request_close();
                    self.apply_capture_effect(close_eff)
                }
            }
            CaptureEffect::PersistColorFormat(fmt) => {
                self.core.dispatch(CoreCommand::CaptureSetColorFormat(fmt));
                Task::none()
            }
        }
    }

    fn commit_capture_screenshot(&mut self, do_save: bool, do_copy_req: bool) -> Task<Message> {
        self.capture.commit_text_input();
        if !self.capture.has_selection || self.capture.sel_w < 2.0 || self.capture.sel_h < 2.0 {
            self.capture.select_full_screen();
        }
        let Some(frozen) = self.capture.frozen_frame.clone() else {
            let eff = self.capture.finish_close();
            return self.apply_capture_effect(eff);
        };
        let do_copy = if do_save {
            self.cfg.screenshots.copy_to_clipboard
        } else {
            do_copy_req
        };
        let crop = RectI32 {
            x: self.capture.sel_x.round() as i32,
            y: self.capture.sel_y.round() as i32,
            width: self.capture.sel_w.round().max(1.0) as i32,
            height: self.capture.sel_h.round().max(1.0) as i32,
        };
        let view_w = self.capture.virtual_w;
        let view_h = self.capture.virtual_h;
        let annotations = self.capture.annotations.clone();
        let save_dir = self.cfg.screenshots.dir.clone();
        let save_fmt = match self.cfg.screenshots.format.trim().to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => "jpg".to_string(),
            "webp" => "webp".to_string(),
            _ => "png".to_string(),
        };

        let close_eff = self.capture.finish_close();
        let close_task = self.apply_capture_effect(close_eff);

        let save_task = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let out_path = if do_save {
                        let dir = expd_core::util::expand_tilde(&save_dir);
                        let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
                        Some(dir.join(format!("screenshot-{stamp}.{save_fmt}")))
                    } else {
                        None
                    };
                    match frozen.save_cropped_format(
                        crop,
                        view_w,
                        view_h,
                        &annotations,
                        out_path.as_deref(),
                        &save_fmt,
                        do_copy,
                    ) {
                        Ok(png_bytes) => (
                            out_path.map(|p| p.to_string_lossy().to_string()),
                            do_copy,
                            png_bytes,
                            None,
                        ),
                        Err(e) => (None, false, None, Some(e.to_string())),
                    }
                })
                .await
                .unwrap_or_else(|e| (None, false, None, Some(e.to_string())))
            },
            |(saved_path, copied, png_bytes, err)| Message::CaptureSaved {
                saved_path,
                copied,
                png_bytes,
                err,
            },
        );
        Task::batch([close_task, save_task])
    }

    fn apply_recording_pill_action(&mut self, act: RecordingPillAction) -> Task<Message> {
        match act {
            RecordingPillAction::None => Task::none(),
            RecordingPillAction::Close(id) => PlatformSurface::close_layer(id),
            RecordingPillAction::Open { output_name } => {
                let id = window::Id::unique();
                self.recording_pill.surface_id = Some(id);
                let output = self
                    .outputs
                    .values()
                    .find(|o| o.name == output_name)
                    .map(|o| OutputTarget::Output(o.handle.clone()))
                    .unwrap_or(OutputTarget::Active);
                PlatformSurface::open_layer(LayerSurfaceSpec {
                    id,
                    namespace: "expd-recording".into(),
                    layer: SurfaceLayer::Overlay,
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
        }
    }

    fn focused_output_key(&self) -> Option<u32> {
        let focused = self.compositor.focused_output();
        if !focused.is_empty()
            && let Some((&k, _)) = self.outputs.iter().find(|(_, o)| o.name == focused)
        {
            return Some(k);
        }
        self.outputs.keys().min().copied()
    }

    fn primary_output_key(&self) -> Option<u32> {
        self.outputs.keys().min().copied()
    }

    fn rebuild_dock_surfaces(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        for (_, inst) in self.docks.drain() {
            tasks.push(PlatformSurface::close_layer(inst.surface_id));
        }
        self.dock_mounted_mode = self.cfg.dock.mode.clone();
        self.dock_mounted_all_monitors = self.cfg.dock.all_monitors;

        if self.cfg.dock.mode == "off" {
            return Task::batch(tasks);
        }

        let is_popup = self.cfg.dock.mode == "popup";
        let now = Instant::now();
        let target_keys: Vec<Option<u32>> = if self.outputs.is_empty() {
            vec![None]
        } else if self.cfg.dock.all_monitors {
            let mut ks: Vec<Option<u32>> = self.outputs.keys().copied().map(Some).collect();
            ks.sort();
            ks
        } else {
            vec![self.primary_output_key()]
        };

        for out_key in target_keys {
            let dock_id = window::Id::unique();
            let (name, logical_size, target) = match out_key.and_then(|k| self.outputs.get(&k)) {
                Some(o) => (
                    o.name.clone(),
                    o.logical_size,
                    OutputTarget::Output(o.handle.clone()),
                ),
                None => (String::new(), (1920, 1080), OutputTarget::Active),
            };
            let mut inst = DockInstanceState::new(dock_id, name, logical_size, is_popup);
            let pill_w = target_pill_width(
                self.cfg.dock.pinned_apps.len(),
                self.dock_shared.unpinned_order.len(),
                logical_size.0 as f32,
            );
            let bot_open = self.bottom_shade.is_open_on(out_key);
            let sup_hov = self.core.side_by_side && self.shade.is_open();
            inst.sync_state(&self.cfg, &self.compositor, bot_open, sup_hov, pill_w, now);
            let zone = inst.compute_input_zone(&self.cfg, self.core.side_by_side, pill_w);
            let _ = inst.take_input_zone_update(&self.cfg, self.core.side_by_side, pill_w);
            tasks.push(open_dock_task(
                dock_id,
                target,
                &self.cfg,
                self.core.side_by_side,
                inst.suppressed,
                Some(zone),
            ));
            self.docks.insert(out_key, inst);
        }
        Task::batch(tasks)
    }

    fn sync_all_docks(&mut self, now: Instant) -> Task<Message> {
        let mut tasks = Vec::new();
        let sup_hov = self.core.side_by_side && self.shade.is_open();
        let pinned_n = self.cfg.dock.pinned_apps.len();
        let unpinned_n = self.dock_shared.unpinned_order.len();
        for (&out_key, inst) in &mut self.docks {
            let bot_open = self.bottom_shade.is_open_on(out_key);
            let pill_w = target_pill_width(pinned_n, unpinned_n, inst.logical_size.0 as f32);
            inst.sync_state(&self.cfg, &self.compositor, bot_open, sup_hov, pill_w, now);
            if let Some(zone) =
                inst.take_input_zone_update(&self.cfg, self.core.side_by_side, pill_w)
            {
                let rects = if zone.width <= 0 || zone.height <= 0 {
                    Vec::new()
                } else {
                    vec![zone]
                };
                tasks.push(PlatformSurface::set_input_zones(inst.surface_id, rects));
            }
        }
        Task::batch(tasks)
    }

    fn open_dock_app_menu(
        &mut self,
        app_id: String,
        pinned: bool,
        win_ids: Vec<String>,
        anchor_x: f32,
        output_key: Option<u32>,
    ) -> Task<Message> {
        let mut items = vec![ContextMenuItem {
            id: 0,
            action_id: "launch".into(),
            app_id: app_id.clone(),
            win_ids: Vec::new(),
            label: "New Window".into(),
            icon: Some(IconName::ExternalLink),
            icon_name: String::new(),
            enabled: true,
            is_separator: false,
            checked: false,
            is_radio: false,
            danger: false,
            children: Vec::new(),
        }];
        if pinned {
            items.push(ContextMenuItem {
                id: 0,
                action_id: "unpin".into(),
                app_id: app_id.clone(),
                win_ids: Vec::new(),
                label: "Unpin from taskbar".into(),
                icon: Some(IconName::PinOff),
                icon_name: String::new(),
                enabled: true,
                is_separator: false,
                checked: false,
                is_radio: false,
                danger: false,
                children: Vec::new(),
            });
        } else {
            items.push(ContextMenuItem {
                id: 0,
                action_id: "pin".into(),
                app_id: app_id.clone(),
                win_ids: Vec::new(),
                label: "Pin to taskbar".into(),
                icon: Some(IconName::Pin),
                icon_name: String::new(),
                enabled: true,
                is_separator: false,
                checked: false,
                is_radio: false,
                danger: false,
                children: Vec::new(),
            });
        }
        if !win_ids.is_empty() {
            items.push(ContextMenuItem::separator());
            let close_label = if win_ids.len() > 1 {
                format!("Close all ({})", win_ids.len())
            } else {
                "Close window".into()
            };
            items.push(ContextMenuItem {
                id: 0,
                action_id: "closeAll".into(),
                app_id,
                win_ids,
                label: close_label,
                icon: Some(IconName::Close),
                icon_name: String::new(),
                enabled: true,
                is_separator: false,
                checked: false,
                is_radio: false,
                danger: true,
                children: Vec::new(),
            });
        }
        let dock_margin = match self.cfg.dock.mode.as_str() {
            "popup" => 68,
            "always" => 56,
            _ => 18,
        };
        self.context_menu_bottom_margin = Some(dock_margin);
        self.show_context_menu(ContextMenuRequest {
            kind: ContextMenuKind::Custom,
            items,
            anchor_x,
            anchor_y: 0.0,
            point_mode: false,
            from_bottom: true,
            output_key,
        })
    }

    fn apply_context_menu_action(&mut self, action: ContextMenuSurfaceAction) -> Task<Message> {
        let open_menu_surface = |this: &mut Self,
                                 output_key: Option<u32>,
                                 from_bottom: bool,
                                 point_mode: bool|
         -> Task<Message> {
            let id = window::Id::unique();
            this.context_menu.surface_id = Some(id);
            let floating = this.cfg.bar.bg_style == "floating";
            let bar_h = this.cfg.bar.height.clamp(26, 64) as i32 + if floating { 8 } else { 0 };
            let sbs_extra = if this.core.side_by_side { 8 } else { 0 };
            let output = output_key
                .and_then(|k| this.outputs.get(&k))
                .map(|o| OutputTarget::Output(o.handle.clone()))
                .unwrap_or(OutputTarget::Active);
            let margins = if point_mode {
                SurfaceMargins::default()
            } else {
                let bottom_m = this
                    .context_menu_bottom_margin
                    .unwrap_or(bar_h)
                    + sbs_extra;
                SurfaceMargins {
                    top: if from_bottom { 0 } else { bar_h },
                    right: 0,
                    bottom: if from_bottom { bottom_m } else { 0 },
                    left: 0,
                }
            };
            PlatformSurface::open_layer(LayerSurfaceSpec {
                id,
                namespace: "expd-context-menu".into(),
                layer: SurfaceLayer::Overlay,
                output,
                anchors: EdgeAnchors {
                    top: true,
                    bottom: true,
                    left: true,
                    right: true,
                },
                size: None,
                exclusive_zone: -1,
                margins,
                keyboard: KeyboardFocus::OnDemand,
                input_zones: None,
            })
        };

        match action {
            ContextMenuSurfaceAction::None => Task::none(),
            ContextMenuSurfaceAction::Close(id) => PlatformSurface::close_layer(id),
            ContextMenuSurfaceAction::Open {
                output_key,
                from_bottom,
                point_mode,
            } => open_menu_surface(self, output_key, from_bottom, point_mode),
            ContextMenuSurfaceAction::Reopen {
                close_id,
                output_key,
                from_bottom,
                point_mode,
            } => Task::batch([
                PlatformSurface::close_layer(close_id),
                open_menu_surface(self, output_key, from_bottom, point_mode),
            ]),
        }
    }

    fn show_context_menu(&mut self, req: ContextMenuRequest) -> Task<Message> {
        self.tooltip.hide(true);
        let mut tasks = Vec::new();
        if self.shade.is_open() {
            tasks.push(self.close_shade());
        }
        if self.bottom_shade.is_open() {
            tasks.push(self.close_bottom_shade());
        }
        let act = self.context_menu.open(req);
        tasks.push(self.apply_context_menu_action(act));
        Task::batch(tasks)
    }

    fn handle_custom_context_action(&mut self, entry: ContextMenuItem) {
        match entry.action_id.as_str() {
            "launch" if !entry.app_id.is_empty() => {
                self.core.dispatch(CoreCommand::LauncherLaunch {
                    app_id: entry.app_id,
                    desktop_path: None,
                });
            }
            "pin" if !entry.app_id.is_empty() => {
                self.core.dispatch(CoreCommand::DockPinAppAt {
                    app_id: entry.app_id,
                    index: self.cfg.dock.pinned_apps.len(),
                });
            }
            "unpin" if !entry.app_id.is_empty() => {
                self.core.dispatch(CoreCommand::DockUnpinApp(entry.app_id));
            }
            "closeAll" => {
                for wid in entry.win_ids {
                    self.core.dispatch(CoreCommand::CloseWindow(wid));
                }
            }
            _ => {}
        }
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
                            self.tooltip_margin_override.unwrap_or(bar_h + 4) + sbs_extra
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
            let dock_mode = self.cfg.dock.mode.as_str();
            let margin_bottom = if self.core.side_by_side {
                if dock_mode == "always" { 96 } else { 56 }
            } else if dock_mode == "popup" {
                72
            } else if dock_mode == "always" {
                8
            } else {
                16
            };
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
                size: Some((Some(264), Some(68))),
                exclusive_zone: -1,
                margins: SurfaceMargins {
                    bottom: margin_bottom,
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
            return self.sync_toast_input_zone();
        }
        let id = window::Id::unique();
        self.toasts.surface_id = Some(id);
        let bottom_bar = self.cfg.bar.position == "bottom";
        let floating = self.cfg.bar.bg_style == "floating";
        let bar_h = self.cfg.bar.height.clamp(26, 64) as i32 + if floating { 8 } else { 0 };
        let zone = self.toasts.desired_input_rect();
        let _ = self.toasts.take_input_zone_update();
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
            size: Some((Some(TOAST_SURFACE_W), Some(TOAST_SURFACE_H))),
            exclusive_zone: -1,
            margins: SurfaceMargins {
                top: if bottom_bar {
                    8
                } else if self.core.side_by_side {
                    42
                } else {
                    bar_h + 6
                },
                right: 0,
                bottom: if bottom_bar { bar_h + 6 } else { 8 },
                left: 0,
            },
            keyboard: KeyboardFocus::None,
            input_zones: Some(vec![zone]),
        })
    }

    fn sync_toast_input_zone(&mut self) -> Task<Message> {
        if let Some(id) = self.toasts.surface_id
            && let Some(rect) = self.toasts.take_input_zone_update()
        {
            return PlatformSurface::set_input_zones(id, vec![rect]);
        }
        Task::none()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OutputEvent(ev) => match ev {
                PlatformOutputEvent::Created {
                    key,
                    name,
                    handle,
                    logical_pos,
                    logical_size,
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
                            logical_pos,
                            logical_size,
                            handle,
                            topbar_id: bar_id,
                            wallpaper_id,
                        },
                    );
                    tasks.push(self.rebuild_dock_surfaces());
                    Task::batch(tasks)
                }
                PlatformOutputEvent::Updated {
                    key,
                    name,
                    logical_pos,
                    logical_size,
                } => {
                    if let Some(o) = self.outputs.get_mut(&key) {
                        o.name = name.clone();
                        o.logical_pos = logical_pos;
                        o.logical_size = logical_size;
                    }
                    if let Some(d) = self.docks.get_mut(&Some(key)) {
                        d.output_name = name;
                        d.logical_size = logical_size;
                    }
                    self.sync_all_docks(Instant::now())
                }
                PlatformOutputEvent::Removed { key } => {
                    if let Some(old) = self.outputs.remove(&key) {
                        let mut tasks = vec![PlatformSurface::close_layer(old.topbar_id)];
                        if let Some(wp) = old.wallpaper_id {
                            tasks.push(PlatformSurface::close_layer(wp));
                        }
                        tasks.push(self.rebuild_dock_surfaces());
                        return Task::batch(tasks);
                    }
                    Task::none()
                }
            },

            Message::WindowOpened(id) => {
                let mut tasks = Vec::new();
                if self.tooltip.surface_id == Some(id) {
                    self.tooltip.on_surface_opened();
                }
                if self.osd.surface_id == Some(id) {
                    self.osd.on_surface_opened();
                }
                if self.bottom_shade.surface_id == Some(id) {
                    self.bottom_shade.on_surface_configured();
                    if self.bottom_shade.active == Some(BottomShadeKind::Launcher) {
                        tasks.push(iced::widget::operation::focus(launcher_search_id()));
                    }
                }
                if self.emoji_popup.surface_id == Some(id) {
                    self.emoji_popup.on_surface_configured();
                    tasks.push(iced::widget::operation::focus(emoji_search_id()));
                }
                if self.clipboard_popup.surface_id == Some(id) {
                    self.clipboard_popup.on_surface_configured();
                    tasks.push(iced::widget::operation::focus(clipboard_search_id()));
                }
                Task::batch(tasks)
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
                } else {
                    tasks.push(self.sync_toast_input_zone());
                }
                let tip_act = self.tooltip.tick(now, dt, scale);
                tasks.push(self.apply_tooltip_action(tip_act));
                let shade_act = self.shade.tick(now, dt, &self.media, &self.notifications, scale);
                tasks.push(self.apply_shade_action(shade_act));
                let bot_was_awaiting = self.bottom_shade.awaiting_surface_map;
                let bot_act = self.bottom_shade.tick(now, dt, scale);
                tasks.push(self.apply_bottom_shade_action(bot_act));
                if bot_was_awaiting
                    && !self.bottom_shade.awaiting_surface_map
                    && self.bottom_shade.active == Some(BottomShadeKind::Launcher)
                {
                    tasks.push(iced::widget::operation::focus(launcher_search_id()));
                }
                if self.bottom_shade.active == Some(BottomShadeKind::Wallpapers)
                    && !self.bottom_shade.is_animating()
                    && self
                        .bottom_shade
                        .wallpapers
                        .has_pending(&self.wallpaper_state.wallpapers)
                {
                    tasks.push(self.queue_wallpaper_thumb_batch());
                }
                let clip_was_awaiting = self.clipboard_popup.awaiting_surface_map;
                let clip_act = self.clipboard_popup.tick(now, dt, scale);
                tasks.push(self.apply_clipboard_action(clip_act));
                if clip_was_awaiting
                    && !self.clipboard_popup.awaiting_surface_map
                    && self.clipboard_popup.is_open()
                {
                    tasks.push(iced::widget::operation::focus(clipboard_search_id()));
                }
                let emo_was_awaiting = self.emoji_popup.awaiting_surface_map;
                let emo_act = self.emoji_popup.tick(now, dt, scale);
                tasks.push(self.apply_emoji_action(emo_act));
                if emo_was_awaiting
                    && !self.emoji_popup.awaiting_surface_map
                    && self.emoji_popup.is_open()
                {
                    tasks.push(iced::widget::operation::focus(emoji_search_id()));
                }
                if let Some(closed_menu) = self.context_menu.tick(now, dt, scale) {
                    tasks.push(PlatformSurface::close_layer(closed_menu));
                }
                let cap_eff = self.capture.tick(now, dt, scale);
                tasks.push(self.apply_capture_effect(cap_eff));
                self.recording_pill.tick(now);
                let mut dock_changed = false;
                for inst in self.docks.values_mut() {
                    dock_changed |= inst.tick(now, dt, scale);
                }
                if dock_changed {
                    tasks.push(self.sync_all_docks(now));
                }
                if !self.has_active_animations() {
                    self.last_frame_at = None;
                }
                Task::batch(tasks)
            }

            Message::GifFrameTick(now) => {
                if !self.core.side_by_side {
                    let paused = self.is_wallpaper_paused();
                    self.wallpaper
                        .tick(now, self.wallpaper_state.animate, paused);
                }
                Task::none()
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
                } else {
                    tasks.push(self.sync_toast_input_zone());
                }
                let tip_act = self.tooltip.tick(now, 0.0, scale);
                tasks.push(self.apply_tooltip_action(tip_act));
                let shade_act = self.shade.tick(now, 0.0, &self.media, &self.notifications, scale);
                tasks.push(self.apply_shade_action(shade_act));
                let bot_act = self.bottom_shade.tick(now, 0.0, scale);
                tasks.push(self.apply_bottom_shade_action(bot_act));
                let clip_act = self.clipboard_popup.tick(now, 0.0, scale);
                tasks.push(self.apply_clipboard_action(clip_act));
                let emo_act = self.emoji_popup.tick(now, 0.0, scale);
                tasks.push(self.apply_emoji_action(emo_act));
                if let Some(closed_menu) = self.context_menu.tick(now, 0.0, scale) {
                    tasks.push(PlatformSurface::close_layer(closed_menu));
                }
                let cap_eff = self.capture.tick(now, 0.0, scale);
                tasks.push(self.apply_capture_effect(cap_eff));
                self.recording_pill.tick(now);
                let mut dock_changed = false;
                for inst in self.docks.values_mut() {
                    dock_changed |= inst.tick(now, 0.0, scale);
                }
                if dock_changed {
                    tasks.push(self.sync_all_docks(now));
                }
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
                let dock_layout_changed = cfg.dock.mode != self.dock_mounted_mode
                    || cfg.dock.all_monitors != self.dock_mounted_all_monitors;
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
                self.dock_shared
                    .sync_from_compositor(&self.cfg, &self.compositor);
                self.bottom_shade.launcher.rebuild_all(&self.apps, &self.cfg);
                if dock_layout_changed {
                    self.rebuild_dock_surfaces()
                } else {
                    self.sync_all_docks(Instant::now())
                }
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
                self.dock_shared
                    .sync_from_compositor(&self.cfg, &self.compositor);
                self.sync_all_docks(Instant::now())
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
                // Suppress OSD while QuickSettings is open (avoids double feedback dragging sliders)
                if self.shade.active == Some(ShadeKind::QuickSettings) {
                    return Task::none();
                }
                if self.audio.muted != prev.muted
                    || (self.audio.volume - prev.volume).abs() >= 0.008
                {
                    let vol = self.audio.volume.clamp(0.0, 1.0) as f32;
                    let icon = if self.audio.muted || vol <= 0.005 {
                        IconName::VolumeMute
                    } else if vol < 0.45 {
                        IconName::VolumeLow
                    } else {
                        IconName::VolumeHigh
                    };
                    let label = if self.audio.muted {
                        "Muted".into()
                    } else {
                        format!("{}%", (vol * 100.0).round() as i32)
                    };
                    return self.trigger_osd(OsdPayload {
                        icon,
                        label,
                        value: vol,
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
                            "Mic off".into()
                        } else {
                            "Mic on".into()
                        },
                        value: if self.audio.mic_muted { 0.0 } else { 1.0 },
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
                let cur_f = self.backlight.brightness.clamp(0.0, 1.0);
                let prev_f = prev.brightness.clamp(0.0, 1.0);
                if prev.available
                    && self.backlight.available
                    && self.shade.active != Some(ShadeKind::QuickSettings)
                    && (cur_f - prev_f).abs() >= 0.004
                {
                    let val = cur_f as f32;
                    return self.trigger_osd(OsdPayload {
                        icon: IconName::Brightness,
                        label: format!("{}%", (val * 100.0).round() as i32),
                        value: val,
                        muted: false,
                    });
                }
                Task::none()
            }

            Message::MediaUpdated(st) => {
                self.media = st;
                self.shade.media.sync_from_media(&self.media, false);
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
            Message::PowerUpdated(st) => {
                self.power = st;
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
                let mut tasks = Vec::new();
                if !self.core.side_by_side
                    && !next_path.is_empty()
                    && next_path != self.wallpaper.requested_path
                {
                    self.wallpaper.requested_path = next_path.clone();
                    tasks.push(Task::perform(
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
                    ));
                }
                self.bottom_shade
                    .wallpapers
                    .prune_to(&self.wallpaper_state.wallpapers);
                if self.bottom_shade.active == Some(BottomShadeKind::Wallpapers) {
                    tasks.push(self.queue_wallpaper_thumb_batch());
                }
                Task::batch(tasks)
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
                self.notifications = list;
                self.shade
                    .notifications
                    .sync_shelf_target(&self.notifications, false);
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
            Message::CalendarUpdated(st) => {
                self.calendar = st;
                Task::none()
            }
            Message::AppsUpdated(apps) => {
                self.apps = apps;
                self.bottom_shade.launcher.rebuild_all(&self.apps, &self.cfg);
                Task::none()
            }
            Message::ClipboardUpdated(entries) => {
                self.clipboard_entries = entries;
                Task::none()
            }
            Message::RecordingUpdated(rec) => {
                let act = self.recording_pill.sync_from_core(&rec);
                self.apply_recording_pill_action(act)
            }
            Message::MemoryUpdated(mem) => {
                self.memory = mem;
                Task::none()
            }

            Message::CoreSignal(sig) => match sig {
                CoreSignal::IpcCommand(cmd) => self.handle_ipc(cmd),
                CoreSignal::NotificationAdded(entry) => {
                    if self.dnd || self.shade.active == Some(ShadeKind::Notifications) {
                        return Task::none();
                    }
                    if self.toasts.push(entry) {
                        return self.open_toasts_surface();
                    }
                    self.sync_toast_input_zone()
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
                    self.sync_toast_input_zone()
                }
                CoreSignal::TrayMenuReady {
                    service,
                    menu_path,
                    items,
                } => {
                    let (anchor_x, output_key) = match self.pending_tray_menu.as_ref() {
                        Some((s, p, ax, ok)) if s == &service && p == &menu_path => {
                            let res = (*ax, *ok);
                            self.pending_tray_menu = None;
                            res
                        }
                        _ => (0.0, None),
                    };
                    let from_bottom = self.core.side_by_side || self.cfg.bar.position == "bottom";
                    self.context_menu_bottom_margin = None;
                    let menu_items = ContextMenuItem::from_tray_entries(&items);
                    self.show_context_menu(ContextMenuRequest {
                        kind: ContextMenuKind::Tray { service, menu_path },
                        items: menu_items,
                        anchor_x,
                        anchor_y: 0.0,
                        point_mode: false,
                        from_bottom,
                        output_key,
                    })
                }
                CoreSignal::LauncherEvalReady { query, result } => {
                    self.bottom_shade
                        .launcher
                        .set_eval_result(query, result, &self.apps, &self.cfg);
                    Task::none()
                }
                _ => Task::none(),
            },

            Message::TopBar(msg) => match msg {
                TopBarMessage::ToggleShade { name, output_key } => {
                    if let Some(kind) = ShadeKind::from_name(&name) {
                        let anchor = (kind == ShadeKind::MediaVolume)
                            .then_some(self.media_anchor_x)
                            .flatten();
                        return self.open_or_toggle_shade(kind, None, anchor, output_key, false);
                    }
                    Task::none()
                }
                TopBarMessage::CloseOverlays => {
                    self.tooltip.hide(true);
                    self.close_shade()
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
                TopBarMessage::MediaEnter(ax) => {
                    self.media_hovered = true;
                    self.media_anchor_x = Some(ax);
                    Task::none()
                }
                TopBarMessage::MediaExit => {
                    self.media_hovered = false;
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
                    let menu_task = if self.context_menu.is_open() {
                        let act = self.context_menu.close();
                        self.apply_context_menu_action(act)
                    } else {
                        Task::none()
                    };
                    self.core.dispatch(CoreCommand::TrayActivate {
                        service,
                        object_path,
                    });
                    menu_task
                }
                TopBarMessage::TrayMenu {
                    service,
                    menu_path,
                    anchor_x,
                    output_key,
                } => {
                    self.tooltip.hide(true);
                    self.pending_tray_menu =
                        Some((service.clone(), menu_path.clone(), anchor_x, output_key));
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
                    self.tooltip_margin_override = None;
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

            Message::Dock(dmsg) => match dmsg {
                DockMessage::ToggleLauncher { output_key } => {
                    self.open_or_toggle_bottom_shade(BottomShadeKind::Launcher, output_key, false)
                }
                DockMessage::ActivateApp { app_id } => {
                    self.core
                        .dispatch(CoreCommand::DockActivateApp { app_id, exec: None });
                    Task::none()
                }
                DockMessage::LaunchNewWindow { app_id } => {
                    self.core.dispatch(CoreCommand::LauncherLaunch {
                        app_id,
                        desktop_path: None,
                    });
                    Task::none()
                }
                DockMessage::AppRightClicked {
                    app_id,
                    pinned,
                    win_ids,
                    anchor_x,
                    output_key,
                } => self.open_dock_app_menu(app_id, pinned, win_ids, anchor_x, output_key),
                DockMessage::ReorderPinned {
                    app_id,
                    from_idx,
                    to_idx,
                } => {
                    let dispatch_idx = if to_idx > from_idx { to_idx + 1 } else { to_idx };
                    self.core.dispatch(CoreCommand::DockPinAppAt {
                        app_id,
                        index: dispatch_idx,
                    });
                    Task::none()
                }
                DockMessage::ReorderUnpinned { from_idx, to_idx } => {
                    self.dock_shared.reorder_unpinned(from_idx, to_idx);
                    Task::none()
                }
                DockMessage::PointerEnter { output_key } => {
                    if let Some(inst) = self.docks.get_mut(&output_key) {
                        inst.on_pointer_enter();
                    }
                    self.sync_all_docks(Instant::now())
                }
                DockMessage::PointerLeave { output_key } => {
                    let now = Instant::now();
                    if let Some(inst) = self.docks.get_mut(&output_key) {
                        inst.on_pointer_leave(now);
                    }
                    Task::none()
                }
                DockMessage::DragStateChanged { output_key, active } => {
                    let now = Instant::now();
                    if let Some(inst) = self.docks.get_mut(&output_key) {
                        inst.on_drag_changed(active, now);
                    }
                    self.sync_all_docks(now)
                }
                DockMessage::TooltipHover {
                    label,
                    anchor_x,
                    output_key,
                } => {
                    let dock_margin = match self.cfg.dock.mode.as_str() {
                        "popup" => 70,
                        "always" => 58,
                        _ => 16,
                    };
                    self.tooltip_margin_override = Some(dock_margin);
                    self.tooltip.show(label, anchor_x, true, output_key);
                    Task::none()
                }
                DockMessage::TooltipLeave => {
                    self.tooltip.hide(false);
                    Task::none()
                }
                DockMessage::ViewportWidthChanged { output_key, width } => {
                    if let Some(inst) = self.docks.get_mut(&output_key) {
                        inst.logical_size.0 = width.round().max(1.0) as u32;
                    }
                    self.sync_all_docks(Instant::now())
                }
            },

            Message::Shade(smsg) => self.handle_shade_message(smsg),

            Message::BottomShade(bmsg) => self.handle_bottom_shade_message(bmsg),

            Message::WallpaperThumbDecoded(path, handle) => {
                self.bottom_shade.wallpapers.store_thumb(path, handle);
                self.queue_wallpaper_thumb_batch()
            }

            Message::ClipboardPopup(cmsg) => match cmsg {
                ClipboardMessage::SurfaceConfigured => {
                    self.clipboard_popup.on_surface_configured();
                    iced::widget::operation::focus(clipboard_search_id())
                }
                ClipboardMessage::BackdropClicked => {
                    let act = self.clipboard_popup.close();
                    self.apply_clipboard_action(act)
                }
                ClipboardMessage::QueryChanged(q) => {
                    self.clipboard_popup.query = q;
                    self.clipboard_popup.selected_idx = 0;
                    Task::none()
                }
                ClipboardMessage::HoverIndex(idx) => {
                    self.clipboard_popup.selected_idx = idx;
                    Task::none()
                }
                ClipboardMessage::PickIndex(idx) => {
                    let id = self
                        .clipboard_popup
                        .filtered(&self.clipboard_entries)
                        .get(idx)
                        .map(|e| e.id.clone());
                    if let Some(id) = id {
                        self.core.dispatch(CoreCommand::ClipboardPick(id));
                    }
                    let act = self.clipboard_popup.close();
                    self.apply_clipboard_action(act)
                }
                ClipboardMessage::PickSelected => {
                    let idx = self.clipboard_popup.selected_idx;
                    let id = self
                        .clipboard_popup
                        .filtered(&self.clipboard_entries)
                        .get(idx)
                        .map(|e| e.id.clone());
                    if let Some(id) = id {
                        self.core.dispatch(CoreCommand::ClipboardPick(id));
                    }
                    let act = self.clipboard_popup.close();
                    self.apply_clipboard_action(act)
                }
                ClipboardMessage::DeleteEntry(id) => {
                    self.core.dispatch(CoreCommand::ClipboardDelete(id));
                    Task::none()
                }
                ClipboardMessage::ClearAll => {
                    self.core.dispatch(CoreCommand::ClipboardClear);
                    Task::none()
                }
            },

            Message::EmojiPopup(emsg) => match emsg {
                EmojiMessage::SurfaceConfigured => {
                    self.emoji_popup.on_surface_configured();
                    iced::widget::operation::focus(emoji_search_id())
                }
                EmojiMessage::BackdropClicked | EmojiMessage::CloseClicked => {
                    let act = self.emoji_popup.close();
                    self.apply_emoji_action(act)
                }
                EmojiMessage::QueryChanged(q) => {
                    self.emoji_popup.query = q;
                    self.emoji_popup.selected_idx = 0;
                    self.emoji_popup.scroll_y = 0.0;
                    self.emoji_popup.hovered_ch.clear();
                    self.emoji_popup.hovered_kw.clear();
                    self.emoji_popup.refresh_results(&self.core.emoji);
                    iced::widget::operation::scroll_to(
                        emoji_scroll_id(),
                        iced::widget::scrollable::AbsoluteOffset {
                            x: Some(0.0),
                            y: Some(0.0),
                        },
                    )
                }
                EmojiMessage::SelectCategory(cat) => {
                    self.emoji_popup.active_category = cat;
                    self.emoji_popup.selected_idx = 0;
                    self.emoji_popup.scroll_y = 0.0;
                    self.emoji_popup.hovered_ch.clear();
                    self.emoji_popup.hovered_kw.clear();
                    self.emoji_popup.refresh_results(&self.core.emoji);
                    Task::batch([
                        iced::widget::operation::scroll_to(
                            emoji_scroll_id(),
                            iced::widget::scrollable::AbsoluteOffset {
                                x: Some(0.0),
                                y: Some(0.0),
                            },
                        ),
                        iced::widget::operation::focus(emoji_search_id()),
                    ])
                }
                EmojiMessage::ToggleToneMenu => {
                    let next = !self.emoji_popup.tone_menu_open;
                    self.emoji_popup.set_tone_menu_open(next);
                    Task::none()
                }
                EmojiMessage::CloseToneMenu => {
                    self.emoji_popup.set_tone_menu_open(false);
                    Task::none()
                }
                EmojiMessage::SetSkinTone(tone) => {
                    self.emoji_popup.set_tone_menu_open(false);
                    self.core.emoji.set_skin_tone(&tone);
                    self.emoji_popup.refresh_results(&self.core.emoji);
                    iced::widget::operation::focus(emoji_search_id())
                }
                EmojiMessage::HoverCell {
                    combined_idx,
                    ch,
                    kw,
                } => {
                    self.emoji_popup.selected_idx = combined_idx;
                    self.emoji_popup.hovered_ch = ch;
                    self.emoji_popup.hovered_kw = kw;
                    Task::none()
                }
                EmojiMessage::PickEmoji(ch) => self.pick_emoji(ch),
                EmojiMessage::PickSelected => {
                    if let Some((ch, _, _)) = self.emoji_popup.selected_emoji() {
                        self.pick_emoji(ch)
                    } else {
                        Task::none()
                    }
                }
                EmojiMessage::DragDelta(dx, dy) => {
                    self.emoji_popup.drag_off_x += dx;
                    self.emoji_popup.drag_off_y += dy;
                    Task::none()
                }
                EmojiMessage::Scrolled {
                    offset_y,
                    viewport_h,
                } => {
                    self.emoji_popup.scroll_y = offset_y.max(0.0);
                    if viewport_h > 40.0 {
                        self.emoji_popup.viewport_h = viewport_h;
                    }
                    Task::none()
                }
            },

            Message::ModifiersChanged(mods) => {
                self.capture.modifiers = mods;
                Task::none()
            }

            Message::Capture(cmsg) => {
                let eff = self
                    .capture
                    .handle_message(cmsg, &self.cfg, &self.compositor);
                self.apply_capture_effect(eff)
            }

            Message::CaptureFreezeReady(res) => {
                if !self.capture.is_open() {
                    return Task::none();
                }
                self.capture.apply_freeze_result(res);
                self.open_capture_surfaces()
            }

            Message::CaptureSaved {
                saved_path,
                copied,
                png_bytes,
                err,
            } => {
                if let Some(e) = err {
                    self.core.dispatch(CoreCommand::CaptureNotify {
                        title: "Screenshot failed".into(),
                        body: e,
                    });
                    return Task::none();
                }
                if copied && let Some(bytes) = png_bytes {
                    self.core.dispatch(CoreCommand::ClipboardCopyPng(bytes));
                }
                let body = match (saved_path, copied) {
                    (Some(p), true) => format!("Saved & copied: {p}"),
                    (Some(p), false) => format!("Saved: {p}"),
                    (None, true) => "Copied screenshot to clipboard".to_string(),
                    (None, false) => "Screenshot captured".to_string(),
                };
                self.core.dispatch(CoreCommand::CaptureNotify {
                    title: "Screenshot captured".into(),
                    body,
                });
                Task::none()
            }

            Message::RecordingPill(rmsg) => match rmsg {
                RecordingPillMessage::StopClicked => {
                    self.core.dispatch(CoreCommand::StopRecording);
                    Task::none()
                }
                RecordingPillMessage::PillBoundsChanged(rect) => {
                    if self.recording_pill.last_input_rect == Some(rect) {
                        return Task::none();
                    }
                    self.recording_pill.last_input_rect = Some(rect);
                    if let Some(id) = self.recording_pill.surface_id {
                        PlatformSurface::set_input_zones(id, vec![rect])
                    } else {
                        Task::none()
                    }
                }
            },

            Message::KeyPressed {
                key,
                modifiers,
                text,
                captured,
            } => {
                if self.capture.is_open() {
                    let eff = self.capture.handle_key(key, modifiers, &self.cfg);
                    return self.apply_capture_effect(eff);
                }
                self.handle_overlay_key(key, modifiers, text, captured)
            }

            Message::ContextMenu(cmsg) => match cmsg {
                ContextMenuMessage::SurfaceConfigured => {
                    self.context_menu.on_surface_configured();
                    Task::none()
                }
                ContextMenuMessage::BackdropClicked => {
                    let act = self.context_menu.close();
                    self.apply_context_menu_action(act)
                }
                ContextMenuMessage::PopSubmenu => {
                    self.context_menu.pop_submenu();
                    Task::none()
                }
                ContextMenuMessage::ClickItem(idx) => {
                    if let Some(trigger) = self.context_menu.click_item(idx) {
                        match trigger {
                            ContextMenuTrigger::TrayItem {
                                service,
                                menu_path,
                                id,
                            } => {
                                self.core.dispatch(CoreCommand::TrayInvokeMenuItem {
                                    service,
                                    menu_path,
                                    id,
                                });
                            }
                            ContextMenuTrigger::Custom(entry) => {
                                self.handle_custom_context_action(entry);
                            }
                        }
                        let act = self.context_menu.close();
                        return self.apply_context_menu_action(act);
                    }
                    Task::none()
                }
            },

            Message::EscapePressed => {
                if self.capture.is_open() {
                    let eff = self.capture.handle_key(
                        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                        self.capture.modifiers,
                        &self.cfg,
                    );
                    return self.apply_capture_effect(eff);
                }
                if self.context_menu.is_open() {
                    if self.context_menu.pop_submenu() {
                        return Task::none();
                    }
                    let act = self.context_menu.close();
                    return self.apply_context_menu_action(act);
                }
                if self.clipboard_popup.is_open() {
                    let act = self.clipboard_popup.close();
                    return self.apply_clipboard_action(act);
                }
                if self.emoji_popup.is_open() {
                    if self.emoji_popup.tone_menu_open {
                        self.emoji_popup.set_tone_menu_open(false);
                        return Task::none();
                    }
                    let act = self.emoji_popup.close();
                    return self.apply_emoji_action(act);
                }
                if self.bottom_shade.is_open() {
                    if self.bottom_shade.active == Some(BottomShadeKind::Launcher)
                        && !self.bottom_shade.launcher.query.is_empty()
                    {
                        self.bottom_shade.launcher.query.clear();
                        self.bottom_shade.launcher.eval_query.clear();
                        self.bottom_shade.launcher.eval_result = None;
                        self.bottom_shade.launcher.search_items.clear();
                        self.bottom_shade.launcher.selected_idx = 0;
                        self.bottom_shade.launcher.scroll_y = 0.0;
                        self.bottom_shade.launcher.search_scroll_y = 0.0;
                        self.bottom_shade.launcher.sync_anim_targets();
                        let scroll_id = if self.bottom_shade.launcher.list_view_mode {
                            launcher_list_scroll_id()
                        } else {
                            launcher_scroll_id()
                        };
                        return Task::batch([
                            iced::widget::operation::scroll_to(
                                scroll_id,
                                iced::widget::scrollable::AbsoluteOffset {
                                    x: Some(0.0),
                                    y: Some(0.0),
                                },
                            ),
                            iced::widget::operation::focus(launcher_search_id()),
                        ]);
                    }
                    return self.close_bottom_shade();
                }
                if self.shade.active == Some(ShadeKind::Calendar) && self.shade.calendar.composer_open
                {
                    self.shade.calendar.composer_open = false;
                    let act = self.shade.sync_keyboard_mode();
                    return self.apply_shade_action(act);
                }
                if self.shade.active == Some(ShadeKind::QuickSettings) {
                    if self.shade.qs.wifi_pw_target.is_some() {
                        self.shade.qs.wifi_pw_target = None;
                        self.shade.qs.wifi_pw_input.clear();
                        let act = self.shade.sync_keyboard_mode();
                        return self.apply_shade_action(act);
                    }
                    if self.shade.qs.hotspot_form_open {
                        self.shade.qs.hotspot_form_open = false;
                        let act = self.shade.sync_keyboard_mode();
                        return self.apply_shade_action(act);
                    }
                    if self.shade.qs.page != QsPage::Main {
                        if self.shade.qs.page == QsPage::Bluetooth {
                            self.stop_bt_discovery_if_needed();
                        }
                        self.shade.qs.navigate(QsPage::Main);
                        let act = self.shade.sync_keyboard_mode();
                        return self.apply_shade_action(act);
                    }
                }
                self.close_shade()
            }

            Message::Toast(tmsg) => match tmsg {
                ToastMessage::OpenItem {
                    id,
                    desktop_entry,
                    app_name,
                    has_default_action,
                } => {
                    if has_default_action {
                        self.core.dispatch(CoreCommand::InvokeNotificationAction {
                            id,
                            action_key: "default".into(),
                        });
                    }
                    let target_entry = desktop_entry.to_ascii_lowercase();
                    let target_app = app_name.to_ascii_lowercase();
                    if let Some(win) = self.compositor.windows.iter().find(|w| {
                        let aid = w.app_id.to_ascii_lowercase();
                        (!target_entry.is_empty() && aid == target_entry)
                            || (!target_app.is_empty() && aid.contains(&target_app))
                    }) {
                        self.core.dispatch(CoreCommand::FocusWindow(win.id.clone()));
                    }
                    self.toasts.dismiss(id);
                    self.sync_toast_input_zone()
                }
                ToastMessage::Dismiss(id) => {
                    self.toasts.dismiss(id);
                    self.sync_toast_input_zone()
                }
                ToastMessage::InvokeAction { id, action_key } => {
                    self.toasts.dismiss(id);
                    self.core
                        .dispatch(CoreCommand::InvokeNotificationAction { id, action_key });
                    self.sync_toast_input_zone()
                }
                ToastMessage::StackHoverChanged(hovered) => {
                    self.toasts.set_stack_hovered(hovered);
                    self.sync_toast_input_zone()
                }
            },

            Message::Quit => {
                info!("shell: shutting down cleanly");
                std::process::exit(0);
            }
        }
    }

    fn handle_shade_message(&mut self, msg: ShadeMessage) -> Task<Message> {
        match msg {
            ShadeMessage::SurfaceConfigured => {
                self.shade.on_surface_configured();
                Task::none()
            }
            ShadeMessage::BackdropClicked => self.close_shade(),

            ShadeMessage::Keyboard(kmsg) => match kmsg {
                KeyboardShadeMessage::SwitchLayout(idx) => {
                    self.core.dispatch(CoreCommand::SwitchKeyboardLayout(idx));
                    Task::none()
                }
                KeyboardShadeMessage::OpenConfig => {
                    self.core.dispatch(CoreCommand::LauncherRunShell(
                        "zed ~/.config/umbriel/config.toml || xdg-open ~/.config/umbriel/config.toml"
                            .into(),
                    ));
                    self.close_shade()
                }
            },

            ShadeMessage::Calendar(cmsg) => {
                let today = self.now_local.date_naive();
                match cmsg {
                    CalendarShadeMessage::StepMonth(delta) => {
                        self.shade.calendar.step_month(delta);
                        Task::none()
                    }
                    CalendarShadeMessage::JumpToday => {
                        self.shade.calendar.jump_to_today();
                        Task::none()
                    }
                    CalendarShadeMessage::SelectDay(d) => {
                        self.shade.calendar.select_day(d, today);
                        Task::none()
                    }
                    CalendarShadeMessage::Refresh => {
                        self.core.dispatch(CoreCommand::CalendarRefresh);
                        Task::none()
                    }
                    CalendarShadeMessage::ToggleComposer => {
                        if !self.calendar.connected {
                            let ev = self.shade.calendar.build_new_event(today);
                            self.core.dispatch(CoreCommand::CalendarOpenCreate(ev));
                            return self.close_shade();
                        }
                        self.shade.calendar.composer_open = !self.shade.calendar.composer_open;
                        let act = self.shade.sync_keyboard_mode();
                        self.apply_shade_action(act)
                    }
                    CalendarShadeMessage::ComposerTitleChanged(s) => {
                        self.shade.calendar.ev_title = s;
                        Task::none()
                    }
                    CalendarShadeMessage::ComposerToggleAllDay(v) => {
                        self.shade.calendar.composer_all_day = v;
                        Task::none()
                    }
                    CalendarShadeMessage::ComposerStartChanged(s) => {
                        self.shade.calendar.ev_start = s;
                        Task::none()
                    }
                    CalendarShadeMessage::ComposerEndChanged(s) => {
                        self.shade.calendar.ev_end = s;
                        Task::none()
                    }
                    CalendarShadeMessage::ComposerLocationChanged(s) => {
                        self.shade.calendar.ev_location = s;
                        Task::none()
                    }
                    CalendarShadeMessage::SubmitEvent => {
                        let ev = self.shade.calendar.build_new_event(today);
                        if !ev.summary.is_empty() {
                            self.core.dispatch(CoreCommand::CalendarCreateEvent(ev));
                            self.shade.calendar.ev_title.clear();
                            self.shade.calendar.ev_location.clear();
                            self.shade.calendar.composer_open = false;
                            let act = self.shade.sync_keyboard_mode();
                            return self.apply_shade_action(act);
                        }
                        Task::none()
                    }
                    CalendarShadeMessage::OpenInGoogleCalendar => {
                        let ev = self.shade.calendar.build_new_event(today);
                        self.core.dispatch(CoreCommand::CalendarOpenCreate(ev));
                        self.shade.calendar.composer_open = false;
                        self.close_shade()
                    }
                }
            }

            ShadeMessage::Media(mmsg) => match mmsg {
                MediaShadeMessage::TogglePlay => {
                    self.shade.media.spawn_ripple();
                    self.core.dispatch(CoreCommand::MediaTogglePlay);
                    Task::none()
                }
                MediaShadeMessage::Prev => {
                    self.core.dispatch(CoreCommand::MediaPrev);
                    Task::none()
                }
                MediaShadeMessage::Next => {
                    self.core.dispatch(CoreCommand::MediaNext);
                    Task::none()
                }
                MediaShadeMessage::SeekFraction(f) => {
                    self.shade.media.on_user_seek(f, self.media.length_sec);
                    self.core.dispatch(CoreCommand::MediaSeekFraction(f as f64));
                    Task::none()
                }
                MediaShadeMessage::TogglePlayerMenu => {
                    self.shade.media.player_menu_open = !self.shade.media.player_menu_open;
                    Task::none()
                }
                MediaShadeMessage::SelectPlayer(bus) => {
                    self.shade.media.player_menu_open = false;
                    self.core.dispatch(CoreCommand::MediaSelectPlayer(bus));
                    Task::none()
                }
                MediaShadeMessage::FocusPlayer => {
                    self.core.dispatch(CoreCommand::MediaFocusPlayer);
                    self.close_shade()
                }
                MediaShadeMessage::OpenAudioMixer => self.open_or_toggle_shade(
                    ShadeKind::QuickSettings,
                    Some(QsPage::Audio),
                    None,
                    self.shade.output_key,
                    true,
                ),
                MediaShadeMessage::SetAppVolume(v) => {
                    let v64 = (v as f64).clamp(0.0, 1.5);
                    if let Some(st) = match_player_stream(&self.media, &self.audio.app_streams) {
                        let idx = st.index;
                        let was_muted = st.muted;
                        self.core.dispatch(CoreCommand::SetAppVolume(idx, v64));
                        if was_muted && v64 > 0.01 {
                            self.core.dispatch(CoreCommand::SetAppMute {
                                index: idx,
                                muted: false,
                            });
                        }
                    } else if self.media.volume.is_some() {
                        if v64 > 0.05 {
                            self.shade.media.saved_mpris_vol = v64;
                        }
                        self.core.dispatch(CoreCommand::MediaSetVolume(v64.clamp(0.0, 1.0)));
                    }
                    Task::none()
                }
                MediaShadeMessage::ToggleAppMute => {
                    if let Some(st) = match_player_stream(&self.media, &self.audio.app_streams) {
                        self.core.dispatch(CoreCommand::ToggleAppMute(st.index));
                    } else if let Some(mv) = self.media.volume {
                        if mv <= 0.005 {
                            let restore = self.shade.media.saved_mpris_vol.max(0.1);
                            self.core.dispatch(CoreCommand::MediaSetVolume(restore));
                        } else {
                            self.shade.media.saved_mpris_vol = mv.max(0.1);
                            self.core.dispatch(CoreCommand::MediaSetVolume(0.0));
                        }
                    }
                    Task::none()
                }
                MediaShadeMessage::ScrollAppVolume(delta) => {
                    if let Some(st) = match_player_stream(&self.media, &self.audio.app_streams) {
                        let max_v = if st.volume > 1.02 { 1.5 } else { 1.0 };
                        let next = (st.volume + delta as f64).clamp(0.0, max_v);
                        self.core.dispatch(CoreCommand::SetAppVolume(st.index, next));
                        if st.muted && next > 0.01 {
                            self.core.dispatch(CoreCommand::SetAppMute {
                                index: st.index,
                                muted: false,
                            });
                        }
                    } else if let Some(mv) = self.media.volume {
                        let next = (mv + delta as f64).clamp(0.0, 1.0);
                        self.core.dispatch(CoreCommand::MediaSetVolume(next));
                    }
                    Task::none()
                }
            },

            ShadeMessage::Notifications(nmsg) => match nmsg {
                NotificationsShadeMessage::ToggleGroup(key) => {
                    self.shade
                        .notifications
                        .toggle_group(&key, &self.notifications);
                    Task::none()
                }
                NotificationsShadeMessage::ToggleItemExpand(id) => {
                    self.shade
                        .notifications
                        .toggle_item(id, &self.notifications);
                    Task::none()
                }
                NotificationsShadeMessage::OpenItem {
                    id,
                    desktop_entry,
                    app_name,
                    has_default_action,
                } => {
                    if has_default_action {
                        self.core.dispatch(CoreCommand::InvokeNotificationAction {
                            id,
                            action_key: "default".into(),
                        });
                    }
                    let de_lo = desktop_entry.to_ascii_lowercase();
                    let app_lo = app_name.to_ascii_lowercase();
                    if let Some(win) = self.compositor.windows.iter().find(|w| {
                        let aid = w.app_id.to_ascii_lowercase();
                        (!de_lo.is_empty() && aid == de_lo)
                            || (!app_lo.is_empty() && aid.contains(&app_lo))
                    }) {
                        self.core.dispatch(CoreCommand::FocusWindow(win.id.clone()));
                    }
                    self.close_shade()
                }
                NotificationsShadeMessage::InvokeAction { id, action_key } => {
                    self.core
                        .dispatch(CoreCommand::InvokeNotificationAction { id, action_key });
                    self.close_shade()
                }
                NotificationsShadeMessage::DismissItem(id) => {
                    self.core.dispatch(CoreCommand::DismissNotification(id));
                    Task::none()
                }
                NotificationsShadeMessage::DismissGroup(ids) => {
                    for id in ids {
                        self.core.dispatch(CoreCommand::DismissNotification(id));
                    }
                    Task::none()
                }
                NotificationsShadeMessage::ClearAll => {
                    self.core.dispatch(CoreCommand::ClearAllNotifications);
                    Task::none()
                }
                NotificationsShadeMessage::ToggleDnd => {
                    self.core.dispatch(CoreCommand::ToggleDnd);
                    Task::none()
                }
                NotificationsShadeMessage::OpenQuickSettings => self.open_or_toggle_shade(
                    ShadeKind::QuickSettings,
                    Some(QsPage::Main),
                    None,
                    self.shade.output_key,
                    true,
                ),
                NotificationsShadeMessage::Scrolled {
                    offset_y,
                    viewport_h,
                    content_h,
                } => {
                    self.shade.notifications.on_scrolled(
                        offset_y,
                        viewport_h,
                        content_h,
                        &self.notifications,
                    );
                    Task::none()
                }
                NotificationsShadeMessage::ScrollShelfDown => {
                    let next_y = self.shade.notifications.next_shelf_scroll_y();
                    iced::widget::operation::scroll_to(
                        notif_scroll_id(),
                        iced::widget::scrollable::AbsoluteOffset {
                            x: Some(0.0),
                            y: Some(next_y),
                        },
                    )
                }
            },

            ShadeMessage::Qs(qmsg) => match qmsg {
                QsMessage::Navigate(page) => {
                    if self.shade.qs.page == QsPage::Bluetooth && page != QsPage::Bluetooth {
                        self.stop_bt_discovery_if_needed();
                    }
                    self.shade.qs.navigate(page);
                    self.shade.qs.wifi_pw_target = None;
                    self.shade.qs.hotspot_form_open = false;
                    if page == QsPage::Edit {
                        self.shade.qs.load_edit_from_config(&self.cfg);
                    }
                    let act = self.shade.sync_keyboard_mode();
                    self.apply_shade_action(act)
                }
                QsMessage::Back => {
                    if self.shade.qs.page == QsPage::Bluetooth {
                        self.stop_bt_discovery_if_needed();
                    }
                    self.shade.qs.navigate(QsPage::Main);
                    self.shade.qs.wifi_pw_target = None;
                    self.shade.qs.hotspot_form_open = false;
                    let act = self.shade.sync_keyboard_mode();
                    self.apply_shade_action(act)
                }
                QsMessage::OpenWallpapers => self.open_or_toggle_bottom_shade(
                    BottomShadeKind::Wallpapers,
                    self.shade.output_key,
                    true,
                ),
                QsMessage::OpenSettings => {
                    self.core.dispatch(CoreCommand::PresentSettingsWindow);
                    self.close_shade()
                }
                QsMessage::LockSession => {
                    self.core.dispatch(CoreCommand::SessionLock);
                    self.close_shade()
                }
                QsMessage::OpenPowerSession => self.open_or_toggle_bottom_shade(
                    BottomShadeKind::Session,
                    self.shade.output_key,
                    true,
                ),
                QsMessage::SetBrightness(v) => {
                    self.core.dispatch(CoreCommand::SetBacklight(v as f64));
                    Task::none()
                }
                QsMessage::SetVolume(v) => {
                    self.core.dispatch(CoreCommand::SetVolume(v as f64));
                    Task::none()
                }
                QsMessage::ToggleMute => {
                    self.core.dispatch(CoreCommand::ToggleMute);
                    Task::none()
                }
                QsMessage::SetMicVolume(v) => {
                    self.core.dispatch(CoreCommand::SetMicVolume(v as f64));
                    Task::none()
                }
                QsMessage::ToggleMicMute => {
                    self.core.dispatch(CoreCommand::ToggleMicMute);
                    Task::none()
                }
                QsMessage::ToggleDarkMode => {
                    self.core.dispatch(CoreCommand::ToggleDarkMode);
                    Task::none()
                }
                QsMessage::ToggleWifi => {
                    self.core.dispatch(CoreCommand::ToggleWifi);
                    Task::none()
                }
                QsMessage::ToggleBluetooth => {
                    self.core.dispatch(CoreCommand::ToggleBluetoothPower);
                    Task::none()
                }
                QsMessage::ToggleDnd => {
                    self.core.dispatch(CoreCommand::ToggleDnd);
                    Task::none()
                }
                QsMessage::CyclePowerProfile => {
                    self.core.dispatch(CoreCommand::CyclePowerProfile);
                    Task::none()
                }
                QsMessage::ToggleGameMode => {
                    self.core.dispatch(CoreCommand::DockToggleGameMode);
                    Task::none()
                }
                QsMessage::ToggleVisualizer => {
                    let next = !self.cfg.media.visualizer_enabled;
                    self.core.dispatch(CoreCommand::SetVisualizerEnabled(next));
                    Task::none()
                }
                QsMessage::ToggleNightLight => {
                    let next = !self.cfg.night_light.enabled;
                    let temp = self.cfg.night_light.temperature_k;
                    self.core.dispatch(CoreCommand::SetNightLight {
                        enabled: next,
                        temp_k: temp,
                    });
                    Task::none()
                }
                QsMessage::SetNightLightTemp(k) => {
                    self.core.dispatch(CoreCommand::SetNightLight {
                        enabled: true,
                        temp_k: k.clamp(2000, 6500),
                    });
                    Task::none()
                }
                QsMessage::ScanWifi => {
                    self.core.dispatch(CoreCommand::ScanWifi);
                    Task::none()
                }
                QsMessage::ClickWifiAp {
                    ap_path,
                    ssid,
                    secured,
                    known,
                    active,
                } => {
                    if active {
                        self.core.dispatch(CoreCommand::DisconnectWifi);
                    } else if secured && !known {
                        self.shade.qs.wifi_pw_target = Some((ap_path, ssid));
                        self.shade.qs.wifi_pw_input.clear();
                        let act = self.shade.sync_keyboard_mode();
                        return self.apply_shade_action(act);
                    } else {
                        self.core.dispatch(CoreCommand::ConnectWifi {
                            ap_path,
                            ssid,
                            password: None,
                        });
                    }
                    Task::none()
                }
                QsMessage::PromptWifiPassword { ap_path, ssid } => {
                    self.shade.qs.wifi_pw_target = Some((ap_path, ssid));
                    self.shade.qs.wifi_pw_input.clear();
                    let act = self.shade.sync_keyboard_mode();
                    self.apply_shade_action(act)
                }
                QsMessage::WifiPasswordChanged(s) => {
                    self.shade.qs.wifi_pw_input = s;
                    Task::none()
                }
                QsMessage::SubmitWifiPassword => {
                    if let Some((ap_path, ssid)) = self.shade.qs.wifi_pw_target.take() {
                        let pw = std::mem::take(&mut self.shade.qs.wifi_pw_input);
                        self.core.dispatch(CoreCommand::ConnectWifi {
                            ap_path,
                            ssid,
                            password: Some(pw),
                        });
                        let act = self.shade.sync_keyboard_mode();
                        return self.apply_shade_action(act);
                    }
                    Task::none()
                }
                QsMessage::CancelWifiPassword => {
                    self.shade.qs.wifi_pw_target = None;
                    self.shade.qs.wifi_pw_input.clear();
                    let act = self.shade.sync_keyboard_mode();
                    self.apply_shade_action(act)
                }
                QsMessage::ToggleHotspotForm => {
                    if self.network.hotspot_active {
                        self.core.dispatch(CoreCommand::StopHotspot);
                        return Task::none();
                    }
                    self.shade.qs.hotspot_form_open = !self.shade.qs.hotspot_form_open;
                    let act = self.shade.sync_keyboard_mode();
                    self.apply_shade_action(act)
                }
                QsMessage::HotspotSsidChanged(s) => {
                    self.shade.qs.hotspot_ssid_input = s;
                    Task::none()
                }
                QsMessage::HotspotPassChanged(s) => {
                    self.shade.qs.hotspot_pass_input = s;
                    Task::none()
                }
                QsMessage::StartHotspot => {
                    let ssid = self.shade.qs.hotspot_ssid_input.trim().to_string();
                    let pass = self.shade.qs.hotspot_pass_input.trim().to_string();
                    self.core.dispatch(CoreCommand::StartHotspot {
                        ssid: (!ssid.is_empty()).then_some(ssid),
                        password: (!pass.is_empty()).then_some(pass),
                    });
                    self.shade.qs.hotspot_form_open = false;
                    let act = self.shade.sync_keyboard_mode();
                    self.apply_shade_action(act)
                }
                QsMessage::StopHotspot => {
                    self.core.dispatch(CoreCommand::StopHotspot);
                    Task::none()
                }
                QsMessage::ToggleHotspotPassReveal => {
                    self.shade.qs.hotspot_pass_revealed = !self.shade.qs.hotspot_pass_revealed;
                    Task::none()
                }
                QsMessage::ToggleEthernet { device, connected } => {
                    self.core
                        .dispatch(CoreCommand::ToggleEthernet { device, connected });
                    Task::none()
                }
                QsMessage::ToggleBtDiscovery => {
                    let next = !self.bluetooth.discovering;
                    self.core.dispatch(CoreCommand::SetBluetoothDiscovery(next));
                    Task::none()
                }
                QsMessage::ConnectBt(path) => {
                    self.core.dispatch(CoreCommand::ConnectBluetooth(path));
                    Task::none()
                }
                QsMessage::DisconnectBt(path) => {
                    self.core.dispatch(CoreCommand::DisconnectBluetooth(path));
                    Task::none()
                }
                QsMessage::SetDefaultSink(name) => {
                    self.core.dispatch(CoreCommand::SetDefaultSink(name));
                    Task::none()
                }
                QsMessage::SetDefaultSource(name) => {
                    self.core.dispatch(CoreCommand::SetDefaultSource(name));
                    Task::none()
                }
                QsMessage::SetAppVolume(idx, v) => {
                    self.core
                        .dispatch(CoreCommand::SetAppVolume(idx, v as f64));
                    Task::none()
                }
                QsMessage::ToggleAppMute(idx) => {
                    self.core.dispatch(CoreCommand::ToggleAppMute(idx));
                    Task::none()
                }
                QsMessage::ToggleProfilesAccordion => {
                    self.shade.qs.profiles_expanded = !self.shade.qs.profiles_expanded;
                    Task::none()
                }
                QsMessage::SetCardProfile { card, profile } => {
                    self.core
                        .dispatch(CoreCommand::SetCardProfile { card, profile });
                    Task::none()
                }
                QsMessage::EditSelect(id) => {
                    self.shade.qs.edit_selected = Some(id);
                    Task::none()
                }
                QsMessage::EditDragStart => {
                    self.shade.qs.push_edit_undo();
                    Task::none()
                }
                QsMessage::EditReorder { id, target_idx } => {
                    if let Some(cur) = self.shade.qs.edit_tiles.iter().position(|x| x == &id) {
                        let dst = target_idx.min(self.shade.qs.edit_tiles.len().saturating_sub(1));
                        if cur != dst {
                            let item = self.shade.qs.edit_tiles.remove(cur);
                            self.shade.qs.edit_tiles.insert(dst, item);
                        }
                    }
                    Task::none()
                }
                QsMessage::EditDragEnd => {
                    self.core.dispatch(CoreCommand::SaveQsLayout {
                        tiles: self.shade.qs.edit_tiles.clone(),
                        spans: self.shade.qs.edit_spans.clone(),
                    });
                    Task::none()
                }
                QsMessage::EditSetSpan { id, span } => {
                    let sp = if span <= 1 { 1 } else { 2 };
                    let cur = self.shade.qs.edit_spans.get(&id).copied().unwrap_or(2);
                    if cur != sp {
                        self.shade.qs.push_edit_undo();
                        self.shade.qs.edit_spans.insert(id, sp);
                        self.core.dispatch(CoreCommand::SaveQsLayout {
                            tiles: self.shade.qs.edit_tiles.clone(),
                            spans: self.shade.qs.edit_spans.clone(),
                        });
                    }
                    Task::none()
                }
                QsMessage::EditRemove(id) => {
                    if self.shade.qs.edit_tiles.len() > 1
                        && let Some(idx) = self.shade.qs.edit_tiles.iter().position(|x| x == &id)
                    {
                        self.shade.qs.push_edit_undo();
                        self.shade.qs.edit_tiles.remove(idx);
                        self.shade.qs.edit_selected = if self.shade.qs.edit_tiles.is_empty() {
                            None
                        } else {
                            let next_idx = idx.min(self.shade.qs.edit_tiles.len() - 1);
                            self.shade.qs.edit_tiles.get(next_idx).cloned()
                        };
                        self.core.dispatch(CoreCommand::SaveQsLayout {
                            tiles: self.shade.qs.edit_tiles.clone(),
                            spans: self.shade.qs.edit_spans.clone(),
                        });
                    }
                    Task::none()
                }
                QsMessage::EditAdd(id) => {
                    if !self.shade.qs.edit_tiles.contains(&id) {
                        self.shade.qs.push_edit_undo();
                        self.shade.qs.edit_tiles.push(id.clone());
                        self.shade.qs.edit_spans.entry(id.clone()).or_insert(2);
                        self.shade.qs.edit_selected = Some(id);
                        self.core.dispatch(CoreCommand::SaveQsLayout {
                            tiles: self.shade.qs.edit_tiles.clone(),
                            spans: self.shade.qs.edit_spans.clone(),
                        });
                    }
                    Task::none()
                }
                QsMessage::EditUndo => {
                    if self.shade.qs.pop_edit_undo() {
                        self.core.dispatch(CoreCommand::SaveQsLayout {
                            tiles: self.shade.qs.edit_tiles.clone(),
                            spans: self.shade.qs.edit_spans.clone(),
                        });
                    }
                    Task::none()
                }
            },
        }
    }

    fn pick_emoji(&mut self, ch: String) -> Task<Message> {
        if ch.is_empty() {
            return Task::none();
        }
        self.core.emoji.record_recent(&ch);
        self.emoji_popup.last_picked_ch = ch.clone();
        self.emoji_popup.session_buffer.push_str(&ch);
        self.emoji_popup.badge_until = Some(Instant::now() + Duration::from_millis(1200));
        self.emoji_popup.refresh_results(&self.core.emoji);

        if self.emoji_popup.results.has_wtype {
            // Yield keyboard focus briefly so `wtype` pastes into the underlying app cleanly
            expd_core::emoji::prepare_paste(&ch, &self.core.clipboard);
            expd_core::emoji::type_emoji(&ch, &self.core.clipboard);
            self.emoji_popup.focus_restore_at = Some(Instant::now() + Duration::from_millis(85));
            if let Some(id) = self.emoji_popup.surface_id {
                return PlatformSurface::set_keyboard_focus(id, KeyboardFocus::None);
            }
        } else {
            self.core.dispatch(CoreCommand::ClipboardCopyText(
                self.emoji_popup.session_buffer.clone(),
            ));
        }
        Task::none()
    }

    fn handle_bottom_shade_message(&mut self, msg: BottomShadeMessage) -> Task<Message> {
        match msg {
            BottomShadeMessage::SurfaceConfigured => {
                self.bottom_shade.on_surface_configured();
                if self.bottom_shade.active == Some(BottomShadeKind::Launcher) {
                    return iced::widget::operation::focus(launcher_search_id());
                }
                Task::none()
            }
            BottomShadeMessage::BackdropClicked => self.close_bottom_shade(),

            BottomShadeMessage::Session(SessionOverlayMessage::Run(action)) => {
                let close = self.close_bottom_shade();
                match action {
                    SessionAction::Lock => self.core.dispatch(CoreCommand::SessionLock),
                    SessionAction::Suspend => self.core.dispatch(CoreCommand::SessionSuspend),
                    SessionAction::Reboot => self.core.dispatch(CoreCommand::SessionReboot),
                    SessionAction::PowerOff => self.core.dispatch(CoreCommand::SessionPoweroff),
                }
                close
            }

            BottomShadeMessage::Wallpapers(wmsg) => match wmsg {
                WallpaperPickerMessage::Apply(path) => {
                    self.core.dispatch(CoreCommand::WallpaperApply(path));
                    Task::none()
                }
                WallpaperPickerMessage::ToggleAnimate => {
                    self.core.dispatch(CoreCommand::WallpaperToggleAnimate);
                    Task::none()
                }
                WallpaperPickerMessage::ToggleAutoRotate => {
                    self.core.dispatch(CoreCommand::WallpaperToggleAutoRotate);
                    Task::none()
                }
                WallpaperPickerMessage::Random => {
                    self.core.dispatch(CoreCommand::WallpaperRandom);
                    Task::none()
                }
                WallpaperPickerMessage::Refresh => {
                    self.core.dispatch(CoreCommand::WallpaperRefresh);
                    self.queue_wallpaper_thumb_batch()
                }
                WallpaperPickerMessage::Scrolled {
                    offset_y,
                    viewport_h,
                } => {
                    self.bottom_shade.wallpapers.scroll_y = offset_y.max(0.0);
                    if viewport_h > 40.0 {
                        self.bottom_shade.wallpapers.viewport_h = viewport_h;
                    }
                    self.queue_wallpaper_thumb_batch()
                }
            },

            BottomShadeMessage::Launcher(lmsg) => match lmsg {
                LauncherMessage::QueryChanged(q) => {
                    self.bottom_shade.launcher.query = q;
                    self.bottom_shade.launcher.search_scroll_y = 0.0;
                    let trimmed = self.bottom_shade.launcher.trimmed_query().to_string();
                    if !trimmed.is_empty() && !trimmed.starts_with('>') && !trimmed.starts_with('?')
                    {
                        let eval = self.core.eval_launcher(&trimmed);
                        self.bottom_shade.launcher.eval_query = trimmed;
                        self.bottom_shade.launcher.eval_result = Some(eval);
                    } else {
                        self.bottom_shade.launcher.eval_query.clear();
                        self.bottom_shade.launcher.eval_result = None;
                    }
                    self.bottom_shade
                        .launcher
                        .rebuild_search(&self.apps, &self.cfg);
                    Task::none()
                }
                LauncherMessage::ClearQuery => {
                    self.bottom_shade.launcher.query.clear();
                    self.bottom_shade.launcher.eval_query.clear();
                    self.bottom_shade.launcher.eval_result = None;
                    self.bottom_shade.launcher.search_items.clear();
                    self.bottom_shade.launcher.selected_idx = 0;
                    self.bottom_shade.launcher.scroll_y = 0.0;
                    self.bottom_shade.launcher.search_scroll_y = 0.0;
                    self.bottom_shade.launcher.sync_anim_targets();
                    let scroll_id = if self.bottom_shade.launcher.list_view_mode {
                        launcher_list_scroll_id()
                    } else {
                        launcher_scroll_id()
                    };
                    Task::batch([
                        iced::widget::operation::scroll_to(
                            scroll_id,
                            iced::widget::scrollable::AbsoluteOffset {
                                x: Some(0.0),
                                y: Some(0.0),
                            },
                        ),
                        iced::widget::operation::focus(launcher_search_id()),
                    ])
                }
                LauncherMessage::SelectCategory(cat) => {
                    self.bottom_shade.launcher.active_category = cat;
                    self.bottom_shade.launcher.selected_idx = 0;
                    self.bottom_shade.launcher.scroll_y = 0.0;
                    self.bottom_shade
                        .launcher
                        .rebuild_browse(&self.apps, &self.cfg);
                    let scroll_id = if self.bottom_shade.launcher.list_view_mode {
                        launcher_list_scroll_id()
                    } else {
                        launcher_scroll_id()
                    };
                    Task::batch([
                        iced::widget::operation::scroll_to(
                            scroll_id,
                            iced::widget::scrollable::AbsoluteOffset {
                                x: Some(0.0),
                                y: Some(0.0),
                            },
                        ),
                        iced::widget::operation::focus(launcher_search_id()),
                    ])
                }
                LauncherMessage::HoverIndex(idx) => {
                    if self.bottom_shade.launcher.selected_idx != idx {
                        self.bottom_shade.launcher.selected_idx = idx;
                        self.bottom_shade.launcher.sync_anim_targets();
                    }
                    Task::none()
                }
                LauncherMessage::ActivateIndex { index, shift } => {
                    self.bottom_shade.launcher.selected_idx = index;
                    self.execute_launcher_selected(shift)
                }
                LauncherMessage::ActivateSelected { shift } => {
                    self.execute_launcher_selected(shift)
                }
                LauncherMessage::AppRightClicked {
                    app_id,
                    pinned,
                    anchor_x,
                } => {
                    let out = self.bottom_shade.output_key;
                    self.open_dock_app_menu(app_id, pinned, Vec::new(), anchor_x, out)
                }
                LauncherMessage::QuickCommand(cid) => self.execute_launcher_system_command(&cid),
                LauncherMessage::Scrolled {
                    offset_y,
                    viewport_h,
                } => {
                    self.bottom_shade.launcher.scroll_y = offset_y.max(0.0);
                    if viewport_h > 40.0 {
                        self.bottom_shade.launcher.viewport_h = viewport_h;
                    }
                    Task::none()
                }
                LauncherMessage::SearchScrolled {
                    offset_y,
                    viewport_h,
                } => {
                    self.bottom_shade.launcher.search_scroll_y = offset_y.max(0.0);
                    if viewport_h > 40.0 {
                        self.bottom_shade.launcher.search_viewport_h = viewport_h;
                    }
                    Task::none()
                }
            },
        }
    }

    fn execute_launcher_selected(&mut self, shift_held: bool) -> Task<Message> {
        let Some(row) = self.bottom_shade.launcher.selected_row().cloned() else {
            return Task::none();
        };
        match row.kind {
            LauncherRowKind::App => {
                let close = self.close_bottom_shade();
                self.core.dispatch(CoreCommand::LauncherLaunch {
                    app_id: row.item_id,
                    desktop_path: None,
                });
                close
            }
            LauncherRowKind::Shell => {
                if row.value.is_empty() {
                    return Task::none();
                }
                let close = self.close_bottom_shade();
                if shift_held {
                    self.core
                        .dispatch(CoreCommand::LauncherRunTerminal(row.value));
                } else {
                    self.core.dispatch(CoreCommand::LauncherRunShell(row.value));
                }
                close
            }
            LauncherRowKind::Url => {
                if row.url.is_empty() {
                    return Task::none();
                }
                let close = self.close_bottom_shade();
                self.core.dispatch(CoreCommand::LauncherOpenUrl(row.url));
                close
            }
            LauncherRowKind::BangSuggest => {
                self.bottom_shade.launcher.query = row.value.clone();
                self.bottom_shade.launcher.search_scroll_y = 0.0;
                let trimmed = self.bottom_shade.launcher.trimmed_query().to_string();
                let eval = self.core.eval_launcher(&trimmed);
                self.bottom_shade.launcher.eval_query = trimmed;
                self.bottom_shade.launcher.eval_result = Some(eval);
                self.bottom_shade
                    .launcher
                    .rebuild_search(&self.apps, &self.cfg);
                Task::batch([
                    iced::widget::operation::focus(launcher_search_id()),
                    iced::widget::operation::move_cursor_to_end(launcher_search_id()),
                ])
            }
            LauncherRowKind::Calc => {
                if row.value.is_empty() {
                    return Task::none();
                }
                self.core
                    .dispatch(CoreCommand::ClipboardCopyText(row.value));
                self.close_bottom_shade()
            }
            LauncherRowKind::Cmd => self.execute_launcher_system_command(&row.item_id),
        }
    }

    fn execute_launcher_system_command(&mut self, cid: &str) -> Task<Message> {
        match cid {
            "cmd:settings" => {
                self.core.dispatch(CoreCommand::PresentSettingsWindow);
                self.close_bottom_shade()
            }
            "cmd:wallpapers" => self.open_or_toggle_bottom_shade(
                BottomShadeKind::Wallpapers,
                self.bottom_shade.output_key,
                true,
            ),
            "cmd:session" => self.open_or_toggle_bottom_shade(
                BottomShadeKind::Session,
                self.bottom_shade.output_key,
                true,
            ),
            "cmd:qs" => self.open_or_toggle_shade(
                ShadeKind::QuickSettings,
                None,
                None,
                self.bottom_shade.output_key,
                true,
            ),
            "cmd:notifications" => self.open_or_toggle_shade(
                ShadeKind::Notifications,
                None,
                None,
                self.bottom_shade.output_key,
                true,
            ),
            "cmd:media" => self.open_or_toggle_shade(
                ShadeKind::Media,
                None,
                None,
                self.bottom_shade.output_key,
                true,
            ),
            "cmd:calendar" => self.open_or_toggle_shade(
                ShadeKind::Calendar,
                None,
                None,
                self.bottom_shade.output_key,
                true,
            ),
            "cmd:screenshot" => self.open_capture(CaptureMode::Screenshot),
            "cmd:record" => {
                if self.core.snapshots.recording.borrow().active {
                    self.core.dispatch(CoreCommand::StopRecording);
                    self.close_bottom_shade()
                } else {
                    self.open_capture(CaptureMode::Record)
                }
            }
            "cmd:colorpicker" => self.open_capture(CaptureMode::ColorPicker),
            "cmd:dnd" => {
                self.core.dispatch(CoreCommand::ToggleDnd);
                self.close_bottom_shade()
            }
            "cmd:dock" => {
                let next = match self.cfg.dock.mode.as_str() {
                    "popup" => "always",
                    "always" => "off",
                    _ => "popup",
                };
                self.core.dispatch(CoreCommand::DockSetMode(next.into()));
                self.close_bottom_shade()
            }
            "cmd:lock" => {
                self.core.dispatch(CoreCommand::SessionLock);
                self.close_bottom_shade()
            }
            "cmd:suspend" => {
                self.core.dispatch(CoreCommand::SessionSuspend);
                self.close_bottom_shade()
            }
            "cmd:reboot" => {
                self.core.dispatch(CoreCommand::SessionReboot);
                self.close_bottom_shade()
            }
            "cmd:poweroff" => {
                self.core.dispatch(CoreCommand::SessionPoweroff);
                self.close_bottom_shade()
            }
            _ => self.close_bottom_shade(),
        }
    }

    fn handle_overlay_key(
        &mut self,
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
        text: Option<String>,
        captured: bool,
    ) -> Task<Message> {
        use iced::keyboard::{Key, key::Named};

        let typed_char = || -> Option<char> {
            if captured || modifiers.control() || modifiers.alt() || modifiers.logo() {
                return None;
            }
            let raw = text.as_deref().or_else(|| match &key {
                Key::Character(s) => Some(s.as_str()),
                _ => None,
            })?;
            raw.chars().next().filter(|c| !c.is_control())
        };

        if self.bottom_shade.is_open() {
            match self.bottom_shade.active {
                Some(BottomShadeKind::Session) => {
                    if let Key::Character(ref ch) = key {
                        let s = ch.to_ascii_lowercase();
                        let act = match s.as_str() {
                            "1" | "l" => Some(SessionAction::Lock),
                            "2" | "s" => Some(SessionAction::Suspend),
                            "3" | "r" => Some(SessionAction::Reboot),
                            "4" | "p" => Some(SessionAction::PowerOff),
                            _ => None,
                        };
                        if let Some(a) = act {
                            return self.handle_bottom_shade_message(BottomShadeMessage::Session(
                                SessionOverlayMessage::Run(a),
                            ));
                        }
                    }
                }
                Some(BottomShadeKind::Launcher) => {
                    let active_scroll_id = |l: &crate::views::bottom::launcher::LauncherState| {
                        if l.is_search_mode() {
                            launcher_search_scroll_id()
                        } else if l.list_view_mode {
                            launcher_list_scroll_id()
                        } else {
                            launcher_scroll_id()
                        }
                    };
                    match key {
                        Key::Named(Named::ArrowDown) => {
                            self.bottom_shade.launcher.move_selection_vertical(1);
                            if let Some(y) = self.bottom_shade.launcher.ensure_selected_visible() {
                                let id = active_scroll_id(&self.bottom_shade.launcher);
                                return iced::widget::operation::scroll_to(
                                    id,
                                    iced::widget::scrollable::AbsoluteOffset {
                                        x: Some(0.0),
                                        y: Some(y),
                                    },
                                );
                            }
                        }
                        Key::Named(Named::ArrowUp) => {
                            self.bottom_shade.launcher.move_selection_vertical(-1);
                            if let Some(y) = self.bottom_shade.launcher.ensure_selected_visible() {
                                let id = active_scroll_id(&self.bottom_shade.launcher);
                                return iced::widget::operation::scroll_to(
                                    id,
                                    iced::widget::scrollable::AbsoluteOffset {
                                        x: Some(0.0),
                                        y: Some(y),
                                    },
                                );
                            }
                        }
                        Key::Named(Named::ArrowRight)
                            if self.bottom_shade.launcher.query.is_empty() =>
                        {
                            self.bottom_shade.launcher.move_selection_horizontal(1);
                            if let Some(y) = self.bottom_shade.launcher.ensure_selected_visible() {
                                let id = active_scroll_id(&self.bottom_shade.launcher);
                                return iced::widget::operation::scroll_to(
                                    id,
                                    iced::widget::scrollable::AbsoluteOffset {
                                        x: Some(0.0),
                                        y: Some(y),
                                    },
                                );
                            }
                        }
                        Key::Named(Named::ArrowLeft)
                            if self.bottom_shade.launcher.query.is_empty() =>
                        {
                            self.bottom_shade.launcher.move_selection_horizontal(-1);
                            if let Some(y) = self.bottom_shade.launcher.ensure_selected_visible() {
                                let id = active_scroll_id(&self.bottom_shade.launcher);
                                return iced::widget::operation::scroll_to(
                                    id,
                                    iced::widget::scrollable::AbsoluteOffset {
                                        x: Some(0.0),
                                        y: Some(y),
                                    },
                                );
                            }
                        }
                        Key::Named(Named::Tab) if !self.bottom_shade.launcher.is_search_mode() => {
                            self.bottom_shade.launcher.list_view_mode =
                                !self.bottom_shade.launcher.list_view_mode;
                            self.bottom_shade.launcher.scroll_y = 0.0;
                            self.bottom_shade.launcher.sync_anim_targets();
                            let target_y = self
                                .bottom_shade
                                .launcher
                                .ensure_selected_visible()
                                .unwrap_or(0.0);
                            let id = active_scroll_id(&self.bottom_shade.launcher);
                            return iced::widget::operation::scroll_to(
                                id,
                                iced::widget::scrollable::AbsoluteOffset {
                                    x: Some(0.0),
                                    y: Some(target_y),
                                },
                            );
                        }
                        Key::Named(Named::Enter) if modifiers.shift() => {
                            return self.execute_launcher_selected(true);
                        }
                        Key::Named(Named::Enter) if !captured => {
                            return self.execute_launcher_selected(false);
                        }
                        Key::Named(Named::Backspace)
                            if !captured
                                && !modifiers.control()
                                && !modifiers.alt()
                                && !modifiers.logo() =>
                        {
                            let mut next = self.bottom_shade.launcher.query.clone();
                            next.pop();
                            let _ = self.handle_bottom_shade_message(
                                BottomShadeMessage::Launcher(LauncherMessage::QueryChanged(next)),
                            );
                            return Task::batch([
                                iced::widget::operation::focus(launcher_search_id()),
                                iced::widget::operation::move_cursor_to_end(launcher_search_id()),
                            ]);
                        }
                        _ => {
                            if let Some(ch) = typed_char() {
                                let mut next = self.bottom_shade.launcher.query.clone();
                                next.push(ch);
                                let _ = self.handle_bottom_shade_message(
                                    BottomShadeMessage::Launcher(LauncherMessage::QueryChanged(
                                        next,
                                    )),
                                );
                                return Task::batch([
                                    iced::widget::operation::focus(launcher_search_id()),
                                    iced::widget::operation::move_cursor_to_end(
                                        launcher_search_id(),
                                    ),
                                ]);
                            }
                        }
                    }
                }
                _ => {}
            }
            return Task::none();
        }

        if self.clipboard_popup.is_open() {
            match key {
                Key::Named(Named::ArrowDown) => {
                    self.clipboard_popup
                        .move_selection(1, &self.clipboard_entries);
                }
                Key::Named(Named::ArrowUp) => {
                    self.clipboard_popup
                        .move_selection(-1, &self.clipboard_entries);
                }
                Key::Named(Named::Enter) if !captured => {
                    let idx = self.clipboard_popup.selected_idx;
                    let id = self
                        .clipboard_popup
                        .filtered(&self.clipboard_entries)
                        .get(idx)
                        .map(|e| e.id.clone());
                    if let Some(id) = id {
                        self.core.dispatch(CoreCommand::ClipboardPick(id));
                    }
                    let act = self.clipboard_popup.close();
                    return self.apply_clipboard_action(act);
                }
                Key::Named(Named::Backspace)
                    if !captured
                        && !modifiers.control()
                        && !modifiers.alt()
                        && !modifiers.logo() =>
                {
                    self.clipboard_popup.query.pop();
                    self.clipboard_popup.selected_idx = 0;
                    return Task::batch([
                        iced::widget::operation::focus(clipboard_search_id()),
                        iced::widget::operation::move_cursor_to_end(clipboard_search_id()),
                    ]);
                }
                _ => {
                    if let Some(ch) = typed_char() {
                        self.clipboard_popup.query.push(ch);
                        self.clipboard_popup.selected_idx = 0;
                        return Task::batch([
                            iced::widget::operation::focus(clipboard_search_id()),
                            iced::widget::operation::move_cursor_to_end(clipboard_search_id()),
                        ]);
                    }
                }
            }
            return Task::none();
        }

        if self.emoji_popup.is_open() {
            let mut moved = false;
            match key {
                Key::Named(Named::ArrowDown) => {
                    self.emoji_popup.move_selection_vertical(1);
                    moved = true;
                }
                Key::Named(Named::ArrowUp) => {
                    self.emoji_popup.move_selection_vertical(-1);
                    moved = true;
                }
                Key::Named(Named::ArrowRight) if self.emoji_popup.query.is_empty() => {
                    self.emoji_popup.move_selection_horizontal(1);
                    moved = true;
                }
                Key::Named(Named::ArrowLeft) if self.emoji_popup.query.is_empty() => {
                    self.emoji_popup.move_selection_horizontal(-1);
                    moved = true;
                }
                Key::Named(Named::Enter) if !captured => {
                    if let Some((ch, _, _)) = self.emoji_popup.selected_emoji() {
                        return self.pick_emoji(ch);
                    }
                }
                Key::Named(Named::Backspace)
                    if !captured
                        && !modifiers.control()
                        && !modifiers.alt()
                        && !modifiers.logo() =>
                {
                    self.emoji_popup.query.pop();
                    self.emoji_popup.selected_idx = 0;
                    self.emoji_popup.scroll_y = 0.0;
                    self.emoji_popup.refresh_results(&self.core.emoji);
                    return Task::batch([
                        iced::widget::operation::focus(emoji_search_id()),
                        iced::widget::operation::move_cursor_to_end(emoji_search_id()),
                    ]);
                }
                _ => {
                    if let Some(ch) = typed_char() {
                        self.emoji_popup.query.push(ch);
                        self.emoji_popup.selected_idx = 0;
                        self.emoji_popup.scroll_y = 0.0;
                        self.emoji_popup.refresh_results(&self.core.emoji);
                        return Task::batch([
                            iced::widget::operation::focus(emoji_search_id()),
                            iced::widget::operation::move_cursor_to_end(emoji_search_id()),
                        ]);
                    }
                }
            }
            if moved
                && let Some(y) = self.emoji_popup.ensure_selected_visible()
            {
                return iced::widget::operation::scroll_to(
                    emoji_scroll_id(),
                    iced::widget::scrollable::AbsoluteOffset {
                        x: Some(0.0),
                        y: Some(y),
                    },
                );
            }
        }
        Task::none()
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
                self.tooltip.hide(true);
                let mut tasks = vec![self.close_shade(), self.close_bottom_shade()];
                if self.context_menu.is_open() {
                    let act = self.context_menu.close();
                    tasks.push(self.apply_context_menu_action(act));
                }
                if self.clipboard_popup.is_open() {
                    let act = self.clipboard_popup.close();
                    tasks.push(self.apply_clipboard_action(act));
                }
                if self.emoji_popup.is_open() {
                    let act = self.emoji_popup.close();
                    tasks.push(self.apply_emoji_action(act));
                }
                if self.capture.is_open() {
                    let eff = self.capture.finish_close();
                    tasks.push(self.apply_capture_effect(eff));
                }
                Task::batch(tasks)
            }
            ["screenshot"] | ["toggle", "screenshot"] => {
                self.open_capture(CaptureMode::Screenshot)
            }
            ["record"] | ["toggle", "record"] => {
                if self.core.snapshots.recording.borrow().active {
                    self.core.dispatch(CoreCommand::StopRecording);
                    Task::none()
                } else {
                    self.open_capture(CaptureMode::Record)
                }
            }
            ["stop-record"] => {
                self.core.dispatch(CoreCommand::StopRecording);
                Task::none()
            }
            ["colorpicker"] | ["toggle", "colorpicker"] | ["color"] => {
                self.open_capture(CaptureMode::ColorPicker)
            }
            ["test-notification"] => {
                self.core.dispatch(CoreCommand::SendTestNotification);
                Task::none()
            }
            ["launcher"] | ["toggle", "launcher"] => {
                self.open_or_toggle_bottom_shade(BottomShadeKind::Launcher, None, false)
            }
            ["wallpapers"] | ["toggle", "wallpapers"] => {
                self.open_or_toggle_bottom_shade(BottomShadeKind::Wallpapers, None, false)
            }
            ["session"] | ["toggle", "session"] => {
                self.open_or_toggle_bottom_shade(BottomShadeKind::Session, None, false)
            }
            ["clipboard"] | ["toggle", "clipboard"] => self.toggle_clipboard_popup(),
            ["emoji"] | ["toggle", "emoji"] => self.toggle_emoji_popup(),
            ["dock"] | ["toggle", "dock"] => {
                let next = match self.cfg.dock.mode.as_str() {
                    "popup" => "always",
                    "always" => "off",
                    _ => "popup",
                };
                self.core.dispatch(CoreCommand::DockSetMode(next.into()));
                Task::none()
            }
            ["dock-mode", mode] => {
                self.core
                    .dispatch(CoreCommand::DockSetMode((*mode).to_string()));
                Task::none()
            }
            ["game-mode"] | ["gamemode"] | ["toggle", "game-mode"] | ["toggle", "gamemode"] => {
                self.core.dispatch(CoreCommand::DockToggleGameMode);
                Task::none()
            }
            ["toggle", target] => {
                if let Some(kind) = ShadeKind::from_name(target) {
                    return self.open_or_toggle_shade(kind, None, None, None, false);
                }
                if let Some(kind) = BottomShadeKind::from_name(target) {
                    return self.open_or_toggle_bottom_shade(kind, None, false);
                }
                Task::none()
            }
            ["qs", sub] => {
                let page = match sub.to_ascii_lowercase().as_str() {
                    "wifi" | "network" => QsPage::Wifi,
                    "bluetooth" | "bt" => QsPage::Bluetooth,
                    "audio" | "sound" | "mixer" => QsPage::Audio,
                    "nightlight" | "night-light" => QsPage::NightLight,
                    "edit" => QsPage::Edit,
                    _ => QsPage::Main,
                };
                self.open_or_toggle_shade(ShadeKind::QuickSettings, Some(page), None, None, true)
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

        if self.capture.owns_surface(id) {
            return self
                .capture
                .view_for_surface(id, &self.cfg, ui_theme)
                .map(Message::Capture);
        }
        if self.recording_pill.surface_id == Some(id) {
            return self
                .recording_pill
                .view(ui_theme)
                .map(Message::RecordingPill);
        }
        if self.osd.surface_id == Some(id) {
            return self.osd.view(ui_theme);
        }
        if self.toasts.surface_id == Some(id) {
            return self
                .toasts
                .view(ui_theme, &self.icon_cache)
                .map(Message::Toast);
        }
        if self.tooltip.surface_id == Some(id) {
            return self.tooltip.view(ui_theme, self.motion_scale());
        }
        if self.context_menu.surface_id == Some(id) {
            return self
                .context_menu
                .view(ui_theme, &self.icon_cache, self.motion_scale())
                .map(Message::ContextMenu);
        }
        if self.clipboard_popup.surface_id == Some(id) {
            return clipboard::view(&self.clipboard_popup, &self.clipboard_entries, ui_theme)
                .map(Message::ClipboardPopup);
        }
        if self.emoji_popup.surface_id == Some(id) {
            return emoji::view(&self.emoji_popup, ui_theme).map(Message::EmojiPopup);
        }
        if self.bottom_shade.surface_id == Some(id) {
            let ctx = BottomShadeContext {
                state: &self.bottom_shade,
                cfg: &self.cfg,
                theme: ui_theme,
                apps: &self.apps,
                wallpaper: &self.wallpaper_state,
                icon_cache: &self.icon_cache,
                motion_scale: self.motion_scale(),
            };
            return bottom::view(&ctx).map(Message::BottomShade);
        }
        for (&out_key, inst) in &self.docks {
            if inst.surface_id == id {
                let ctx = DockContext {
                    output_key: out_key,
                    inst,
                    shared: &self.dock_shared,
                    cfg: &self.cfg,
                    theme: ui_theme,
                    compositor: &self.compositor,
                    apps: &self.apps,
                    icon_cache: &self.icon_cache,
                    side_by_side: self.core.side_by_side,
                    motion_scale: self.motion_scale(),
                };
                return dock::view(&ctx).map(Message::Dock);
            }
        }
        if self.shade.surface_id == Some(id) {
            let ctx = TopShadeContext {
                state: &self.shade,
                cfg: &self.cfg,
                theme: ui_theme,
                compositor: &self.compositor,
                audio: &self.audio,
                backlight: &self.backlight,
                media: &self.media,
                network: &self.network,
                bluetooth: &self.bluetooth,
                power: &self.power,
                battery: &self.battery,
                notifications: &self.notifications,
                dnd: self.dnd,
                calendar: &self.calendar,
                memory: self.memory,
                icon_cache: &self.icon_cache,
                now_local: self.now_local,
                from_bottom: self.core.side_by_side || self.cfg.bar.position == "bottom",
                motion_scale: self.motion_scale(),
            };
            return shades::view(&ctx).map(Message::Shade);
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
            notif_count: self.notifications.len(),
            dnd: self.dnd,
            memory: self.memory,
            apps: &self.apps,
            icon_cache: &self.icon_cache,
            active_shade: self.shade.active_bar_id(),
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
            Subscription::run_with(CoreSub(17, Arc::clone(c)), power_stream),
            Subscription::run_with(CoreSub(9, Arc::clone(c)), battery_stream),
            Subscription::run_with(CoreSub(10, Arc::clone(c)), wallpaper_stream),
            Subscription::run_with(CoreSub(11, Arc::clone(c)), notifications_stream),
            Subscription::run_with(CoreSub(12, Arc::clone(c)), dnd_stream),
            Subscription::run_with(CoreSub(13, Arc::clone(c)), tray_stream),
            Subscription::run_with(CoreSub(18, Arc::clone(c)), calendar_stream),
            Subscription::run_with(CoreSub(14, Arc::clone(c)), apps_stream),
            Subscription::run_with(CoreSub(19, Arc::clone(c)), clipboard_stream),
            Subscription::run_with(CoreSub(20, Arc::clone(c)), recording_stream),
            Subscription::run_with(CoreSub(15, Arc::clone(c)), memory_stream),
            Subscription::run_with(CoreSub(16, Arc::clone(c)), signal_stream),
            Subscription::run_with(
                self.cfg.bar.clock_show_seconds || self.shade.active == Some(ShadeKind::Calendar),
                clock_stream,
            ),
            window::open_events().map(Message::WindowOpened),
        ];

        if self.shade.is_open()
            || self.context_menu.is_open()
            || self.bottom_shade.is_open()
            || self.clipboard_popup.is_open()
            || self.emoji_popup.is_open()
            || self.capture.is_open()
        {
            subs.push(iced::event::listen_with(|ev, status, _id| match ev {
                iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(mods)) => {
                    Some(Message::ModifiersChanged(mods))
                }
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    ..
                }) => Some(Message::EscapePressed),
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key,
                    modifiers,
                    text,
                    ..
                }) => Some(Message::KeyPressed {
                    key,
                    modifiers,
                    text: text.map(|s| s.to_string()),
                    captured: status == iced::event::Status::Captured,
                }),
                _ => None,
            }));
        }

        // Wake overlay timer ONLY while an OSD, toast, tooltip, dock hide grace, emoji, or capture timer is pending.
        if self.osd.hide_deadline().is_some()
            || self.toasts.next_deadline().is_some()
            || self.tooltip.has_pending_timer()
            || self.emoji_popup.has_pending_timer()
            || self.capture.has_pending_timer()
            || self.docks.values().any(DockInstanceState::has_pending_timer)
        {
            subs.push(iced::time::every(Duration::from_millis(50)).map(|_| Message::OverlayTimerTick));
        }

        // Frame driver ONLY while springs or wallpaper transitions are active (0% idle CPU!).
        // Using an 8ms timer avoids the `window::frames()` registration race on Wayland layer surfaces
        // where the first redraw fires before the subscription attaches and animations stall.
        if self.has_active_animations() {
            subs.push(iced::time::every(Duration::from_millis(8)).map(Message::FrameTick));
        } else if !self.core.side_by_side
            && self
                .wallpaper
                .has_animated_gif(self.wallpaper_state.animate, self.is_wallpaper_paused())
        {
            let ms = self.wallpaper.gif_frame_interval_ms();
            subs.push(iced::time::every(Duration::from_millis(ms)).map(Message::GifFrameTick));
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

fn open_dock_task(
    id: window::Id,
    output: OutputTarget,
    cfg: &ShellConfig,
    side_by_side: bool,
    suppressed: bool,
    zone: Option<InputRect>,
) -> Task<Message> {
    let is_popup = cfg.dock.mode == "popup";
    let h = if is_popup {
        DOCK_POPUP_SURFACE_H
    } else {
        DOCK_ALWAYS_SURFACE_H
    };
    let exclusive = if !side_by_side && cfg.dock.mode == "always" && !suppressed {
        DOCK_ALWAYS_SURFACE_H as i32
    } else {
        -1
    };
    let input_zones = zone.map(|r| {
        if r.width <= 0 || r.height <= 0 {
            Vec::new()
        } else {
            vec![r]
        }
    });
    PlatformSurface::open_layer(LayerSurfaceSpec {
        id,
        namespace: "expd-dock".into(),
        layer: SurfaceLayer::Overlay,
        output,
        anchors: EdgeAnchors {
            top: false,
            bottom: true,
            left: true,
            right: true,
        },
        size: Some((None, Some(h))),
        exclusive_zone: exclusive,
        margins: SurfaceMargins {
            bottom: if side_by_side { 34 } else { 0 },
            ..Default::default()
        },
        keyboard: KeyboardFocus::None,
        input_zones,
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
watch_stream!(power_stream, power, Message::PowerUpdated);
watch_stream!(battery_stream, battery, Message::BatteryUpdated);
watch_stream!(wallpaper_stream, wallpaper, Message::WallpaperUpdated);
watch_stream!(notifications_stream, notifications, Message::NotificationsUpdated);
watch_stream!(dnd_stream, dnd, Message::DndUpdated);
watch_stream!(tray_stream, tray, Message::TrayUpdated);
watch_stream!(calendar_stream, calendar, Message::CalendarUpdated);
watch_stream!(apps_stream, apps, Message::AppsUpdated);
watch_stream!(clipboard_stream, clipboard, Message::ClipboardUpdated);
watch_stream!(recording_stream, recording, Message::RecordingUpdated);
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
