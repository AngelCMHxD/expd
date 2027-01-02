#![recursion_limit = "512"]

use expressive_core::audio::{self, AudioHandle};
use expressive_core::audio_viz::{self, AudioVizHandle};
use expressive_core::backlight::{self, BacklightHandle};
use expressive_core::bangs::{self, BangCatalog};
use expressive_core::file_search::{self, FileSearchHandle};
use expressive_core::bluetooth::{self, BluetoothHandle};
use expressive_core::calendar::{self, CalendarHandle};
use expressive_core::compositor::{CompositorCapabilities, CompositorHandle};
use expressive_core::config::ShellConfig;
use expressive_core::desktop::{self, AppCatalog};
use expressive_core::logind;
use expressive_core::plugins::{self, PluginManager};
use expressive_core::mpris::{self, MediaCommand};
use expressive_core::network::{self, NetworkHandle};
use expressive_core::notifications::{self, NotificationEntry, NotificationEvent, NotificationHandle};
use expressive_core::outputs::{self, DisplaysHandle, OutputPatch};
use expressive_core::pipewire_bridge::{PipeWireBridgeHandle, PwNodeRef};
use expressive_core::power_profiles::{self, PowerProfileHandle};
use expressive_core::theme::{self, Palette};
use expressive_core::tray::{self, TrayHandle, TrayMenuEntry};
use expressive_core::umbriel::UmbrielState;
use expressive_core::upower;
use expressive_core::wallpaper::WallpaperHandle;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;

pub type EsEventCallback = extern "C" fn(
    user_data: *mut c_void,
    topic_ptr: *const c_char,
    topic_len: usize,
    json_ptr: *const c_char,
    json_len: usize,
);

#[repr(C)]
pub struct EsImageOut {
    pub rgba_ptr: *mut u8,
    pub rgba_len: usize,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone)]
struct CallbackSink {
    inner: Arc<RwLock<Option<(EsEventCallback, usize)>>>,
}

// Safety: C++ host guarantees `EsEventCallback` is thread-safe (uses QMetaObject::invokeMethod),
// and `disarm()` clears the callback + user_data under write lock before `EsCore` is dropped.
unsafe impl Send for CallbackSink {}
unsafe impl Sync for CallbackSink {}

impl CallbackSink {
    fn new(cb: EsEventCallback, user_data: *mut c_void) -> Self {
        Self {
            inner: Arc::new(RwLock::new(Some((cb, user_data as usize)))),
        }
    }

    fn disarm(&self) {
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }

    fn emit(&self, topic: &str, value: &Value) {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let Some((cb, user_data)) = *guard else {
            return;
        };
        let json = value.to_string();
        (cb)(
            user_data as *mut c_void,
            topic.as_ptr() as *const c_char,
            topic.len(),
            json.as_ptr() as *const c_char,
            json.len(),
        );
    }
}

pub struct EsCore {
    rt: tokio::runtime::Runtime,
    sink: CallbackSink,
    cfg: Arc<Mutex<ShellConfig>>,
    dark_mode: Arc<AtomicBool>,
    viz_enabled: Arc<AtomicBool>,
    catalog: Arc<RwLock<Arc<AppCatalog>>>,
    bangs: Arc<BangCatalog>,
    file_search: Arc<FileSearchHandle>,
    audio: Arc<AudioHandle>,
    viz: Arc<AudioVizHandle>,
    backlight: Arc<BacklightHandle>,
    network: Arc<NetworkHandle>,
    bluetooth: Arc<BluetoothHandle>,
    power: Arc<PowerProfileHandle>,
    notifications: Arc<NotificationHandle>,
    calendar: Arc<CalendarHandle>,
    tray: Arc<TrayHandle>,
    wallpaper: Arc<WallpaperHandle>,
    sysmon: Arc<expressive_core::sysmon::SysMonHandle>,
    polkit: Arc<expressive_core::polkit::PolkitHandle>,
    clipboard: Arc<expressive_core::clipboard::ClipboardHandle>,
    emoji: Arc<expressive_core::emoji::EmojiHandle>,
    idle: Arc<expressive_core::idle::IdleHandle>,
    nightlight: Arc<expressive_core::nightlight::NightLightHandle>,
    sounds: Arc<expressive_core::sounds::SoundsHandle>,
    plugins: Arc<PluginManager>,
    pw_bridge: Arc<PipeWireBridgeHandle>,
    session_locking: Arc<AtomicBool>,
    lock: Arc<expressive_core::lock::LockHandle>,
    mpris_cmd_tx: mpsc::UnboundedSender<MediaCommand>,
    mpris_state_rx: tokio::sync::watch::Receiver<mpris::MediaState>,
    compositor: Arc<CompositorHandle>,
    displays: Arc<DisplaysHandle>,
    updates: Arc<expressive_core::updater::UpdatesHandle>,
    cursor_catalog: Arc<expressive_core::cursor_catalog::CursorCatalogHandle>,
    cursor_apply_tx: tokio::sync::watch::Sender<Option<(String, u32)>>,
    last_cycled: Arc<Mutex<HashMap<String, String>>>,
}

fn ipc_socket_path() -> PathBuf {
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(runtime).join("expd.sock")
}

fn palette_json(p: &Palette) -> Value {
    json!({
        "darkMode": p.dark_mode,
        "primary": p.primary,
        "onPrimary": p.on_primary,
        "primaryContainer": p.primary_container,
        "onPrimaryContainer": p.on_primary_container,
        "secondary": p.secondary,
        "secondaryContainer": p.secondary_container,
        "onSecondaryContainer": p.on_secondary_container,
        "tertiary": p.tertiary,
        "surface": p.surface,
        "surfaceContainerLow": p.surface_container_low,
        "surfaceContainer": p.surface_container,
        "surfaceContainerHigh": p.surface_container_high,
        "surfaceContainerHighest": p.surface_container_highest,
        "onSurface": p.on_surface,
        "onSurfaceVariant": p.on_surface_variant,
        "outline": p.outline,
        "outlineVariant": p.outline_variant,
        "error": p.error,
    })
}

fn config_json(c: &ShellConfig) -> Value {
    json!({
        "darkMode": c.appearance.dark_mode,
        "qsThemeButton": c.appearance.qs_theme_button,
        "fontSans": c.appearance.font_sans,
        "fontMono": c.appearance.font_mono,
        "iconTheme": c.appearance.icon_theme,
        "cursorTheme": c.appearance.cursor_theme,
        "cursorSize": c.appearance.cursor_size.clamp(16, 64),
        "use24hClock": c.appearance.use_24h_clock,
        "visualizerEnabled": c.media.visualizer_enabled,
        "dockMode": c.dock.mode,
        "dockTooltips": c.dock.tooltips,
        "pinnedApps": c.dock.pinned_apps,
        "topBarItems": c.bar.top_bar_items,
        "topBarLeft": c.bar.top_bar_left,
        "topBarCenter": c.bar.top_bar_center,
        "topBarRight": c.bar.top_bar_right,
        "qsTiles": c.bar.qs_tiles,
        "qsTileSpans": c.bar.qs_tile_spans,
        "barHeight": c.bar.height,
        "barEdgeMargin": c.bar.edge_margin,
        "barSectionSpacing": c.bar.section_spacing,
        "barPosition": c.bar.position,
        "barBgStyle": c.bar.bg_style,
        "barBgOpacity": c.bar.bg_opacity,
        "barPillOpacity": c.bar.pill_opacity,
        "barPillRadius": c.bar.pill_radius,
        "barPillBorderWidth": c.bar.pill_border_width,
        "barPillSurfaceMode": c.bar.pill_surface_mode,
        "barPillOverrides": c.bar.pill_overrides,
        "clockShowSeconds": c.bar.clock_show_seconds,
        "clockShowDate": c.bar.clock_show_date,
        "clockDateFormat": c.bar.clock_date_format,
        "clockStrftime": c.bar.clock_strftime,
        "calendarEventAction": c.bar.calendar_event_action,
        "wsHideEmpty": c.bar.ws_hide_empty,
        "wsShowScratchpads": c.bar.ws_show_scratchpads,
        "wsScrollSwitch": c.bar.ws_scroll_switch,
        "mediaAlwaysShow": c.bar.media_always_show,
        "mediaShowArtist": c.bar.media_show_artist,
        "mediaMaxWidth": c.bar.media_max_width,
        "mediaShowPlayControls": c.bar.media_show_play_controls,
        "mediaDynamicColor": c.bar.media_dynamic_color,
        "mediaRightClickVolume": c.bar.media_right_click_volume,
        "statusShowAudio": c.bar.status_show_audio,
        "statusShowNetwork": c.bar.status_show_network,
        "statusShowBluetooth": c.bar.status_show_bluetooth,
        "statusShowBattery": c.bar.status_show_battery,
        "statusShowBatteryPct": c.bar.status_show_battery_pct,
        "statusShowVolumePct": c.bar.status_show_volume_pct,
        "notifHideWhenEmpty": c.bar.notif_hide_when_empty,
        "notifShowBadge": c.bar.notif_show_badge,
        "trayIconSize": c.bar.tray_icon_size,
        "kbAlwaysShow": c.bar.kb_always_show,
        "sortByUsage": c.launcher.sort_by_usage,
        "launcherMonitor": c.launcher.monitor_mode,
        "dockAllMonitors": c.dock.all_monitors,
        "dockGameMode": c.dock.game_mode,
        "dockSuppressApps": c.dock.suppress_apps,
        "openWindowsInNewWorkspace": c.compositor.open_windows_in_new_workspace,
        "forceTerminateOnClose": c.compositor.force_terminate_on_close,
        "launchCounts": c.launcher.launch_counts,
        "fileSearchRoots": c.launcher.file_search_roots,
        "fileSearchIgnores": c.launcher.file_search_ignores,
        "wallpaperDir": c.wallpaper.dir,
        "wallpaperTransition": c.wallpaper.transition,
        "rotateIntervalSec": c.wallpaper.rotate_interval_sec,
        "rotateOrder": c.wallpaper.rotate_order,
        "colorScheme": c.wallpaper.color_scheme,
        "enabledTemplates": c.appearance.enabled_templates,
        "springsEnabled": c.motion.springs_enabled,
        "morphDampingRatio": c.motion.morph_damping_ratio,
        "morphStiffness": c.motion.morph_stiffness,
        "popDampingRatio": c.motion.pop_damping_ratio,
        "popStiffness": c.motion.pop_stiffness,
        "nightLightEnabled": c.night_light.enabled,
        "nightLightTemp": c.night_light.temperature_k,
        "nightLightSchedule": c.night_light.schedule,
        "screenshotDir": c.screenshots.dir,
        "screenshotFormat": c.screenshots.format,
        "screenshotCopyClipboard": c.screenshots.copy_to_clipboard,
        "screenshotInstant": c.screenshots.instant_on_release,
        "screenshotWindowSnap": c.screenshots.window_snap,
        "screenshotDelaySec": c.screenshots.delay_sec,
        "screenshotMoveKey": c.screenshots.move_key,
        "screenshotStickyCorners": c.screenshots.sticky_corners,
        "screenshotStickyCornerMargin": c.screenshots.sticky_corner_margin.clamp(4, 24),
        "screenshotShowCrosshair": c.screenshots.show_crosshair,
        "screenshotShowLoupe": c.screenshots.show_loupe,
        "colorPickerFormat": c.screenshots.color_picker_format,
        "recentColors": c.screenshots.recent_colors,
        "desktopWidgetsVisible": c.desktop.widgets_visible,
        "desktopWidgets": c.desktop.widgets,
        "batteryWarnThreshold": c.power.battery_warn_threshold,
        "idleLockSec": c.power.idle_lock_sec,
        "idleLockGraceSec": c.power.idle_lock_grace_sec,
        "idleSuspendSec": c.power.idle_suspend_sec,
        "experimentalLock": c.power.experimental_lock,
        "lockRequirePassword": c.power.lock_require_password,
        "secondaryLockDisplay": c.power.secondary_lock_display,
        "updatesDevMode": c.updates.dev_mode,
        "updatesAutoCompile": c.updates.auto_compile,
        "updatesRepoPath": c.updates.repo_path,
        "updatesSourceRepo": c.updates.source_repo,
        "updatesBranch": c.updates.branch,
        "soundsEnabled": c.sounds.enabled,
        "soundsVolume": c.sounds.volume,
        "soundsProfile": c.sounds.profile,
        "soundsMuteFullscreen": c.sounds.mute_in_fullscreen,
        "soundsMuteDnd": c.sounds.mute_in_dnd,
        "soundsGlideRoughness": c.sounds.glide_roughness,
        "soundsEvents": sounds_events_json(&c.sounds.events),
        "soundsTuning": sounds_tuning_json(&c.sounds.tuning),
        "soundsScroll": sounds_scroll_json(&c.sounds.scroll),
        "plugins": plugins::plugins_config_json(&c.plugins),
        "featureTopBar": c.features.top_bar,
        "featureWallpapers": c.features.wallpapers,
        "featureTemplates": c.features.templates,
        "featureScreenshots": c.features.screenshots,
        "featurePower": c.features.power,
        "featurePlugins": c.features.plugins,
        "featureNotifications": c.features.notifications,
        "featureClipboard": c.features.clipboard,
        "featureEmoji": c.features.emoji,
        "featureOsd": c.features.osd,
        "featureCalendar": c.features.calendar,
        "disabledSidebarMode": c.features.disabled_sidebar_mode,
        "lastDockMode": c.features.last_dock_mode,
    })
}

fn sounds_events_json(e: &expressive_core::config::SoundEventsConfig) -> Value {
    json!({
        "mouseClick": e.mouse_click,
        "keyPress": e.key_press,
        "mouseMove": e.mouse_move,
        "scrollWheel": e.scroll_wheel,
        "panels": e.panels,
        "tiles": e.tiles,
        "sliders": e.sliders,
        "toggles": e.toggles,
        "settingsButtons": e.settings_buttons,
        "hover": e.hover,
    })
}

fn sounds_tuning_json(t: &expressive_core::config::SoundTuningConfig) -> Value {
    let entry = |v: expressive_core::config::SoundEventTuning| {
        json!({ "volume": v.volume, "pitch": v.pitch })
    };
    json!({
        "mouseClick": entry(t.mouse_click),
        "keyPress": entry(t.key_press),
        "mouseMove": entry(t.mouse_move),
        "scrollWheel": entry(t.scroll_wheel),
        "panels": entry(t.panels),
        "tiles": entry(t.tiles),
        "sliders": entry(t.sliders),
        "toggles": entry(t.toggles),
        "settingsButtons": entry(t.settings_buttons),
        "hover": entry(t.hover),
    })
}

fn sounds_scroll_json(s: &expressive_core::config::ScrollSoundConfig) -> Value {
    json!({
        "style": s.style,
        "clickiness": s.clickiness,
        "decay": s.decay,
        "directionPitch": s.direction_pitch,
        "speedAccent": s.speed_accent,
        "horizontal": s.horizontal,
    })
}

fn current_username() -> Option<String> {
    let raw = std::env::var("USER").ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return None;
    }
    Some(trimmed.to_string())
}

fn user_in_input_group_etc() -> bool {
    let Some(user) = current_username() else {
        return false;
    };
    let Ok(content) = std::fs::read_to_string("/etc/group") else {
        return false;
    };
    for line in content.lines() {
        let mut parts = line.split(':');
        if parts.next() == Some("input")
            && let Some(members) = parts.nth(2)
            && members.split(',').any(|m| m.trim() == user)
        {
            return true;
        }
    }
    false
}

fn sounds_status_json_with(
    st: &expressive_core::sounds::SoundsStatus,
    granting: bool,
    error: &str,
) -> Value {
    json!({
        "evdevAvailable": st.evdev_available,
        "evdevPermissionDenied": st.evdev_permission_denied,
        "evdevDeviceCount": st.evdev_device_count,
        "customPacks": st.custom_packs,
        "streamRunning": st.stream_running,
        "mutedByFullscreen": st.muted_by_fullscreen,
        "mutedByDnd": st.muted_by_dnd,
        "inputGroupConfigured": user_in_input_group_etc(),
        "inputGroupGranting": granting,
        "inputGroupError": error,
    })
}

fn sounds_status_json(st: &expressive_core::sounds::SoundsStatus) -> Value {
    sounds_status_json_with(st, false, "")
}

fn has_bin(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| dir.join(bin).is_file())
}

fn deps_json(installing: &str) -> Value {
    expressive_core::deps::deps_json(installing, "", "")
}

fn umbriel_json(st: &UmbrielState, caps: &CompositorCapabilities) -> Value {
    let workspaces: Vec<Value> = st
        .workspaces
        .iter()
        .map(|ws| {
            let wins: Vec<Value> = st
                .windows_in_workspace(&ws.id)
                .into_iter()
                .map(|w| {
                    json!({
                        "id": w.id,
                        "appId": w.app_id,
                        "title": w.title,
                        "active": w.active,
                        "focused": w.focused,
                        "visible": w.visible,
                        "fullscreen": w.fullscreen,
                    })
                })
                .collect();
            json!({
                "id": ws.id,
                "index": ws.index,
                "name": ws.name,
                "output": ws.output,
                "active": ws.active,
                "focused": ws.focused,
                "occupied": ws.occupied || !wins.is_empty(),
                "urgent": ws.urgent,
                "windowCount": wins.len(),
                "windows": wins,
            })
        })
        .collect();

    let scratchpads: Vec<Value> = st
        .scratchpads()
        .into_iter()
        .map(|s| {
            json!({
                "name": s.name,
                "appId": s.app_id,
                "visible": s.visible,
            })
        })
        .collect();

    let windows: Vec<Value> = st
        .windows
        .iter()
        .map(|w| {
            json!({
                "id": w.id,
                "appId": w.app_id,
                "title": w.title,
                "pid": w.pid,
                "output": w.output,
                "workspace": w.workspace,
                "active": w.active,
                "focused": w.focused,
                "visible": w.visible,
                "maximized": w.maximized,
                "maximizedToEdges": w.maximized_to_edges,
                "fullscreen": w.fullscreen,
                "windowedFullscreen": w.windowed_fullscreen,
                "floating": w.floating,
                "minimized": w.minimized,
                "tab_hidden": w.tab_hidden,
                "xwayland": w.xwayland,
                "contentType": w.content_type,
                "x": w.x,
                "y": w.y,
                "w": w.w,
                "h": w.h,
                "scratchpad": w.scratchpad,
            })
        })
        .collect();

    let has_fullscreen = st
        .windows
        .iter()
        .any(|w| (w.fullscreen || w.windowed_fullscreen) && w.visible);

    json!({
        "compositorId": caps.id,
        "compositorName": caps.name,
        "supportsOverview": caps.supports_overview,
        "supportsScratchpads": caps.supports_scratchpads,
        "supportsKeyboardLayoutSwitch": caps.supports_keyboard_layout_switch,
        "supportsWorkspaces": caps.supports_workspaces,
        "focusedOutput": st.focused_output(),
        "focusedWindowId": st.focused_window_id(),
        "focusedWorkspaceId": st.focused_workspace_id(),
        "workspaces": workspaces,
        "scratchpads": scratchpads,
        "windows": windows,
        "hasFullscreen": has_fullscreen,
        "overviewOpen": st.overview_open,
        "keyboardLayouts": st.keyboard_layouts,
        "currentKeyboardLayoutIndex": st.current_keyboard_layout_index,
        "currentLayoutName": st.current_layout_name(),
        "currentLayoutCode": st.current_layout_code(),
        "hasMultipleLayouts": st.has_multiple_layouts(),
    })
}

fn emit_local_toast(sink: CallbackSink, app_name: &str, summary: &str, body: &str, icon: &str) {
    static NEXT_LOCAL_TOAST_ID: std::sync::atomic::AtomicU32 =
        std::sync::atomic::AtomicU32::new(900_000);
    let id = NEXT_LOCAL_TOAST_ID.fetch_add(1, Ordering::Relaxed);
    let time_label = chrono::Local::now().format("%H:%M").to_string();
    sink.emit(
        "toast",
        &json!({
            "kind": "added",
            "entry": {
                "id": id,
                "appName": app_name,
                "desktopEntry": "",
                "appIcon": icon,
                "imagePath": "",
                "hasImageData": false,
                "attachmentPath": "",
                "summary": summary,
                "body": body,
                "actions": [],
                "hasDefaultAction": false,
                "urgency": 1,
                "timeLabel": time_label,
                "timeoutMs": 5000,
            }
        }),
    );
}

fn resolve_terminal_helper(cmd: &str) -> String {
    if (cmd == "expd-pkg-install" || cmd == "expd-pkg-remove")
        && let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        for rel in ["../scripts", "scripts"] {
            let candidate = exe_dir.join(rel).join(cmd);
            if candidate.is_file() {
                let s = candidate.to_string_lossy().replace('\'', "'\\''");
                return format!("'{s}'");
            }
        }
    }
    cmd.to_string()
}

fn notif_json(n: &NotificationEntry) -> Value {
    let actions: Vec<Value> = n
        .actions
        .iter()
        .map(|a| json!({ "id": a.id, "label": a.label }))
        .collect();
    json!({
        "id": n.id,
        "appName": n.app_name,
        "desktopEntry": n.desktop_entry,
        "appIcon": n.app_icon,
        "imagePath": n.image_path,
        "hasImageData": n.image_data.is_some(),
        "attachmentPath": n.attachment_path,
        "summary": n.summary,
        "body": n.body,
        "actions": actions,
        "hasDefaultAction": n.has_default_action,
        "urgency": n.urgency,
        "timeLabel": n.time_label,
        "timeoutMs": n.timeout_ms,
    })
}

fn tray_menu_json(entry: &TrayMenuEntry) -> Value {
    let children: Vec<Value> = entry.children.iter().map(tray_menu_json).collect();
    json!({
        "id": entry.id,
        "label": entry.label,
        "iconName": entry.icon_name,
        "enabled": entry.enabled,
        "visible": entry.visible,
        "isSeparator": entry.is_separator,
        "toggleType": entry.toggle_type,
        "toggleState": entry.toggle_state,
        "children": children,
    })
}

fn apps_json(catalog: &AppCatalog) -> Value {
    let list: Vec<Value> = catalog
        .apps
        .iter()
        .filter(|a| !a.no_display)
        .map(|a| {
            let cat = bangs::category_for_categories(&a.categories);
            json!({
                "id": a.id,
                "name": a.name,
                "genericName": a.generic_name,
                "comment": a.comment,
                "icon": a.icon,
                "category": cat,
            })
        })
        .collect();
    Value::Array(list)
}

fn parse_cstr(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() }
}

#[unsafe(no_mangle)]
pub extern "C" fn es_send_cli_ipc(
    cmd: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> c_int {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let cmd_str = parse_cstr(cmd);
        let path = ipc_socket_path();
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return 1;
        };
        let res: anyhow::Result<String> = rt.block_on(async move {
            let mut stream = UnixStream::connect(&path).await?;
            stream.write_all(format!("{cmd_str}\n").as_bytes()).await?;
            let mut buf = Vec::new();
            let mut reader = BufReader::new(stream);
            reader.read_to_end(&mut buf).await?;
            Ok(String::from_utf8_lossy(&buf).trim_end().to_string())
        });
        match res {
            Ok(reply) => {
                if !out_buf.is_null() && out_len > 0 {
                    let mut end = reply.len().min(out_len - 1);
                    while end > 0 && !reply.is_char_boundary(end) {
                        end -= 1;
                    }
                    unsafe {
                        std::ptr::copy_nonoverlapping(reply.as_ptr(), out_buf as *mut u8, end);
                        *out_buf.add(end) = 0;
                    }
                }
                0
            }
            Err(_) => 1,
        }
    }))
    .unwrap_or(1)
}

#[unsafe(no_mangle)]
pub extern "C" fn es_core_start(cb: EsEventCallback, user_data: *mut c_void) -> *mut EsCore {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| es_core_start_inner(cb, user_data)))
        .unwrap_or(std::ptr::null_mut())
}

fn es_core_start_inner(cb: EsEventCallback, user_data: *mut c_void) -> *mut EsCore {
    // Never panic on EPIPE/EIO when stderr's pipe or terminal is closed (e.g. shell restarted from a terminal).
    struct SafeStderr;
    impl std::io::Write for SafeStderr {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let mut err = std::io::stderr().lock();
            let _ = std::io::Write::write_all(&mut err, buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            let mut err = std::io::stderr().lock();
            let _ = std::io::Write::flush(&mut err);
            Ok(())
        }
    }

    let _ = tracing_subscriber::fmt()
        .with_writer(|| SafeStderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,zbus::proxy=error,zbus::connection=warn")),
        )
        .try_init();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let h = rt.handle().clone();

    let sink = CallbackSink::new(cb, user_data);

    let cfg = ShellConfig::load_or_default();
    let dark_mode = Arc::new(AtomicBool::new(cfg.appearance.dark_mode));
    let viz_enabled = Arc::new(AtomicBool::new(cfg.media.visualizer_enabled));
    let palette_rx = theme::spawn_palette_watcher(cfg.appearance.dark_mode);
    let compositor_handle = Arc::new(CompositorHandle::spawn_with_options(
        &h,
        cfg.compositor.open_windows_in_new_workspace,
        cfg.compositor.force_terminate_on_close.clone(),
    ));
    let is_umbriel = compositor_handle.capabilities.id == "umbriel";
    let mpris_handle = mpris::spawn_mpris(&h);
    let viz_handle = Arc::new(audio_viz::spawn_audio_visualizer());
    let audio_handle = Arc::new(audio::spawn_audio());
    let backlight_handle = Arc::new(backlight::spawn_backlight(&h));
    let upower_rx = upower::spawn_upower(&h);
    let net_handle = Arc::new(network::spawn_network(&h));
    let bt_handle = Arc::new(bluetooth::spawn_bluetooth(&h));
    let ppd_handle = Arc::new(power_profiles::spawn_power_profiles(&h));
    let notif_handle = notifications::spawn_notifications(&h, cfg.features.notifications);
    let cal_handle = Arc::new(calendar::spawn_calendar(&h, cfg.features.calendar));
    let tray_handle = tray::spawn_tray(&h);
    let bang_catalog = BangCatalog::spawn(&h);
    let wallpaper_handle = WallpaperHandle::spawn(&cfg.wallpaper, cfg.features.wallpapers, &h);
    let apps_rx = desktop::spawn_app_watcher();
    let initial_catalog = apps_rx.borrow().clone();
    let catalog = Arc::new(RwLock::new(Arc::clone(&initial_catalog)));
    let plugins_mgr = {
        let s = sink.clone();
        PluginManager::spawn(&h, &cfg, move |v| s.emit("plugins", v))
    };
    let pw_bridge = {
        let s = sink.clone();
        PipeWireBridgeHandle::spawn(move |sub_id, reading| {
            s.emit(
                "pluginPwMeter",
                &json!({
                    "subId": sub_id,
                    "peakDb": reading.peak_db,
                    "rmsDb": reading.rms_db,
                    "clipping": reading.clipping,
                }),
            );
        })
    };
    let side_by_side = std::env::args().any(|a| a == "--side-by-side");
    let displays_handle = Arc::new(outputs::spawn_outputs(is_umbriel, side_by_side));
    let sysmon_handle = {
        let s = sink.clone();
        expressive_core::sysmon::spawn_sysmon(&h, move |v| s.emit("sysmon", &v))
    };
    let polkit_handle = {
        let s = sink.clone();
        expressive_core::polkit::PolkitHandle::spawn(&h, side_by_side, move |st| {
            if let Ok(v) = serde_json::to_value(st) {
                s.emit("polkit", &v);
            }
        })
    };
    let emoji_handle = expressive_core::emoji::EmojiHandle::new();
    let initial_idle_lock_sec = if cfg.features.power { cfg.power.idle_lock_sec } else { 0 };
    let initial_idle_suspend_sec = if cfg.features.power { cfg.power.idle_suspend_sec } else { 0 };
    if !side_by_side {
        let boot_dark = cfg.appearance.dark_mode;
        let boot_cursor_theme = cfg.appearance.cursor_theme.clone();
        let boot_cursor_size = cfg.appearance.cursor_size.clamp(16, 64);
        let sync_cursor_on_boot = !boot_cursor_theme.is_empty() || boot_cursor_size != 24;
        h.spawn(async move {
            let _ = tokio::task::spawn_blocking(move || {
                expressive_core::system_theme::sync_system_color_scheme(boot_dark);
                if sync_cursor_on_boot {
                    expressive_core::system_theme::sync_cursor_theme(
                        &boot_cursor_theme,
                        boot_cursor_size,
                    );
                    if let Err(err) = expressive_core::compositor_config::apply_compositor_cursor(
                        &boot_cursor_theme,
                        boot_cursor_size,
                    ) {
                        tracing::warn!("compositor_config: startup cursor sync failed: {err}");
                    }
                }
            })
            .await;
        });
    }
    let nightlight_sink = sink.clone();
    let nightlight_handle = expressive_core::nightlight::NightLightHandle::spawn(
        if side_by_side { false } else { cfg.night_light.enabled },
        cfg.night_light.schedule.clone(),
        move |st| {
            nightlight_sink.emit("nightlight", &serde_json::to_value(st).unwrap_or_default());
        },
    );
    let sounds_handle = expressive_core::sounds::SoundsHandle::spawn(if side_by_side {
        expressive_core::config::SoundsConfig {
            enabled: false,
            ..cfg.sounds.clone()
        }
    } else {
        cfg.sounds.clone()
    });
    let lock_handle = {
        let s = sink.clone();
        expressive_core::lock::LockHandle::spawn(&h, !side_by_side, move |st| {
            if let Ok(v) = serde_json::to_value(st) {
                s.emit("lock", &v);
            }
        })
    };
    let clipboard_handle = {
        let s = sink.clone();
        expressive_core::clipboard::ClipboardHandle::spawn(&h, cfg.features.clipboard, move |list| {
            if let Ok(v) = serde_json::to_value(list) {
                s.emit("clipboard", &v);
            }
        })
    };

    let cursor_catalog_handle = {
        let s = sink.clone();
        expressive_core::cursor_catalog::CursorCatalogHandle::new(move |v| {
            s.emit("cursorCatalog", &v);
        })
    };

    // Emit initial palette, config, deps, and desktop catalog synchronously so QML Frame 1 is styled!
    sink.emit("palette", &palette_json(&Palette::load(cfg.appearance.dark_mode)));
    sink.emit("config", &config_json(&cfg));
    sink.emit("deps", &deps_json(""));
    sink.emit("cursorCatalog", &cursor_catalog_handle.snapshot());
    {
        let comp_sink = sink.clone();
        rt.spawn(async move {
            let state = tokio::task::spawn_blocking(
                expressive_core::compositor_config::read_compositor_state,
            )
            .await
            .unwrap_or_else(|_| json!({ "ok": false, "available": false }));
            comp_sink.emit("compositor", &state);
        });
    }
    sink.emit("apps", &apps_json(&initial_catalog));
    sink.emit("plugins", &plugins_mgr.snapshot());
    sink.emit("sounds", &sounds_status_json(&sounds_handle.status_snapshot()));
    if let Ok(v) = serde_json::to_value(lock_handle.snapshot()) {
        sink.emit("lock", &v);
    }

    let cfg_arc = Arc::new(Mutex::new(cfg));
    {
        let s = sink.clone();
        plugins_mgr.start_hot_reload_watcher(Arc::clone(&cfg_arc), move |snap| {
            s.emit("plugins", snap);
            s.emit("clearQmlCache", &json!({}));
        });
    }
    let session_locking = Arc::new(AtomicBool::new(false));
    {
        let cfg_sleep = Arc::clone(&cfg_arc);
        let locking_sleep = Arc::clone(&session_locking);
        let lock_sleep = Arc::clone(&lock_handle);
        logind::spawn_prepare_for_sleep_watcher(&h, side_by_side, move || {
            let power_on = cfg_sleep.lock().map(|c| c.features.power).unwrap_or(true);
            if power_on {
                trigger_session_lock_parts(&cfg_sleep, &locking_sleep, &lock_sleep)
            } else {
                true
            }
        });
    }
    let idle_handle = {
        let cfg_lock = Arc::clone(&cfg_arc);
        let locking_lock = Arc::clone(&session_locking);
        let lock_idle = Arc::clone(&lock_handle);
        let lock_resume = Arc::clone(&lock_handle);
        let cfg_suspend = Arc::clone(&cfg_arc);
        let locking_suspend = Arc::clone(&session_locking);
        let lock_suspend = Arc::clone(&lock_handle);
        let h_suspend = h.clone();
        expressive_core::idle::IdleHandle::spawn(
            side_by_side,
            initial_idle_lock_sec,
            initial_idle_suspend_sec,
            expressive_core::idle::IdleCallbacks {
                on_lock: Arc::new(move || {
                    let grace_sec = cfg_lock
                        .lock()
                        .map(|c| c.power.idle_lock_grace_sec.min(60))
                        .unwrap_or(0);
                    trigger_session_lock_parts_with_grace(
                        &cfg_lock,
                        &locking_lock,
                        &lock_idle,
                        std::time::Duration::from_secs(grace_sec as u64),
                    );
                }),
                on_resume: Arc::new(move || {
                    // Grace cancellation is driven by LockScreen.qml's jitter-guarded activity path.
                    let _ = &lock_resume;
                }),
                on_suspend: Arc::new(move || {
                    let was_locked =
                        trigger_session_lock_parts(&cfg_suspend, &locking_suspend, &lock_suspend);
                    h_suspend.spawn(async move {
                        if !was_locked {
                            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                        }
                        let _ = logind::suspend_system().await;
                    });
                }),
            },
        )
    };

    // Palette watcher
    {
        let mut rx = palette_rx;
        let dm = Arc::clone(&dark_mode);
        let s = sink.clone();
        h.spawn(async move {
            while rx.changed().await.is_ok() {
                let pal = Palette::load(dm.load(Ordering::Relaxed));
                s.emit("palette", &palette_json(&pal));
            }
        });
    }

    // XDG `.desktop` applications watcher
    {
        let mut rx = apps_rx;
        let cat = Arc::clone(&catalog);
        let s = sink.clone();
        h.spawn(async move {
            while rx.changed().await.is_ok() {
                let next = rx.borrow().clone();
                if let Ok(mut g) = cat.write() {
                    *g = Arc::clone(&next);
                }
                s.emit("apps", &apps_json(&next));
            }
        });
    }

    // wlr-output-management display configuration watcher
    {
        let mut rx = displays_handle.state_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                if let Ok(v) = serde_json::to_value(&st) {
                    s.emit("displays", &v);
                }
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // Compositor (Umbriel IPC or generic wlroots backend) workspaces + windows + keyboard layouts
    {
        let mut rx = compositor_handle.state_rx.clone();
        let caps = compositor_handle.capabilities.clone();
        let sh = Arc::clone(&sounds_handle);
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                let has_fs = st
                    .windows
                    .iter()
                    .any(|w| (w.fullscreen || w.windowed_fullscreen) && w.visible);
                sh.set_fullscreen(has_fs);
                s.emit("umbriel", &umbriel_json(&st, &caps));
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // MPRIS + PipeWire FFT gating
    let mpris_state_rx = mpris_handle.state_rx.clone();
    {
        let mut rx = mpris_handle.state_rx;
        let vh = Arc::clone(&viz_handle);
        let ve = Arc::clone(&viz_enabled);
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                vh.set_active(st.is_playing && ve.load(Ordering::Relaxed));
                let players: Vec<Value> = st
                    .players
                    .iter()
                    .map(|p| {
                        json!({
                            "busName": p.bus_name,
                            "playerName": p.player_name,
                            "desktopEntry": p.desktop_entry,
                            "title": p.title,
                            "isPlaying": p.is_playing,
                        })
                    })
                    .collect();
                s.emit(
                    "media",
                    &json!({
                        "hasPlayer": st.has_player(),
                        "busName": st.bus_name,
                        "playerName": st.player_name,
                        "desktopEntry": st.desktop_entry,
                        "title": st.title,
                        "artist": st.artist,
                        "artUrl": st.art_url,
                        "localArtPath": st.local_art_path,
                        "isPlaying": st.is_playing,
                        "canGoNext": st.can_go_next,
                        "canGoPrevious": st.can_go_previous,
                        "canSeek": st.can_seek,
                        "lengthSec": st.length_sec,
                        "positionSec": st.position_sec,
                        "progress": st.progress(),
                        "pid": st.pid,
                        "volume": st.volume,
                        "volumeWritable": st.volume_writable,
                        "players": players,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // 24-band FFT spectrum
    {
        let mut rx = viz_handle.spectrum_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            while rx.changed().await.is_ok() {
                let arr = *rx.borrow();
                let vals: Vec<f32> = arr.to_vec();
                s.emit("spectrum", &json!(vals));
            }
        });
    }

    // Procedural UI Sounds status
    {
        let mut rx = sounds_handle.status_rx();
        let s = sink.clone();
        h.spawn(async move {
            while rx.changed().await.is_ok() {
                let st = rx.borrow().clone();
                s.emit("sounds", &sounds_status_json(&st));
            }
        });
    }

    // Audio (PipeWire-Pulse)
    {
        let mut rx = audio_handle.state_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                let sinks: Vec<Value> = st
                    .sinks
                    .iter()
                    .map(|d| json!({ "name": d.name, "description": d.description, "isDefault": d.is_default }))
                    .collect();
                let sources: Vec<Value> = st
                    .sources
                    .iter()
                    .map(|d| json!({ "name": d.name, "description": d.description, "isDefault": d.is_default }))
                    .collect();
                let streams: Vec<Value> = st
                    .app_streams
                    .iter()
                    .map(|a| {
                        json!({
                            "index": a.index,
                            "name": a.name,
                            "binary": a.binary,
                            "appId": a.app_id,
                            "mediaName": a.media_name,
                            "pid": a.pid,
                            "volume": a.volume,
                            "muted": a.muted,
                            "corked": a.corked,
                        })
                    })
                    .collect();
                let saved_apps: Vec<Value> = st
                    .saved_app_volumes
                    .iter()
                    .map(|a| {
                        json!({
                            "key": a.key,
                            "name": a.name,
                            "binary": a.binary,
                            "volume": a.volume,
                            "muted": a.muted,
                            "pending": a.pending,
                        })
                    })
                    .collect();
                let cards: Vec<Value> = st
                    .cards
                    .iter()
                    .map(|c| {
                        let profiles: Vec<Value> = c
                            .profiles
                            .iter()
                            .map(|p| {
                                json!({
                                    "name": p.name,
                                    "description": p.description,
                                    "available": p.available,
                                    "sinks": p.sinks,
                                    "sources": p.sources,
                                })
                            })
                            .collect();
                        json!({
                            "index": c.index,
                            "name": c.name,
                            "description": c.description,
                            "activeProfile": c.active_profile,
                            "profiles": profiles,
                        })
                    })
                    .collect();
                s.emit(
                    "audio",
                    &json!({
                        "connected": st.connected,
                        "volume": st.volume,
                        "muted": st.muted,
                        "micVolume": st.mic_volume,
                        "micMuted": st.mic_muted,
                        "defaultSink": st.default_sink,
                        "defaultSource": st.default_source,
                        "sinks": sinks,
                        "sources": sources,
                        "appStreams": streams,
                        "savedAppVolumes": saved_apps,
                        "cards": cards,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // Backlight
    {
        let mut rx = backlight_handle.state_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                s.emit(
                    "backlight",
                    &json!({
                        "available": st.available,
                        "device": st.device,
                        "brightness": st.brightness,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // UPower Battery
    {
        let mut rx = upower_rx;
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                s.emit(
                    "battery",
                    &json!({
                        "hasBattery": st.has_battery,
                        "percent": st.percent,
                        "charging": st.charging,
                        "full": st.full,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // NetworkManager
    {
        let mut rx = net_handle.state_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                let nets: Vec<Value> = st
                    .networks
                    .iter()
                    .map(|n| {
                        json!({
                            "ssid": n.ssid,
                            "strength": n.strength,
                            "secured": n.secured,
                            "active": n.active,
                            "known": n.known,
                            "apPath": n.ap_path,
                        })
                    })
                    .collect();
                let eth_devs: Vec<Value> = st
                    .ethernet_devices
                    .iter()
                    .map(|e| {
                        json!({
                            "device": e.device,
                            "path": e.path,
                            "connection": e.connection,
                            "state": e.state,
                            "connected": e.connected,
                            "bus": e.bus,
                            "ip": e.ip,
                            "speed": e.speed,
                        })
                    })
                    .collect();
                s.emit(
                    "network",
                    &json!({
                        "hasWifi": st.has_wifi,
                        "wifiEnabled": st.wifi_enabled,
                        "wifiConnected": st.wifi_connected,
                        "activeSsid": st.active_ssid,
                        "wifiStrength": st.wifi_strength,
                        "ethernetConnected": st.ethernet_connected,
                        "ethernetDevices": eth_devs,
                        "scanning": st.scanning,
                        "hotspotActive": st.hotspot_active,
                        "hotspotSsid": st.hotspot_ssid,
                        "hotspotPassword": st.hotspot_password,
                        "connectingSsid": st.connecting_ssid,
                        "statusMsg": st.status_msg,
                        "networks": nets,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // BlueZ
    {
        let mut rx = bt_handle.state_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                let devs: Vec<Value> = st
                    .devices
                    .iter()
                    .map(|d| {
                        json!({
                            "path": d.path,
                            "address": d.address,
                            "name": d.name,
                            "icon": d.icon,
                            "connected": d.connected,
                            "paired": d.paired,
                        })
                    })
                    .collect();
                s.emit(
                    "bluetooth",
                    &json!({
                        "available": st.available,
                        "powered": st.powered,
                        "discovering": st.discovering,
                        "connectedName": st.connected_name,
                        "devices": devs,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // Power Profiles
    {
        let mut rx = ppd_handle.state_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                s.emit(
                    "power",
                    &json!({
                        "available": st.available,
                        "active": st.active,
                        "profiles": st.profiles,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // Notifications history + live toast events
    {
        let mut rx = notif_handle.history_rx.clone();
        let nh = Arc::clone(&notif_handle);
        let sh = Arc::clone(&sounds_handle);
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let list: Vec<Value> = rx.borrow().iter().map(notif_json).collect();
                let dnd = nh.dnd();
                sh.set_dnd(dnd);
                s.emit(
                    "notifications",
                    &json!({
                        "dnd": dnd,
                        "count": list.len(),
                        "items": list,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }
    {
        let mut ev_rx = notif_handle.subscribe_events();
        let nh_ev = Arc::clone(&notif_handle);
        let s = sink.clone();
        h.spawn(async move {
            loop {
                match ev_rx.recv().await {
                    Ok(NotificationEvent::Added(entry)) => {
                        if nh_ev.is_enabled() {
                            s.emit("toast", &json!({ "kind": "added", "entry": notif_json(&entry) }));
                        }
                    }
                    Ok(NotificationEvent::Closed(id)) => {
                        s.emit("toast", &json!({ "kind": "closed", "id": id }));
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }

    // System Tray (SNI)
    {
        let mut rx = tray_handle.items_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let items: Vec<Value> = rx
                    .borrow()
                    .iter()
                    .map(|it| {
                        json!({
                            "key": it.key,
                            "service": it.service,
                            "objectPath": it.object_path,
                            "id": it.id,
                            "title": it.title,
                            "iconName": it.icon_name,
                            "iconThemePath": it.icon_theme_path,
                            "hasPixmap": it.pixmap.is_some(),
                            "menuPath": it.menu_path,
                        })
                    })
                    .collect();
                s.emit("tray", &Value::Array(items));
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // Calendar
    {
        let mut rx = cal_handle.state_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                s.emit(
                    "calendar",
                    &json!({
                        "connected": st.connected,
                        "accountEmail": st.account_email,
                        "syncing": st.syncing,
                        "events": st.events,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // Wallpaper
    {
        let mut rx = wallpaper_handle.state_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                s.emit(
                    "wallpaper",
                    &json!({
                        "dir": st.dir,
                        "current": st.current,
                        "wallpapers": st.wallpapers,
                        "hasAwww": st.has_awww,
                        "useAwww": st.use_awww,
                        "animate": st.animate,
                        "autoRotate": st.auto_rotate,
                    }),
                );
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    // 1 Hz live PSS / RSS stats
    {
        let s = sink.clone();
        h.spawn(async move {
            let mut tick = tokio::time::interval(std::time::Duration::from_secs(2));
            loop {
                tick.tick().await;
                let (pss, rss) = expressive_core::read_self_memory_mib();
                s.emit("stats", &json!({ "pss": pss, "rss": rss }));
            }
        });
    }

    // Unix IPC server
    {
        let s = sink.clone();
        let nh = Arc::clone(&notif_handle);
        let pm = Arc::clone(&plugins_mgr);
        let cfg_ipc = Arc::clone(&cfg_arc);
        let comp_ipc = Arc::clone(&compositor_handle);
        let sbs_ipc = side_by_side;
        h.spawn(async move {
            let path = ipc_socket_path();
            if sbs_ipc && std::os::unix::net::UnixStream::connect(&path).is_ok() {
                tracing::info!(
                    "IPC socket {} already owned by another expd instance; side-by-side skipping bind",
                    path.display()
                );
                return;
            }
            let _ = std::fs::remove_file(&path);
            let Ok(listener) = UnixListener::bind(&path) else {
                tracing::warn!("Failed to bind IPC socket at {}", path.display());
                return;
            };
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    continue;
                };
                let nh_c = Arc::clone(&nh);
                let pm_c = Arc::clone(&pm);
                let cfg_c = Arc::clone(&cfg_ipc);
                let comp_c = Arc::clone(&comp_ipc);
                let s = s.clone();
                tokio::spawn(async move {
                    let (r, mut w) = stream.into_split();
                    let mut reader = BufReader::new(r);
                    let mut line = String::new();
                    if reader.read_line(&mut line).await.is_ok() {
                        let raw = line.trim();
                        let cmd = raw.to_lowercase();
                        let reply = if raw == "plugin" || raw.starts_with("plugin ") {
                            let parts: Vec<&str> = raw.split_whitespace().collect();
                            match parts.as_slice() {
                                ["plugin", "list"] => format!("{}\n", pm_c.format_list()),
                                ["plugin", "reload"] => {
                                    let snap_cfg = cfg_c.lock().ok().map(|c| c.clone());
                                    if let Some(c) = snap_cfg {
                                        let snap = pm_c.reload(&c);
                                        s.emit("plugins", &snap);
                                        s.emit("clearQmlCache", &json!({}));
                                        "ok:reloaded\n".to_string()
                                    } else {
                                        "err:config lock failed\n".to_string()
                                    }
                                }
                                ["plugin", "reload", id] => {
                                    let snap_cfg = cfg_c.lock().ok().map(|c| c.clone());
                                    if let Some(c) = snap_cfg {
                                        match pm_c.reload_one(id, &c) {
                                            Ok(snap) => {
                                                s.emit("plugins", &snap);
                                                s.emit("clearQmlCache", &json!({}));
                                                format!("ok:reloaded:{id}\n")
                                            }
                                            Err(e) => format!("err:{e}\n"),
                                        }
                                    } else {
                                        "err:config lock failed\n".to_string()
                                    }
                                }
                                ["plugin", "validate", path] => {
                                    match plugins::validate_plugin_dir(std::path::Path::new(path)) {
                                        Ok(msg) => format!("{msg}\n"),
                                        Err(e) => format!("err:{e}\n"),
                                    }
                                }
                                ["plugin", "call", id, cmd_name, rest @ ..] => {
                                    let extra: Vec<String> = rest.iter().map(|x| (*x).to_string()).collect();
                                    match pm_c.call_ipc(id, cmd_name, extra.clone()).await {
                                        Ok(plugins::IpcOutcome::Reply(out)) => format!("{out}\n"),
                                        Ok(plugins::IpcOutcome::EmitQml) => {
                                            s.emit(
                                                "pluginIpc",
                                                &json!({
                                                    "pluginId": id,
                                                    "command": cmd_name,
                                                    "args": extra,
                                                }),
                                            );
                                            format!("ok:{id}:{cmd_name}\n")
                                        }
                                        Err(e) => format!("err:{e}\n"),
                                    }
                                }
                                ["plugin", "enable", id] => {
                                    let id_s = (*id).to_string();
                                    let res = cfg_c.lock().ok().map(|mut c| {
                                        let cfg_ev = if !c.plugins.enabled.contains(&id_s) {
                                            c.plugins.enabled.push(id_s.clone());
                                            let _ = c.save();
                                            Some(config_json(&c))
                                        } else {
                                            None
                                        };
                                        (c.clone(), cfg_ev)
                                    });
                                    if let Some((c, cfg_ev)) = res {
                                        if let Some(ev) = cfg_ev {
                                            s.emit("config", &ev);
                                        }
                                        let snap = pm_c.reload(&c);
                                        s.emit("plugins", &snap);
                                        format!("ok:enabled:{id_s}\n")
                                    } else {
                                        "err:config lock failed\n".to_string()
                                    }
                                }
                                ["plugin", "disable", id] => {
                                    let id_s = (*id).to_string();
                                    let res = cfg_c.lock().ok().map(|mut c| {
                                        c.plugins.enabled.retain(|x| x != &id_s);
                                        let _ = c.save();
                                        let ev = config_json(&c);
                                        (c.clone(), ev)
                                    });
                                    if let Some((c, ev)) = res {
                                        s.emit("config", &ev);
                                        let snap = pm_c.reload(&c);
                                        s.emit("plugins", &snap);
                                        format!("ok:disabled:{id_s}\n")
                                    } else {
                                        "err:config lock failed\n".to_string()
                                    }
                                }
                                ["plugin", "refresh", id] => match pm_c.refresh(id, None) {
                                    Ok(()) => format!("ok:refreshed:{id}\n"),
                                    Err(e) => format!("err:{e}\n"),
                                },
                                ["plugin", "refresh", id, slot] => {
                                    match pm_c.refresh(id, Some(slot)) {
                                        Ok(()) => format!("ok:refreshed:{id}:{slot}\n"),
                                        Err(e) => format!("err:{e}\n"),
                                    }
                                }
                                ["plugin", "logs", id] => {
                                    let lines = pm_c.logs_for_plugin(id);
                                    if lines.is_empty() {
                                        format!("no logs for {id}\n")
                                    } else {
                                        format!("{}\n", lines.join("\n"))
                                    }
                                }
                                ["plugin", "init", id] => {
                                    match expressive_core::plugins_registry::init_plugin_scaffold(id) {
                                        Ok(dir) => format!("ok:created:{}\n", dir.display()),
                                        Err(e) => format!("err:{e}\n"),
                                    }
                                }
                                ["plugin", "catalog", "list"] => {
                                    let extra = cfg_c
                                        .lock()
                                        .map(|c| c.plugins.registries.clone())
                                        .unwrap_or_default();
                                    let all = expressive_core::plugins_registry::effective_registries(&extra);
                                    format!("{}\n", all.join("\n"))
                                }
                                ["plugin", "catalog", "add", url] => {
                                    match expressive_core::plugins_registry::fetch_catalog(url, true).await {
                                        Ok(_) => {
                                            let cfg_ev = cfg_c.lock().ok().and_then(|mut c| {
                                                if !c.plugins.registries.iter().any(|x| x == url) {
                                                    c.plugins.registries.push((*url).to_string());
                                                    let _ = c.save();
                                                    Some(config_json(&c))
                                                } else {
                                                    None
                                                }
                                            });
                                            if let Some(ev) = cfg_ev {
                                                s.emit("config", &ev);
                                            }
                                            format!("ok:added:{url}\n")
                                        }
                                        Err(e) => format!("err:{e}\n"),
                                    }
                                }
                                ["plugin", "catalog", "remove", url] => {
                                    if *url == expressive_core::plugins_registry::OFFICIAL_CATALOG_URL {
                                        "err:cannot remove pinned official catalog\n".to_string()
                                    } else {
                                        let cfg_ev = cfg_c.lock().ok().map(|mut c| {
                                            c.plugins.registries.retain(|x| x != url);
                                            let _ = c.save();
                                            config_json(&c)
                                        });
                                        if let Some(ev) = cfg_ev {
                                            s.emit("config", &ev);
                                            format!("ok:removed:{url}\n")
                                        } else {
                                            "err:config lock failed\n".to_string()
                                        }
                                    }
                                }
                                ["plugin", "search", rest @ ..] => {
                                    let q = rest.join(" ").to_lowercase();
                                    let extra = cfg_c
                                        .lock()
                                        .map(|c| c.plugins.registries.clone())
                                        .unwrap_or_default();
                                    let (views, errs) = expressive_core::plugins_registry::fetch_all_catalogs(
                                        &extra,
                                        &std::collections::HashMap::new(),
                                        false,
                                    )
                                    .await;
                                    let mut lines: Vec<String> = views
                                        .iter()
                                        .filter(|v| {
                                            q.is_empty()
                                                || v.id.to_lowercase().contains(&q)
                                                || v.name.to_lowercase().contains(&q)
                                                || v.description.to_lowercase().contains(&q)
                                                || v.tags.iter().any(|t| t.to_lowercase().contains(&q))
                                        })
                                        .map(|v| format!("{} v{} — {}", v.id, v.version, v.description))
                                        .collect();
                                    if lines.is_empty() {
                                        if !errs.is_empty() {
                                            format!("err:{}\n", errs.join("; "))
                                        } else {
                                            "no matching plugins\n".to_string()
                                        }
                                    } else {
                                        lines.push(String::new());
                                        lines.join("\n")
                                    }
                                }
                                ["plugin", "install", id] => {
                                    let extra = cfg_c
                                        .lock()
                                        .map(|c| c.plugins.registries.clone())
                                        .unwrap_or_default();
                                    let (views, _) = expressive_core::plugins_registry::fetch_all_catalogs(
                                        &extra,
                                        &std::collections::HashMap::new(),
                                        true,
                                    )
                                    .await;
                                    if let Some(entry) = views.iter().find(|v| v.id == *id) {
                                        match expressive_core::plugins_registry::install_from_catalog(entry).await {
                                            Ok(dir) => {
                                                let res = cfg_c.lock().ok().map(|mut c| {
                                                    if !c.plugins.installed.iter().any(|x| x == id) {
                                                        c.plugins.installed.push((*id).to_string());
                                                    }
                                                    if !c.plugins.enabled.iter().any(|x| x == id) {
                                                        c.plugins.enabled.push((*id).to_string());
                                                    }
                                                    let _ = c.save();
                                                    let ev = config_json(&c);
                                                    (c.clone(), ev)
                                                });
                                                if let Some((c, ev)) = res {
                                                    s.emit("config", &ev);
                                                    let snap = pm_c.reload(&c);
                                                    s.emit("plugins", &snap);
                                                    s.emit("clearQmlCache", &json!({}));
                                                }
                                                format!("ok:installed:{id}:{}\n", dir.display())
                                            }
                                            Err(e) => format!("err:{e}\n"),
                                        }
                                    } else {
                                        format!("err:plugin '{id}' not found in configured catalogs\n")
                                    }
                                }
                                ["plugin", "remove", id] => {
                                    let dir_to_remove = {
                                        let snap = pm_c.snapshot();
                                        snap.get("items")
                                            .and_then(|m| m.get(*id))
                                            .and_then(|rec| rec.get("dir"))
                                            .and_then(Value::as_str)
                                            .map(std::path::PathBuf::from)
                                    };
                                    if let Some(dir) = dir_to_remove {
                                        let _ = std::fs::remove_dir_all(&dir);
                                        let res = cfg_c.lock().ok().map(|mut c| {
                                            c.plugins.enabled.retain(|x| x != id);
                                            c.plugins.installed.retain(|x| x != id);
                                            let _ = c.save();
                                            let ev = config_json(&c);
                                            (c.clone(), ev)
                                        });
                                        if let Some((c, ev)) = res {
                                            s.emit("config", &ev);
                                            let snap = pm_c.reload(&c);
                                            s.emit("plugins", &snap);
                                            s.emit("clearQmlCache", &json!({}));
                                        }
                                        format!("ok:removed:{id}\n")
                                    } else {
                                        format!("err:plugin '{id}' is not installed\n")
                                    }
                                }
                                ["plugin", "sync"] => {
                                    let (extra, want) = cfg_c
                                        .lock()
                                        .map(|c| (c.plugins.registries.clone(), c.plugins.installed.clone()))
                                        .unwrap_or_default();
                                    let (views, _) = expressive_core::plugins_registry::fetch_all_catalogs(
                                        &extra,
                                        &std::collections::HashMap::new(),
                                        true,
                                    )
                                    .await;
                                    let mut installed_n = 0usize;
                                    for id in &want {
                                        if let Some(entry) = views.iter().find(|v| &v.id == id) {
                                            if expressive_core::plugins_registry::install_from_catalog(entry).await.is_ok() {
                                                installed_n += 1;
                                            }
                                        }
                                    }
                                    if let Some(c) = cfg_c.lock().ok().map(|c| c.clone()) {
                                        let snap = pm_c.reload(&c);
                                        s.emit("plugins", &snap);
                                        s.emit("clearQmlCache", &json!({}));
                                    }
                                    format!("ok:synced:{installed_n}/{}\n", want.len())
                                }
                                _ => "err:usage: expd plugin <list|search [q]|install <id>|remove <id>|sync|logs <id>|init <id>|catalog <list|add <url>|remove <url>>|validate <path>|enable <id>|disable <id>|reload [id]|refresh <id> [slotId]|call <id> <cmd> [args...]>\n".to_string(),
                            }
                        } else {
                            match cmd.as_str() {
                                "help" => {
                                    "usage: expd <toggle|launcher|wallpapers|session|settings|qs|sysmon|close|close-or-hide|screenshot|record|stop-record|colorpicker|clipboard|emoji|lock|dock|dock-mode|game-mode|widgets|widgets-edit|plugin|stats|test-notification|test-polkit|quit|help|completions>\n".to_string()
                                }
                                "close-or-hide" => {
                                    comp_c.close_or_hide_focused(&tokio::runtime::Handle::current());
                                    "ok:close-or-hide\n".to_string()
                                }
                                "stats" => {
                                    let (pss, rss) = expressive_core::read_self_memory_mib();
                                    format!("pss={pss:.1}MiB rss={rss:.1}MiB\n")
                                }
                                "test-notification" | "testnotification" => {
                                    nh_c.push_local(
                                        "expd",
                                        "dialog-information",
                                        "Hello from expd!",
                                        "Native Rust D-Bus + Qt6/QML host is live.",
                                    )
                                    .await;
                                    "ok:sent\n".to_string()
                                }
                                other => {
                                    s.emit("ipc", &json!({ "command": other }));
                                    format!("ok:{other}\n")
                                }
                            }
                        };
                        let _ = w.write_all(reply.as_bytes()).await;
                    }
                });
            }
        });
    }

    let updates_handle = {
        let toast_sink = sink.clone();
        let toast_fn: expressive_core::updater::ToastFn = Arc::new(move |title, body| {
            emit_local_toast(toast_sink.clone(), "expd", title, body, "system-software-update");
        });
        expressive_core::updater::UpdatesHandle::spawn(cfg_arc.clone(), toast_fn)
    };
    {
        let mut rx = updates_handle.state_rx.clone();
        let s = sink.clone();
        h.spawn(async move {
            loop {
                let st = rx.borrow().clone();
                if let Ok(v) = serde_json::to_value(&st) {
                    s.emit("updates", &v);
                }
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    let (cursor_apply_tx, mut cursor_apply_rx) =
        tokio::sync::watch::channel::<Option<(String, u32)>>(None);
    {
        let sink = sink.clone();
        h.spawn(async move {
            while cursor_apply_rx.changed().await.is_ok() {
                let req = cursor_apply_rx.borrow_and_update().clone();
                if let Some((ct, cs)) = req {
                    let s = sink.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        expressive_core::system_theme::sync_cursor_theme(&ct, cs);
                        if let Err(err) =
                            expressive_core::compositor_config::apply_compositor_cursor(&ct, cs)
                        {
                            tracing::warn!("compositor_config: cursor sync failed: {err}");
                        }
                        let st = expressive_core::compositor_config::read_compositor_state();
                        s.emit("compositor", &st);
                    })
                    .await;
                }
            }
        });
    }

    let (initial_fs_roots, initial_fs_ignores) = cfg_arc
        .lock()
        .map(|c| {
            (
                c.launcher.file_search_roots.clone(),
                c.launcher.file_search_ignores.clone(),
            )
        })
        .unwrap_or_else(|_| (vec!["~".to_string()], Vec::new()));

    let core = Box::new(EsCore {
        rt,
        sink,
        cfg: cfg_arc,
        dark_mode,
        viz_enabled,
        catalog,
        bangs: bang_catalog,
        file_search: file_search::spawn_file_search(initial_fs_roots, initial_fs_ignores),
        audio: audio_handle,
        viz: viz_handle,
        backlight: backlight_handle,
        network: net_handle,
        bluetooth: bt_handle,
        power: ppd_handle,
        notifications: notif_handle,
        calendar: cal_handle,
        tray: tray_handle,
        wallpaper: wallpaper_handle,
        sysmon: sysmon_handle,
        polkit: polkit_handle,
        clipboard: clipboard_handle,
        emoji: emoji_handle,
        idle: idle_handle,
        nightlight: nightlight_handle,
        sounds: sounds_handle,
        plugins: plugins_mgr,
        pw_bridge,
        session_locking,
        lock: lock_handle,
        mpris_cmd_tx: mpris_handle.cmd_tx,
        mpris_state_rx,
        compositor: compositor_handle,
        displays: displays_handle,
        updates: updates_handle,
        cursor_catalog: cursor_catalog_handle,
        cursor_apply_tx,
        last_cycled: Arc::new(Mutex::new(HashMap::new())),
    });

    Box::into_raw(core)
}

#[unsafe(no_mangle)]
pub extern "C" fn es_core_dispatch(
    core: *mut EsCore,
    action: *const c_char,
    payload_json: *const c_char,
) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        es_core_dispatch_inner(core, action, payload_json);
    }));
}

fn es_core_dispatch_inner(
    core: *mut EsCore,
    action: *const c_char,
    payload_json: *const c_char,
) {
    if core.is_null() {
        return;
    }
    let core = unsafe { &*core };
    let act = parse_cstr(action);
    let raw = parse_cstr(payload_json);
    let payload: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    let h = core.rt.handle();

    match act.as_str() {
        // Compositor IPC (Umbriel or generic wlroots backend)
        "umbriel.focusWorkspace" => {
            if let Some(idx) = payload.get("index").and_then(Value::as_i64) {
                let output = payload
                    .get("output")
                    .and_then(Value::as_str)
                    .map(String::from);
                core.compositor.switch_workspace(h, idx as i32, output);
            }
        }
        "umbriel.prevWorkspace" => {
            core.compositor.prev_workspace(h);
        }
        "umbriel.nextWorkspace" => {
            core.compositor.next_workspace(h);
        }
        "umbriel.toggleOverview" => {
            core.compositor.toggle_overview(h);
        }
        "umbriel.nextKeyboardLayout" => {
            core.compositor.next_keyboard_layout(h);
        }
        "umbriel.focusWindow" => {
            if let Some(id) = payload.get("id").and_then(Value::as_str) {
                core.compositor.focus_window(h, id.to_string());
            }
        }
        "umbriel.presentSettings" => {
            let exclude_id = payload
                .get("excludeId")
                .and_then(Value::as_str)
                .map(str::to_string);
            let initial_present = payload
                .get("initialPresent")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let move_to_workspace = payload
                .get("moveToWorkspace")
                .and_then(Value::as_str)
                .map(str::to_string);
            core.compositor
                .present_settings_window(h, exclude_id, initial_present, move_to_workspace);
        }
        "umbriel.closeWindow" => {
            if let Some(id) = payload.get("id").and_then(Value::as_str) {
                core.compositor.close_window(h, id.to_string());
            }
        }
        "umbriel.endTask" => {
            let app_id = payload
                .get("appId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let pids: Vec<i32> = payload
                .get("pids")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_i64)
                        .filter(|&p| p > 0 && p <= i32::MAX as i64)
                        .map(|p| p as i32)
                        .collect()
                })
                .unwrap_or_default();
            if let Some(win_ids) = payload.get("winIds").and_then(Value::as_array) {
                for id in win_ids.iter().filter_map(Value::as_str) {
                    core.compositor.close_window(h, id.to_string());
                }
            }
            let notifs = Arc::clone(&core.notifications);
            h.spawn(async move {
                if let Err(err) =
                    expressive_core::compositor::terminate_app_processes(app_id, pids).await
                {
                    notifs
                        .push_local("expd", "dialog-warning", "End task", &err)
                        .await;
                }
            });
        }
        "umbriel.toggleScratchpad" => {
            if let Some(name) = payload.get("name").and_then(Value::as_str) {
                core.compositor.toggle_scratchpad(h, name.to_string());
            }
        }
        "umbriel.switchKeyboardLayout" => {
            if let Some(idx) = payload.get("index").and_then(Value::as_u64) {
                let (cur, count) = {
                    let st = core.compositor.state_rx.borrow();
                    (st.current_keyboard_layout_index, st.keyboard_layouts.len())
                };
                core.compositor
                    .select_keyboard_layout(h, cur, idx as usize, count);
            }
        }

        // Audio
        "audio.setVolume" => {
            if let Some(v) = payload.get("value").and_then(Value::as_f64) {
                core.audio.set_volume(v);
            }
        }
        "audio.toggleMute" => core.audio.toggle_mute(),
        "audio.setMicVolume" => {
            if let Some(v) = payload.get("value").and_then(Value::as_f64) {
                core.audio.set_mic_volume(v);
            }
        }
        "audio.toggleMicMute" => core.audio.toggle_mic_mute(),
        "audio.setDefaultSink" => {
            if let Some(n) = payload.get("name").and_then(Value::as_str) {
                core.audio.set_default_sink(n.to_string());
            }
        }
        "audio.setDefaultSource" => {
            if let Some(n) = payload.get("name").and_then(Value::as_str) {
                core.audio.set_default_source(n.to_string());
            }
        }
        "audio.setAppVolume" => {
            if let (Some(idx), Some(v)) = (
                payload.get("index").and_then(Value::as_u64),
                payload.get("value").and_then(Value::as_f64),
            ) {
                core.audio.set_app_volume(idx as u32, v);
            }
        }
        "audio.setAppMute" => {
            if let (Some(idx), Some(muted)) = (
                payload.get("index").and_then(Value::as_u64),
                payload.get("muted").and_then(Value::as_bool),
            ) {
                core.audio.set_app_mute(idx as u32, muted);
            }
        }
        "audio.toggleAppMute" => {
            if let Some(idx) = payload.get("index").and_then(Value::as_u64) {
                core.audio.toggle_app_mute(idx as u32);
            }
        }
        "audio.setPendingAppVolume" => {
            if let Some(v) = payload.get("value").and_then(Value::as_f64) {
                let key = payload
                    .get("key")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let name = payload
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let binary = payload
                    .get("binary")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if !key.is_empty() || !name.is_empty() || !binary.is_empty() {
                    core.audio.set_pending_app_volume(key, name, binary, v);
                }
            }
        }
        "audio.togglePendingAppMute" => {
            let key = payload
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let binary = payload
                .get("binary")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if !key.is_empty() || !name.is_empty() || !binary.is_empty() {
                core.audio.toggle_pending_app_mute(key, name, binary);
            }
        }
        "audio.setCardProfile" => {
            if let (Some(card), Some(profile)) = (
                payload.get("card").and_then(Value::as_str),
                payload.get("profile").and_then(Value::as_str),
            ) {
                core.audio
                    .set_card_profile(card.to_string(), profile.to_string());
            }
        }

        // Backlight
        "backlight.set" => {
            if let Some(v) = payload.get("value").and_then(Value::as_f64) {
                core.backlight.set_brightness(v);
            }
        }

        // Media (MPRIS)
        "media.togglePlay" => {
            let _ = core.mpris_cmd_tx.send(MediaCommand::TogglePlay);
        }
        "media.next" => {
            let _ = core.mpris_cmd_tx.send(MediaCommand::Next);
        }
        "media.prev" => {
            let _ = core.mpris_cmd_tx.send(MediaCommand::Previous);
        }
        "media.seek" => {
            if let Some(f) = payload.get("fraction").and_then(Value::as_f64) {
                let _ = core.mpris_cmd_tx.send(MediaCommand::SeekFraction(f));
            }
        }
        "media.setVolume" => {
            if let Some(v) = payload.get("value").and_then(Value::as_f64) {
                let _ = core.mpris_cmd_tx.send(MediaCommand::SetVolume(v));
            }
        }
        "media.selectPlayer" => {
            if let Some(b) = payload.get("busName").and_then(Value::as_str) {
                let _ = core
                    .mpris_cmd_tx
                    .send(MediaCommand::SelectPlayer(b.to_string()));
            }
        }
        "media.focusPlayer" => {
            fn strip_notif_prefix(s: &str) -> &str {
                let t = s.trim_start();
                if let Some(rest) = t.strip_prefix('(')
                    && let Some(close) = rest.find(')')
                {
                    let inside = &rest[..close];
                    if !inside.is_empty()
                        && inside.chars().all(|c| c.is_ascii_digit() || c == '+')
                    {
                        return rest[close + 1..].trim_start();
                    }
                }
                t
            }

            fn is_chromium_family(s: &str) -> bool {
                ["helium", "chromium", "chrome", "brave", "vivaldi", "edge", "opera"]
                    .iter()
                    .any(|k| s.contains(k))
            }

            let media = core.mpris_state_rx.borrow().clone();
            if !media.bus_name.is_empty() {
                if media.can_raise {
                    let _ = core.mpris_cmd_tx.send(MediaCommand::Raise);
                }

                let entry = media.desktop_entry.trim().to_lowercase();
                let ident = media.player_name.trim().to_lowercase();
                let track_clean = strip_notif_prefix(&media.title).trim().to_string();
                let track_lc = track_clean.to_lowercase();
                let bus_token = media
                    .bus_name
                    .trim_start_matches("org.mpris.MediaPlayer2.")
                    .split('.')
                    .next()
                    .unwrap_or("")
                    .to_lowercase();

                let st = core.compositor.state_rx.borrow().clone();
                let mut best: Option<(u8, String, String, bool)> = None;
                for w in &st.windows {
                    if !w.scratchpad.is_empty() {
                        continue;
                    }
                    let aid = w.app_id.to_lowercase();
                    let ttl_clean = strip_notif_prefix(&w.title).to_lowercase();
                    let app_match = (!entry.is_empty()
                        && (aid == entry || aid.contains(&entry) || entry.contains(&aid)))
                        || (!ident.is_empty()
                            && (aid.contains(&ident) || ttl_clean.contains(&ident)))
                        || (!bus_token.is_empty()
                            && bus_token != "plasma-browser-integration"
                            && aid.contains(&bus_token));
                    let title_match = track_lc.len() >= 3 && ttl_clean.contains(&track_lc);
                    let score = match (app_match, title_match) {
                        (true, true) => 3,
                        (true, false) => 2,
                        (false, true) => 1,
                        (false, false) => 0,
                    };
                    if score > 0 && best.as_ref().map(|(s, _, _, _)| score > *s).unwrap_or(true) {
                        best = Some((score, w.id.clone(), aid, title_match));
                        if score == 3 {
                            break;
                        }
                    }
                }

                if let Some((_, target_id, matched_aid, already_on_tab)) = best {
                    let should_tab_search = !media.can_raise
                        && !already_on_tab
                        && track_clean.len() >= 3
                        && (is_chromium_family(&matched_aid)
                            || is_chromium_family(&entry)
                            || is_chromium_family(&ident)
                            || is_chromium_family(&bus_token));
                    let clip = Arc::clone(&core.clipboard);
                    core.compositor.focus_window(h, target_id);
                    if should_tab_search {
                        h.spawn(async move {
                            tokio::task::spawn_blocking(move || {
                                use expressive_core::clipboard::{wl_copy_bytes, wl_copy_clear};
                                use std::process::{Command, Stdio};
                                use std::time::Duration;

                                let run_wtype = |args: &[&str]| {
                                    let _ = Command::new("wtype")
                                        .args(args)
                                        .stdin(Stdio::null())
                                        .stdout(Stdio::null())
                                        .stderr(Stdio::null())
                                        .status();
                                };

                                std::thread::sleep(Duration::from_millis(80));
                                let saved = clip.latest_entry();
                                clip.suppress_watch_for(Duration::from_millis(1200));
                                let _ = wl_copy_bytes(
                                    "text/plain;charset=utf-8",
                                    track_clean.as_bytes(),
                                );

                                // Open Chromium/Helium Tab Search (Ctrl+Shift+A), paste
                                // the clean track title, and activate the matching tab.
                                run_wtype(&["-M", "ctrl", "-M", "shift", "-k", "a", "-m", "shift", "-m", "ctrl"]);
                                std::thread::sleep(Duration::from_millis(140));
                                run_wtype(&["-M", "ctrl", "-k", "v", "-m", "ctrl"]);
                                std::thread::sleep(Duration::from_millis(130));
                                run_wtype(&["-k", "Return"]);

                                std::thread::sleep(Duration::from_millis(180));
                                clip.suppress_watch_for(Duration::from_millis(500));
                                match saved {
                                    Some(e) if e.is_image => {
                                        let p = e.image_path.trim_start_matches("file://");
                                        if let Ok(bytes) = std::fs::read(p) {
                                            let _ = wl_copy_bytes(&e.mime, &bytes);
                                        }
                                    }
                                    Some(e) => {
                                        let _ = wl_copy_bytes(
                                            "text/plain;charset=utf-8",
                                            e.text.as_bytes(),
                                        );
                                    }
                                    None => {
                                        let _ = wl_copy_clear();
                                    }
                                }
                            });
                        });
                    }
                }
            }
        }
        "media.setVisualizer" => {
            let en = payload
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            core.viz_enabled.store(en, Ordering::Relaxed);
            if !en {
                core.viz.set_active(false);
            }
            let res = core.cfg.lock().ok().map(|mut c| {
                c.media.visualizer_enabled = en;
                let _ = c.save();
                let ev = config_json(&c);
                (c.clone(), ev)
            });
            if let Some((c, ev)) = res {
                core.sink.emit("config", &ev);
                core.plugins.sync_runners(&c);
            }
        }

        // Network / Bluetooth / Power
        "network.toggleWifi" => core.network.toggle_wifi(),
        "network.toggleEthernet" => {
            if let Some(dev) = payload.get("device").and_then(Value::as_str) {
                let connected = payload
                    .get("connected")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                core.network.toggle_ethernet(dev.to_string(), connected);
            }
        }
        "network.scan" => core.network.request_scan(),
        "network.disconnect" => core.network.disconnect_wifi(),
        "network.startHotspot" => {
            let ssid = payload
                .get("ssid")
                .and_then(Value::as_str)
                .map(String::from);
            let pw = payload
                .get("password")
                .and_then(Value::as_str)
                .map(String::from);
            core.network.start_hotspot(ssid, pw);
        }
        "network.stopHotspot" => core.network.stop_hotspot(),
        "network.connect" => {
            if let (Some(ap), Some(ssid)) = (
                payload.get("apPath").and_then(Value::as_str),
                payload.get("ssid").and_then(Value::as_str),
            ) {
                let pw = payload
                    .get("password")
                    .and_then(Value::as_str)
                    .map(String::from);
                core.network.connect(ap.to_string(), ssid.to_string(), pw);
            }
        }
        "bluetooth.togglePower" => core.bluetooth.toggle_power(),
        "bluetooth.setDiscovery" => {
            let on = payload.get("on").and_then(Value::as_bool).unwrap_or(false);
            core.bluetooth.set_discovery(on);
        }
        "bluetooth.connect" => {
            if let Some(p) = payload.get("path").and_then(Value::as_str) {
                core.bluetooth.connect(p.to_string());
            }
        }
        "bluetooth.disconnect" => {
            if let Some(p) = payload.get("path").and_then(Value::as_str) {
                core.bluetooth.disconnect(p.to_string());
            }
        }
        "power.cycle" => {
            if core.cfg.lock().map(|c| c.features.power).unwrap_or(true) {
                core.power.cycle();
            }
        }
        "power.setProfile" => {
            if core.cfg.lock().map(|c| c.features.power).unwrap_or(true)
                && let Some(p) = payload.get("profile").and_then(Value::as_str)
            {
                core.power.set_profile(p.to_string());
            }
        }

        // Notifications
        "notifications.toggleDnd" => {
            let next = !core.notifications.dnd();
            core.notifications.set_dnd(next);
            core.sounds.set_dnd(next);
            let list: Vec<Value> = core
                .notifications
                .history_rx
                .borrow()
                .iter()
                .map(notif_json)
                .collect();
            core.sink.emit(
                "notifications",
                &json!({ "dnd": next, "count": list.len(), "items": list }),
            );
        }
        "notifications.setDnd" => {
            if let Some(next) = payload.get("dnd").and_then(Value::as_bool) {
                core.notifications.set_dnd(next);
                core.sounds.set_dnd(next);
                let list: Vec<Value> = core
                    .notifications
                    .history_rx
                    .borrow()
                    .iter()
                    .map(notif_json)
                    .collect();
                core.sink.emit(
                    "notifications",
                    &json!({ "dnd": next, "count": list.len(), "items": list }),
                );
            }
        }
        "notifications.dismiss" => {
            if let Some(id) = payload.get("id").and_then(Value::as_u64) {
                let nh = Arc::clone(&core.notifications);
                h.spawn(async move {
                    nh.dismiss(id as u32).await;
                });
            }
        }
        "notifications.clearAll" => {
            let nh = Arc::clone(&core.notifications);
            h.spawn(async move {
                nh.clear_all().await;
            });
        }
        "notifications.invokeAction" => {
            if let (Some(id), Some(act_id)) = (
                payload.get("id").and_then(Value::as_u64),
                payload.get("actionId").and_then(Value::as_str),
            ) {
                let nh = Arc::clone(&core.notifications);
                let act_s = act_id.to_string();
                h.spawn(async move {
                    nh.invoke_action(id as u32, &act_s).await;
                });
            }
        }
        "notifications.test" => {
            let nh = Arc::clone(&core.notifications);
            h.spawn(async move {
                nh.push_local(
                    "expd",
                    "dialog-information",
                    "Test Notification",
                    "Native Rust D-Bus + Qt6/QML host.",
                )
                .await;
            });
        }

        // System Tray
        "tray.activate" => {
            if let (Some(svc), Some(path)) = (
                payload.get("service").and_then(Value::as_str),
                payload.get("objectPath").and_then(Value::as_str),
            ) {
                core.tray.activate(svc.to_string(), path.to_string());
            }
        }
        "tray.fetchMenu" => {
            if let (Some(key), Some(svc), Some(menu_path)) = (
                payload.get("key").and_then(Value::as_str),
                payload.get("service").and_then(Value::as_str),
                payload.get("menuPath").and_then(Value::as_str),
            ) {
                let key_s = key.to_string();
                let svc_s = svc.to_string();
                let mp_s = menu_path.to_string();
                let x = payload.get("x").and_then(Value::as_f64).unwrap_or(0.0);
                let s = core.sink.clone();
                h.spawn(async move {
                    let entries = TrayHandle::fetch_menu(&svc_s, &mp_s).await;
                    let items: Vec<Value> = entries.iter().map(tray_menu_json).collect();
                    s.emit(
                        "trayMenu",
                        &json!({
                            "key": key_s,
                            "service": svc_s,
                            "menuPath": mp_s,
                            "x": x,
                            "items": items,
                        }),
                    );
                });
            }
        }
        "tray.invokeMenuItem" => {
            if let (Some(svc), Some(mp), Some(id)) = (
                payload.get("service").and_then(Value::as_str),
                payload.get("menuPath").and_then(Value::as_str),
                payload.get("id").and_then(Value::as_i64),
            ) {
                core.tray
                    .invoke_menu_item(svc.to_string(), mp.to_string(), id as i32);
            }
        }

        // Calendar
        "calendar.refresh" => core.calendar.refresh_now(),
        "calendar.createEvent" => {
            let summary = payload
                .get("summary")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let date = payload
                .get("date")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let all_day = payload
                .get("allDay")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let start_time = payload
                .get("startTime")
                .and_then(Value::as_str)
                .unwrap_or("09:00")
                .trim()
                .to_string();
            let end_time = payload
                .get("endTime")
                .and_then(Value::as_str)
                .unwrap_or("10:00")
                .trim()
                .to_string();
            let location = payload
                .get("location")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if !summary.is_empty() && !date.is_empty() {
                core.calendar.create_event(
                    h,
                    expressive_core::calendar::NewCalendarEvent {
                        summary,
                        date,
                        all_day,
                        start_time,
                        end_time,
                        location,
                    },
                );
            }
        }
        "calendar.openEvent" => {
            let url = payload
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let date = payload
                .get("date")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            expressive_core::calendar::open_event_url(url, date);
        }
        "calendar.openCreate" => {
            let summary = payload
                .get("summary")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let date = payload
                .get("date")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let all_day = payload
                .get("allDay")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let start_time = payload
                .get("startTime")
                .and_then(Value::as_str)
                .unwrap_or("09:00")
                .trim()
                .to_string();
            let end_time = payload
                .get("endTime")
                .and_then(Value::as_str)
                .unwrap_or("10:00")
                .trim()
                .to_string();
            let location = payload
                .get("location")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            expressive_core::calendar::open_google_calendar_create(
                &expressive_core::calendar::NewCalendarEvent {
                    summary,
                    date,
                    all_day,
                    start_time,
                    end_time,
                    location,
                },
            );
        }

        // Theme
        "theme.toggleDark" => {
            let next = !core.dark_mode.load(Ordering::Relaxed);
            core.dark_mode.store(next, Ordering::Relaxed);
            let pal = Palette::load(next);
            core.sink.emit("palette", &palette_json(&pal));
            let (tpl_enabled, enabled_tpls, cfg_ev) = if let Ok(mut c) = core.cfg.lock() {
                c.appearance.dark_mode = next;
                let _ = c.save();
                (c.features.templates, c.appearance.enabled_templates.clone(), Some(config_json(&c)))
            } else {
                (true, Vec::new(), None)
            };
            if let Some(ev) = cfg_ev {
                core.sink.emit("config", &ev);
            }
            h.spawn(async move {
                let _ = tokio::task::spawn_blocking(move || {
                    expressive_core::system_theme::sync_system_color_scheme(next);
                    if tpl_enabled && !enabled_tpls.is_empty() {
                        let mode = if next { "dark" } else { "light" };
                        expressive_core::templates::apply_enabled_templates(
                            &enabled_tpls,
                            Some(mode),
                        );
                    }
                })
                .await;
            });
        }

        // Dock & Apps
        "dock.setMode" => {
            if let Some(m) = payload.get("mode").and_then(Value::as_str) {
                let res = core.cfg.lock().ok().map(|mut c| {
                    if m == "popup" || m == "always" {
                        c.features.last_dock_mode = m.to_string();
                    }
                    c.dock.mode = m.to_string();
                    let _ = c.save();
                    let ev = config_json(&c);
                    (c.clone(), ev)
                });
                if let Some((c, ev)) = res {
                    core.sink.emit("config", &ev);
                    core.plugins.sync_runners(&c);
                }
            }
        }
        "dock.toggleGameMode" => {
            let res = core.cfg.lock().ok().map(|mut c| {
                c.dock.game_mode = !c.dock.game_mode;
                let _ = c.save();
                let ev = config_json(&c);
                (c.clone(), ev)
            });
            if let Some((c, ev)) = res {
                core.sink.emit("config", &ev);
                core.plugins.sync_runners(&c);
            }
        }
        "dock.pinAppAt" => {
            if let Some(app_id) = payload.get("appId").and_then(Value::as_str)
                && let Ok(mut c) = core.cfg.lock()
            {
                let mut idx = payload
                    .get("index")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(c.dock.pinned_apps.len());
                if let Some(old) = c
                    .dock
                    .pinned_apps
                    .iter()
                    .position(|p| p.eq_ignore_ascii_case(app_id))
                {
                    c.dock.pinned_apps.remove(old);
                    if old < idx {
                        idx = idx.saturating_sub(1);
                    }
                }
                let target = idx.min(c.dock.pinned_apps.len());
                c.dock.pinned_apps.insert(target, app_id.to_string());
                let _ = c.save();
                let ev = config_json(&c);
                let snap = c.clone();
                drop(c);
                core.sink.emit("config", &ev);
                core.plugins.sync_runners(&snap);
            }
        }
        "dock.unpinApp" => {
            if let Some(app_id) = payload.get("appId").and_then(Value::as_str)
                && let Ok(mut c) = core.cfg.lock()
            {
                c.dock
                    .pinned_apps
                    .retain(|p| !p.eq_ignore_ascii_case(app_id));
                let _ = c.save();
                let ev = config_json(&c);
                let snap = c.clone();
                drop(c);
                core.sink.emit("config", &ev);
                core.plugins.sync_runners(&snap);
            }
        }
        "dock.activateApp" => {
            if let Some(app_id) = payload.get("appId").and_then(Value::as_str) {
                let st = core.compositor.state_rx.borrow().clone();
                let mut wins: Vec<_> = st
                    .windows
                    .iter()
                    .filter(|w| w.scratchpad.is_empty() && w.app_id.eq_ignore_ascii_case(app_id))
                    .cloned()
                    .collect();
                wins.sort_by(|a, b| match (a.id.parse::<u64>(), b.id.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    _ => a.id.cmp(&b.id),
                });
                if !wins.is_empty() {
                    let app_key = app_id.to_lowercase();
                    let cur_idx = wins.iter().position(|w| w.active || w.focused).or_else(|| {
                        let last = core.last_cycled.lock().ok()?.get(&app_key).cloned()?;
                        wins.iter().position(|w| w.id == last)
                    });
                    let next_idx = cur_idx.map(|i| (i + 1) % wins.len()).unwrap_or(0);
                    let target_id = wins[next_idx].id.clone();
                    if let Ok(mut m) = core.last_cycled.lock() {
                        m.insert(app_key, target_id.clone());
                    }
                    core.compositor.focus_window(h, target_id);
                } else if let Some(app) = core
                    .catalog
                    .read()
                    .ok()
                    .and_then(|c| c.lookup(app_id).cloned())
                {
                    desktop::launch_desktop_app(&app, &[]);
                } else {
                    desktop::launch_shell_command(app_id);
                }
            }
        }
        "launcher.launch" => {
            if let Some(app_id) = payload.get("appId").and_then(Value::as_str) {
                let cfg_ev = core.cfg.lock().ok().map(|mut c| {
                    *c.launcher
                        .launch_counts
                        .entry(app_id.to_string())
                        .or_insert(0) += 1;
                    let _ = c.save();
                    config_json(&c)
                });
                if let Some(ev) = cfg_ev {
                    core.sink.emit("config", &ev);
                }
                if let Some(app) = core
                    .catalog
                    .read()
                    .ok()
                    .and_then(|c| c.lookup(app_id).cloned())
                {
                    desktop::launch_desktop_app(&app, &[]);
                } else {
                    desktop::launch_shell_command(app_id);
                }
            }
        }
        "launcher.runShell" => {
            if let Some(cmd) = payload.get("cmd").and_then(Value::as_str) {
                desktop::launch_shell_command(cmd);
            }
        }
        "launcher.runTerminal" => {
            if let Some(cmd) = payload.get("cmd").and_then(Value::as_str) {
                let resolved = resolve_terminal_helper(cmd);
                desktop::launch_in_terminal(&resolved);
            }
        }
        "launcher.openUrl" => {
            if let Some(url) = payload.get("url").and_then(Value::as_str) {
                desktop::open_url(url);
            }
        }
        "launcher.evalBangOrMath" => {
            let query = payload.get("query").and_then(Value::as_str).unwrap_or("");
            let trimmed = query.trim();
            let math = bangs::eval_math(trimmed);
            let parsed = core.bangs.parse(trimmed);
            let bang_val = parsed.as_ref().map(|p| {
                let resolved = p.entry.as_ref().map(|e| {
                    json!({
                        "name": e.name,
                        "url": BangCatalog::resolve_url(e, &p.query),
                    })
                });
                json!({
                    "trigger": p.trigger,
                    "query": p.query,
                    "atStart": p.at_start,
                    "entry": resolved,
                })
            });
            let suggestions: Vec<Value> = if trimmed == "!" {
                core.bangs
                    .suggest("", 12)
                    .into_iter()
                    .map(|s| json!({ "trigger": s.trigger, "name": s.name }))
                    .collect()
            } else if let Some(p) = &parsed
                && p.at_start
                && p.query.is_empty()
            {
                core.bangs
                    .suggest(&p.trigger, 12)
                    .into_iter()
                    .map(|s| json!({ "trigger": s.trigger, "name": s.name }))
                    .collect()
            } else {
                Vec::new()
            };
            core.sink.emit(
                "launcherEval",
                &json!({
                    "query": query,
                    "math": math,
                    "bang": bang_val,
                    "suggestions": suggestions,
                }),
            );
        }
        "files.search" => {
            let query = payload
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let limit = payload
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(60) as usize;
            let sort_by = payload
                .get("sortBy")
                .and_then(Value::as_str)
                .unwrap_or("relevance")
                .to_string();
            let sort_desc = payload
                .get("sortDesc")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let fs = core.file_search.clone();
            let sink = core.sink.clone();
            core.rt.spawn_blocking(move || {
                let resp = fs.search(&query, limit, &sort_by, sort_desc);
                if let Ok(val) = serde_json::to_value(&resp) {
                    sink.emit("fileSearch", &val);
                }
            });
        }
        "files.preview" => {
            if let Some(path) = payload.get("path").and_then(Value::as_str) {
                let path = path.to_string();
                let fs = core.file_search.clone();
                let sink = core.sink.clone();
                core.rt.spawn_blocking(move || {
                    let resp = fs.preview(&path);
                    if let Ok(val) = serde_json::to_value(&resp) {
                        sink.emit("filePreview", &val);
                    }
                });
            }
        }
        "files.open" => {
            if let Some(path) = payload.get("path").and_then(Value::as_str) {
                desktop::open_url(path);
            }
        }
        "files.openFolder" => {
            if let Some(path) = payload.get("path").and_then(Value::as_str) {
                let p = std::path::Path::new(path);
                let target = if p.is_dir() {
                    p.to_string_lossy().to_string()
                } else {
                    p.parent()
                        .map(|d| d.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.to_string())
                };
                desktop::open_url(&target);
            }
        }
        "files.reindex" => {
            core.file_search.reindex();
            emit_local_toast(
                core.sink.clone(),
                "expd",
                "Search Everything",
                "Reindexing configured folders in background…",
                "system-search",
            );
        }
        "updates.apply" => {
            let force = payload
                .get("forceSwitch")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            core.updates.apply_update_async(force);
        }
        "updates.check" => {
            core.updates.check_updates_async(true);
        }
        "cursor.catalogRefresh" => {
            core.cursor_catalog.emit_refresh();
        }
        "cursor.install" => {
            if let Some(id) = payload.get("id").and_then(Value::as_str) {
                core.cursor_catalog.install(h, id.trim().to_string());
            }
        }
        "cursor.uninstall" => {
            if let Some(id) = payload.get("id").and_then(Value::as_str) {
                let cfg_arc = Arc::clone(&core.cfg);
                let sink = core.sink.clone();
                core.cursor_catalog.uninstall(
                    h,
                    id.trim().to_string(),
                    move |removed_id, still_installed_elsewhere| {
                        if still_installed_elsewhere {
                            return;
                        }
                        let mut reset_info = None;
                        if let Ok(mut c) = cfg_arc.lock()
                            && c.appearance.cursor_theme == removed_id
                        {
                            c.appearance.cursor_theme.clear();
                            let sz = c.appearance.cursor_size.clamp(16, 64);
                            let _ = c.save();
                            reset_info = Some((sz, config_json(&c)));
                        }
                        if let Some((sz, ev)) = reset_info {
                            sink.emit("config", &ev);
                            expressive_core::system_theme::sync_cursor_theme("", sz);
                            let _ =
                                expressive_core::compositor_config::apply_compositor_cursor("", sz);
                            let st = expressive_core::compositor_config::read_compositor_state();
                            sink.emit("compositor", &st);
                        }
                    },
                );
            }
        }
        "updates.fetchBranches" | "updates.fetchForks" => {
            core.updates.fetch_branches_async();
        }
        "updates.selectBranch" => {
            if let Some(raw) = payload.get("branch").and_then(Value::as_str) {
                let b = raw.trim().to_string();
                if !b.is_empty() {
                    let ev = if let Ok(mut c) = core.cfg.lock() {
                        c.updates.branch = b;
                        let _ = c.save();
                        Some(config_json(&c))
                    } else {
                        None
                    };
                    if let Some(ev) = ev {
                        core.sink.emit("config", &ev);
                    }
                    core.updates.refresh_local();
                    core.updates.check_updates_async(true);
                }
            }
        }
        "updates.selectSource" => {
            if let Some(raw) = payload.get("source").and_then(Value::as_str)
                && let Some(norm) = expressive_core::updater::normalize_github_repo(raw)
            {
                let ev = if let Ok(mut c) = core.cfg.lock() {
                    c.updates.source_repo = norm;
                    let _ = c.save();
                    Some(config_json(&c))
                } else {
                    None
                };
                if let Some(ev) = ev {
                    core.sink.emit("config", &ev);
                }
                core.updates.refresh_local();
                core.updates.check_updates_async(false);
            }
        }

        // System monitor (always sampled; shipped to the UI only while viewing)
        "sysmon.start" => core.sysmon.set_viewing(true),
        "sysmon.stop" => core.sysmon.set_viewing(false),
        "sysmon.widgetsStart" => core.sysmon.set_widgets_viewing(true),
        "sysmon.widgetsStop" => core.sysmon.set_widgets_viewing(false),
        "sysmon.setFilter" => {
            let filter = payload
                .get("filter")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            core.sysmon.set_filter(filter);
        }
        "sysmon.killProcess" => {
            let pid_raw = payload.get("pid").and_then(Value::as_i64);
            let start_time = payload.get("startTime").and_then(Value::as_u64);
            let force = payload
                .get("force")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let (Some(pid), Some(start_time)) = (
                pid_raw.and_then(|v| i32::try_from(v).ok()).filter(|&p| p > 1),
                start_time,
            ) else {
                let notifs = Arc::clone(&core.notifications);
                h.spawn(async move {
                    notifs
                        .push_local(
                            "expd",
                            "dialog-warning",
                            "System Monitor",
                            "Invalid process identifier",
                        )
                        .await;
                });
                return;
            };
            let sysmon = Arc::clone(&core.sysmon);
            let notifs = Arc::clone(&core.notifications);
            h.spawn(async move {
                let res = tokio::task::spawn_blocking(move || {
                    expressive_core::sysmon::kill_process(pid, start_time, force)
                })
                .await
                .unwrap_or_else(|e| Err(format!("Task error: {e}")));
                match res {
                    Ok(()) => {
                        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                        sysmon.refresh_now();
                    }
                    Err(err) => {
                        notifs
                            .push_local("expd", "dialog-warning", "System Monitor", &err)
                            .await;
                    }
                }
            });
        }

        // Generic live config updates (persisted to config.toml and re-emitted to QML)
        "features.set" => {
            let id = payload.get("id").and_then(Value::as_str).unwrap_or("");
            let Some(enabled) = payload.get("enabled").and_then(Value::as_bool) else {
                return;
            };
            let res = core.cfg.lock().ok().map(|mut c| {
                match id {
                    "topBar" => c.features.top_bar = enabled,
                    "dock" => {
                        if enabled {
                            let restore = if matches!(c.features.last_dock_mode.as_str(), "popup" | "always") {
                                c.features.last_dock_mode.clone()
                            } else {
                                "popup".to_string()
                            };
                            c.dock.mode = restore;
                        } else {
                            if matches!(c.dock.mode.as_str(), "popup" | "always") {
                                c.features.last_dock_mode = c.dock.mode.clone();
                            }
                            c.dock.mode = "off".to_string();
                        }
                    }
                    "wallpapers" => c.features.wallpapers = enabled,
                    "templates" => c.features.templates = enabled,
                    "nightLight" => c.night_light.enabled = enabled,
                    "sounds" => c.sounds.enabled = enabled,
                    "screenshots" => c.features.screenshots = enabled,
                    "power" => c.features.power = enabled,
                    "plugins" => c.features.plugins = enabled,
                    "desktopWidgets" => c.desktop.widgets_visible = enabled,
                    "notifications" => c.features.notifications = enabled,
                    "clipboard" => c.features.clipboard = enabled,
                    "emoji" => c.features.emoji = enabled,
                    "osd" => c.features.osd = enabled,
                    "calendar" => c.features.calendar = enabled,
                    _ => return None,
                }
                let _ = c.save();
                Some((c.clone(), config_json(&c)))
            }).flatten();
            if let Some((snap, ev)) = res {
                match id {
                    "wallpapers" => core.wallpaper.set_enabled(enabled),
                    "nightLight" => core.nightlight.set_enabled(enabled),
                    "sounds" => core.sounds.apply_config(snap.sounds.clone()),
                    "screenshots" => {
                        if !enabled {
                            let _ = std::process::Command::new("pkill")
                                .args(["-INT", "-x", "wf-recorder"])
                                .status();
                        }
                    }
                    "power" => {
                        if enabled {
                            core.idle.apply(snap.power.idle_lock_sec, snap.power.idle_suspend_sec);
                        } else {
                            core.idle.apply(0, 0);
                        }
                    }
                    "plugins" => {
                        core.plugins.set_master_enabled(enabled, &snap);
                    }
                    "notifications" => core.notifications.set_enabled(enabled),
                    "clipboard" => core.clipboard.set_enabled(enabled),
                    "calendar" => core.calendar.set_enabled(enabled),
                    "dock" => core.plugins.sync_runners(&snap),
                    _ => {}
                }
                core.sink.emit("config", &ev);
            }
        }
        "config.set" => {
            if let Ok(mut c) = core.cfg.lock() {
                let mut cursor_dirty = false;
                if let Some(v) = payload.get("use24hClock").and_then(Value::as_bool) {
                    c.appearance.use_24h_clock = v;
                }
                if let Some(v) = payload.get("qsThemeButton").and_then(Value::as_bool) {
                    c.appearance.qs_theme_button = v;
                }
                if let Some(v) = payload.get("fontSans").and_then(Value::as_str)
                    && !v.trim().is_empty()
                {
                    c.appearance.font_sans = v.trim().to_string();
                }
                if let Some(v) = payload.get("fontMono").and_then(Value::as_str)
                    && !v.trim().is_empty()
                {
                    c.appearance.font_mono = v.trim().to_string();
                }
                if let Some(v) = payload.get("iconTheme").and_then(Value::as_str) {
                    c.appearance.icon_theme = v.trim().to_string();
                }
                if let Some(v) = payload.get("cursorTheme").and_then(Value::as_str) {
                    let next = v.trim();
                    if expressive_core::system_theme::is_valid_cursor_theme_name(next)
                        && c.appearance.cursor_theme != next
                    {
                        c.appearance.cursor_theme = next.to_string();
                        cursor_dirty = true;
                    }
                }
                if let Some(v) = payload.get("cursorSize") {
                    let parsed = v
                        .as_u64()
                        .or_else(|| v.as_f64().map(|f| f.round().max(0.0) as u64));
                    if let Some(raw) = parsed {
                        let next = (raw as u32).clamp(16, 64);
                        if c.appearance.cursor_size != next {
                            c.appearance.cursor_size = next;
                            cursor_dirty = true;
                        }
                    }
                }
                if let Some(v) = payload.get("sortByUsage").and_then(Value::as_bool) {
                    c.launcher.sort_by_usage = v;
                }
                if let Some(v) = payload.get("launcherMonitor").and_then(Value::as_str)
                    && (v == "primary" || v == "active")
                {
                    c.launcher.monitor_mode = v.to_string();
                }
                if let Some(v) = payload.get("dockAllMonitors").and_then(Value::as_bool) {
                    c.dock.all_monitors = v;
                }
                if let Some(v) = payload.get("dockGameMode").and_then(Value::as_bool) {
                    c.dock.game_mode = v;
                }
                if let Some(v) = payload
                    .get("openWindowsInNewWorkspace")
                    .and_then(Value::as_bool)
                {
                    c.compositor.open_windows_in_new_workspace = v;
                    core.compositor.set_open_windows_in_new_workspace(v);
                }
                if let Some(arr) = payload
                    .get("forceTerminateOnClose")
                    .and_then(Value::as_array)
                {
                    let mut list = Vec::new();
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            let t = s.trim();
                            if !t.is_empty()
                                && !list.iter().any(|x: &String| x.eq_ignore_ascii_case(t))
                            {
                                list.push(t.to_string());
                            }
                        }
                    }
                    c.compositor.force_terminate_on_close = list.clone();
                    core.compositor.set_force_terminate_on_close(list);
                }
                if let Some(arr) = payload.get("dockSuppressApps").and_then(Value::as_array) {
                    let mut list = Vec::new();
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            let t = s.trim();
                            if !t.is_empty()
                                && !list.iter().any(|x: &String| x.eq_ignore_ascii_case(t))
                            {
                                list.push(t.to_string());
                            }
                        }
                    }
                    c.dock.suppress_apps = list;
                }
                let mut fs_cfg_changed = false;
                if let Some(arr) = payload.get("fileSearchRoots").and_then(Value::as_array) {
                    c.launcher.file_search_roots = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    fs_cfg_changed = true;
                }
                if let Some(arr) = payload.get("fileSearchIgnores").and_then(Value::as_array) {
                    c.launcher.file_search_ignores = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    fs_cfg_changed = true;
                }
                if fs_cfg_changed {
                    core.file_search.update_config(
                        c.launcher.file_search_roots.clone(),
                        c.launcher.file_search_ignores.clone(),
                    );
                }
                let mut updates_cfg_changed = false;
                if let Some(v) = payload.get("updatesDevMode").and_then(Value::as_bool) {
                    c.updates.dev_mode = v;
                    updates_cfg_changed = true;
                }
                if let Some(v) = payload.get("updatesAutoCompile").and_then(Value::as_bool) {
                    c.updates.auto_compile = v;
                    updates_cfg_changed = true;
                }
                if let Some(v) = payload.get("updatesRepoPath").and_then(Value::as_str) {
                    c.updates.repo_path = v.trim().to_string();
                    updates_cfg_changed = true;
                }
                if let Some(v) = payload.get("updatesSourceRepo").and_then(Value::as_str) {
                    c.updates.source_repo = expressive_core::updater::normalize_github_repo(v)
                        .unwrap_or_default();
                    updates_cfg_changed = true;
                }
                if let Some(v) = payload.get("wallpaperDir").and_then(Value::as_str)
                    && !v.trim().is_empty()
                {
                    let dir_s = v.trim().to_string();
                    c.wallpaper.dir = dir_s.clone();
                    core.wallpaper.set_dir(&dir_s);
                }
                if let Some(v) = payload.get("rotateIntervalSec").and_then(Value::as_u64) {
                    let sec = v.clamp(30, 86_400);
                    c.wallpaper.rotate_interval_sec = sec;
                    core.wallpaper.set_rotate_interval(sec);
                }
                if let Some(v) = payload.get("rotateOrder").and_then(Value::as_str)
                    && (v == "random" || v == "alphabetical")
                {
                    c.wallpaper.rotate_order = v.to_string();
                    core.wallpaper.set_rotate_order(v);
                }
                if let Some(v) = payload.get("wallpaperTransition").and_then(Value::as_str)
                    && matches!(
                        v,
                        "grow"
                            | "outer"
                            | "fade"
                            | "wipe"
                            | "wave"
                            | "slide"
                            | "left"
                            | "right"
                            | "top"
                            | "bottom"
                            | "any"
                            | "random"
                            | "none"
                    )
                {
                    c.wallpaper.transition = v.to_string();
                    core.wallpaper.set_transition(v);
                }
                if let Some(v) = payload.get("colorScheme").and_then(Value::as_str)
                    && v.starts_with("scheme-")
                {
                    c.wallpaper.color_scheme = v.to_string();
                    let dark = core.dark_mode.load(Ordering::Relaxed);
                    core.wallpaper.set_color_scheme(v, dark);
                }
                if let Some(v) = payload.get("dockTooltips").and_then(Value::as_str)
                    && matches!(v, "none" | "name" | "window")
                {
                    c.dock.tooltips = v.to_string();
                }
                if let Some(arr) = payload.get("topBarItems").and_then(Value::as_array) {
                    let list: Vec<String> = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.to_string())
                        .collect();
                    if !list.is_empty() {
                        c.bar.top_bar_items = list;
                    }
                }
                let mut touched_bar_sections = false;
                if let Some(arr) = payload.get("topBarLeft").and_then(Value::as_array) {
                    c.bar.top_bar_left = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.to_string())
                        .collect();
                    touched_bar_sections = true;
                }
                if let Some(arr) = payload.get("topBarCenter").and_then(Value::as_array) {
                    c.bar.top_bar_center = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.to_string())
                        .collect();
                    touched_bar_sections = true;
                }
                if let Some(arr) = payload.get("topBarRight").and_then(Value::as_array) {
                    c.bar.top_bar_right = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.to_string())
                        .collect();
                    touched_bar_sections = true;
                }
                if touched_bar_sections {
                    c.bar.normalize_top_bar_sections();
                }
                if let Some(v) = payload.get("barHeight").and_then(Value::as_u64) {
                    c.bar.height = (v as u32).clamp(26, 56);
                }
                if let Some(v) = payload.get("barEdgeMargin").and_then(Value::as_u64) {
                    c.bar.edge_margin = (v as u32).clamp(0, 48);
                }
                if let Some(v) = payload.get("barSectionSpacing").and_then(Value::as_u64) {
                    c.bar.section_spacing = (v as u32).clamp(0, 24);
                }
                if let Some(v) = payload.get("barPosition").and_then(Value::as_str)
                    && matches!(v, "top" | "bottom")
                {
                    c.bar.position = v.to_string();
                }
                if let Some(v) = payload.get("barBgStyle").and_then(Value::as_str)
                    && matches!(v, "gradient" | "solid" | "floating" | "transparent")
                {
                    c.bar.bg_style = v.to_string();
                }
                if let Some(v) = payload.get("barBgOpacity").and_then(Value::as_f64) {
                    c.bar.bg_opacity = v.clamp(0.0, 1.0);
                }
                if let Some(v) = payload.get("barPillOpacity").and_then(Value::as_f64) {
                    c.bar.pill_opacity = v.clamp(0.0, 1.0);
                }
                if let Some(v) = payload.get("barPillRadius").and_then(Value::as_i64) {
                    c.bar.pill_radius = if v < 0 { -1 } else { (v as i32).clamp(0, 24) };
                }
                if let Some(v) = payload.get("barPillBorderWidth").and_then(Value::as_u64) {
                    c.bar.pill_border_width = (v as u32).clamp(0, 6);
                }
                if let Some(v) = payload.get("barPillSurfaceMode").and_then(Value::as_str)
                    && matches!(v, "default" | "filled" | "border")
                {
                    c.bar.pill_surface_mode = v.to_string();
                }
                if let Some(obj) = payload.get("barPillOverrideSet").and_then(Value::as_object)
                    && let Some(id) = obj.get("id").and_then(Value::as_str)
                    && expressive_core::config::ALL_TOP_BAR_ITEMS.contains(&id)
                {
                    let entry = c.bar.pill_overrides.entry(id.to_string()).or_default();
                    if let Some(s) = obj.get("surface").and_then(Value::as_str)
                        && matches!(s, "" | "none" | "filled" | "border")
                    {
                        entry.surface = s.to_string();
                    }
                    if let Some(bw) = obj.get("borderWidth").and_then(Value::as_i64) {
                        entry.border_width = if bw < 0 { -1 } else { (bw as i32).clamp(0, 6) };
                    }
                    if let Some(bt) = obj.get("bgTone").and_then(Value::as_str)
                        && matches!(
                            bt,
                            "" | "surface"
                                | "primary"
                                | "primaryContainer"
                                | "secondary"
                                | "secondaryContainer"
                                | "tertiary"
                        )
                    {
                        entry.bg_tone = bt.to_string();
                    }
                    if entry.surface.is_empty()
                        && entry.border_width < 0
                        && entry.bg_tone.is_empty()
                    {
                        c.bar.pill_overrides.remove(id);
                    }
                }
                if let Some(v) = payload.get("mediaDynamicColor").and_then(Value::as_bool) {
                    c.bar.media_dynamic_color = v;
                }
                if let Some(v) = payload.get("clockShowSeconds").and_then(Value::as_bool) {
                    c.bar.clock_show_seconds = v;
                }
                if let Some(v) = payload.get("clockShowDate").and_then(Value::as_bool) {
                    c.bar.clock_show_date = v;
                }
                if let Some(v) = payload.get("clockDateFormat").and_then(Value::as_str)
                    && matches!(v, "short" | "numeric" | "iso" | "weekday" | "custom")
                {
                    c.bar.clock_date_format = v.to_string();
                }
                if let Some(v) = payload.get("clockStrftime").and_then(Value::as_str) {
                    let s: String = v.chars().take(128).collect();
                    c.bar.clock_strftime = s;
                }
                if let Some(v) = payload.get("calendarEventAction").and_then(Value::as_str)
                    && matches!(v, "button" | "link" | "none")
                {
                    c.bar.calendar_event_action = v.to_string();
                }
                if let Some(v) = payload.get("wsHideEmpty").and_then(Value::as_bool) {
                    c.bar.ws_hide_empty = v;
                }
                if let Some(v) = payload.get("wsShowScratchpads").and_then(Value::as_bool) {
                    c.bar.ws_show_scratchpads = v;
                }
                if let Some(v) = payload.get("wsScrollSwitch").and_then(Value::as_bool) {
                    c.bar.ws_scroll_switch = v;
                }
                if let Some(v) = payload.get("mediaAlwaysShow").and_then(Value::as_bool) {
                    c.bar.media_always_show = v;
                }
                if let Some(v) = payload.get("mediaShowArtist").and_then(Value::as_bool) {
                    c.bar.media_show_artist = v;
                }
                if let Some(v) = payload.get("mediaMaxWidth").and_then(Value::as_u64) {
                    c.bar.media_max_width = (v as u32).clamp(100, 360);
                }
                if let Some(v) = payload.get("mediaShowPlayControls").and_then(Value::as_bool) {
                    c.bar.media_show_play_controls = v;
                }
                if let Some(v) = payload.get("mediaRightClickVolume").and_then(Value::as_bool) {
                    c.bar.media_right_click_volume = v;
                }
                if let Some(v) = payload.get("statusShowAudio").and_then(Value::as_bool) {
                    c.bar.status_show_audio = v;
                }
                if let Some(v) = payload.get("statusShowNetwork").and_then(Value::as_bool) {
                    c.bar.status_show_network = v;
                }
                if let Some(v) = payload.get("statusShowBluetooth").and_then(Value::as_bool) {
                    c.bar.status_show_bluetooth = v;
                }
                if let Some(v) = payload.get("statusShowBattery").and_then(Value::as_bool) {
                    c.bar.status_show_battery = v;
                }
                if let Some(v) = payload.get("statusShowBatteryPct").and_then(Value::as_bool) {
                    c.bar.status_show_battery_pct = v;
                }
                if let Some(v) = payload.get("statusShowVolumePct").and_then(Value::as_bool) {
                    c.bar.status_show_volume_pct = v;
                }
                if let Some(v) = payload.get("notifHideWhenEmpty").and_then(Value::as_bool) {
                    c.bar.notif_hide_when_empty = v;
                }
                if let Some(v) = payload.get("notifShowBadge").and_then(Value::as_bool) {
                    c.bar.notif_show_badge = v;
                }
                if let Some(v) = payload.get("trayIconSize").and_then(Value::as_u64) {
                    c.bar.tray_icon_size = (v as u32).clamp(12, 24);
                }
                if let Some(v) = payload.get("kbAlwaysShow").and_then(Value::as_bool) {
                    c.bar.kb_always_show = v;
                }
                if let Some(arr) = payload.get("qsTiles").and_then(Value::as_array) {
                    let list: Vec<String> = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.to_string())
                        .collect();
                    if !list.is_empty() {
                        c.bar.qs_tiles = list;
                    }
                }
                if let Some(obj) = payload.get("qsTileSpans").and_then(Value::as_object) {
                    for (k, v) in obj {
                        if let Some(sp) = v.as_u64() {
                            c.bar.qs_tile_spans.insert(k.clone(), if sp <= 1 { 1 } else { 2 });
                        }
                    }
                }
                if let Some(v) = payload.get("morphDampingRatio").and_then(Value::as_f64) {
                    c.motion.morph_damping_ratio = v.clamp(0.35, 1.5);
                }
                if let Some(v) = payload.get("springsEnabled").and_then(Value::as_bool) {
                    c.motion.springs_enabled = v;
                }
                if let Some(v) = payload.get("morphStiffness").and_then(Value::as_f64) {
                    c.motion.morph_stiffness = v.clamp(120.0, 900.0);
                }
                if let Some(v) = payload.get("popDampingRatio").and_then(Value::as_f64) {
                    c.motion.pop_damping_ratio = v.clamp(0.35, 1.5);
                }
                if let Some(v) = payload.get("popStiffness").and_then(Value::as_f64) {
                    c.motion.pop_stiffness = v.clamp(120.0, 900.0);
                }
                if payload.get("resetMotion").and_then(Value::as_bool).unwrap_or(false) {
                    c.motion = expressive_core::config::MotionConfig::default();
                }
                if let Some(v) = payload.get("nightLightEnabled").and_then(Value::as_bool) {
                    c.night_light.enabled = v;
                }
                if let Some(v) = payload.get("nightLightTemp").and_then(Value::as_u64) {
                    c.night_light.temperature_k = (v as u32).clamp(2000, 6500);
                }
                if let Some(v) = payload.get("screenshotDir").and_then(Value::as_str)
                    && !v.trim().is_empty()
                {
                    c.screenshots.dir = v.trim().to_string();
                }
                if let Some(v) = payload.get("screenshotFormat").and_then(Value::as_str)
                    && matches!(v, "png" | "jpg" | "webp")
                {
                    c.screenshots.format = v.to_string();
                }
                if let Some(v) = payload.get("screenshotCopyClipboard").and_then(Value::as_bool) {
                    c.screenshots.copy_to_clipboard = v;
                }
                if let Some(v) = payload.get("screenshotInstant").and_then(Value::as_bool) {
                    c.screenshots.instant_on_release = v;
                }
                if let Some(v) = payload.get("screenshotWindowSnap").and_then(Value::as_bool) {
                    c.screenshots.window_snap = v;
                }
                if let Some(v) = payload.get("screenshotDelaySec").and_then(Value::as_u64) {
                    c.screenshots.delay_sec = (v as u32).min(30);
                }
                if let Some(v) = payload.get("screenshotMoveKey").and_then(Value::as_str)
                    && (v == "shift" || v == "ctrl")
                {
                    c.screenshots.move_key = v.to_string();
                }
                if let Some(v) = payload.get("screenshotStickyCorners").and_then(Value::as_bool) {
                    c.screenshots.sticky_corners = v;
                }
                if let Some(v) = payload.get("screenshotStickyCornerMargin").and_then(Value::as_u64) {
                    c.screenshots.sticky_corner_margin = (v as u32).clamp(4, 24);
                }
                if let Some(v) = payload.get("screenshotShowCrosshair").and_then(Value::as_bool) {
                    c.screenshots.show_crosshair = v;
                }
                if let Some(v) = payload.get("screenshotShowLoupe").and_then(Value::as_bool) {
                    c.screenshots.show_loupe = v;
                }
                if let Some(v) = payload.get("colorPickerFormat").and_then(Value::as_str)
                    && matches!(v, "hex" | "rgb" | "hsl")
                {
                    c.screenshots.color_picker_format = v.to_string();
                }
                if let Some(arr) = payload.get("recentColors").and_then(Value::as_array) {
                    let list: Vec<String> = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .filter(|s| s.starts_with('#') && (s.len() == 7 || s.len() == 4))
                        .take(6)
                        .map(|s| s.to_uppercase())
                        .collect();
                    c.screenshots.recent_colors = list;
                }
                if let Some(v) = payload.get("batteryWarnThreshold").and_then(Value::as_u64) {
                    c.power.battery_warn_threshold = (v as u32).clamp(5, 40);
                }
                let mut idle_dirty = false;
                if let Some(v) = payload.get("desktopWidgetsVisible").and_then(Value::as_bool) {
                    c.desktop.widgets_visible = v;
                }
                if let Some(arr) = payload.get("desktopWidgets").and_then(Value::as_array) {
                    let mut list = Vec::with_capacity(arr.len());
                    for item in arr {
                        let Some(obj) = item.as_object() else { continue; };
                        let uid = obj.get("uid").and_then(Value::as_str).unwrap_or("").trim().to_string();
                        let widget_type = obj.get("type").and_then(Value::as_str).unwrap_or("clock").trim().to_string();
                        if uid.is_empty() || widget_type.is_empty() {
                            continue;
                        }
                        let x = obj.get("x").and_then(Value::as_f64).unwrap_or(24.0).round() as i32;
                        let y = obj.get("y").and_then(Value::as_f64).unwrap_or(52.0).round() as i32;
                        list.push(expressive_core::config::DesktopWidgetItem {
                            uid,
                            widget_type,
                            x: x.max(0),
                            y: y.max(0),
                        });
                    }
                    c.desktop.widgets = list;
                    // Prune orphaned [plugins.instances.<uid>] entries no longer referenced by widgets or bar slots.
                    let mut live_ids: std::collections::HashSet<String> = c
                        .desktop
                        .widgets
                        .iter()
                        .map(|w| w.uid.clone())
                        .collect();
                    for item in c
                        .bar
                        .top_bar_left
                        .iter()
                        .chain(c.bar.top_bar_center.iter())
                        .chain(c.bar.top_bar_right.iter())
                    {
                        live_ids.insert(item.clone());
                    }
                    c.plugins
                        .instances
                        .retain(|k, _| live_ids.contains(k));
                }
                if let Some(v) = payload.get("idleLockSec").and_then(Value::as_u64) {
                    c.power.idle_lock_sec = v as u32;
                    idle_dirty = true;
                }
                if let Some(v) = payload.get("idleLockGraceSec").and_then(Value::as_u64) {
                    c.power.idle_lock_grace_sec = (v as u32).min(60);
                }
                if let Some(v) = payload.get("idleSuspendSec").and_then(Value::as_u64) {
                    c.power.idle_suspend_sec = v as u32;
                    idle_dirty = true;
                }
                if let Some(v) = payload.get("experimentalLock").and_then(Value::as_bool) {
                    c.power.experimental_lock = v;
                }
                if let Some(v) = payload.get("lockRequirePassword").and_then(Value::as_bool) {
                    c.power.lock_require_password = v;
                }
                if let Some(v) = payload.get("secondaryLockDisplay").and_then(Value::as_str)
                    && matches!(v, "clock" | "wallpaper" | "mirror" | "black")
                {
                    c.power.secondary_lock_display = v.to_string();
                }
                if let Some(v) = payload.get("disabledSidebarMode").and_then(Value::as_str)
                    && matches!(v, "dim" | "hide")
                {
                    c.features.disabled_sidebar_mode = v.to_string();
                }
                let mut features_changed = false;
                if let Some(v) = payload.get("featureTopBar").and_then(Value::as_bool) { c.features.top_bar = v; features_changed = true; }
                if let Some(v) = payload.get("featureWallpapers").and_then(Value::as_bool) { c.features.wallpapers = v; core.wallpaper.set_enabled(v); features_changed = true; }
                if let Some(v) = payload.get("featureTemplates").and_then(Value::as_bool) { c.features.templates = v; features_changed = true; }
                if let Some(v) = payload.get("featureScreenshots").and_then(Value::as_bool) {
                    c.features.screenshots = v;
                    if !v {
                        let _ = std::process::Command::new("pkill").args(["-INT", "-x", "wf-recorder"]).status();
                    }
                    features_changed = true;
                }
                if let Some(v) = payload.get("featurePower").and_then(Value::as_bool) {
                    c.features.power = v;
                    idle_dirty = true;
                    features_changed = true;
                }
                if let Some(v) = payload.get("featurePlugins").and_then(Value::as_bool) { c.features.plugins = v; features_changed = true; }
                if let Some(v) = payload.get("featureNotifications").and_then(Value::as_bool) { c.features.notifications = v; core.notifications.set_enabled(v); features_changed = true; }
                if let Some(v) = payload.get("featureClipboard").and_then(Value::as_bool) { c.features.clipboard = v; core.clipboard.set_enabled(v); features_changed = true; }
                if let Some(v) = payload.get("featureEmoji").and_then(Value::as_bool) { c.features.emoji = v; features_changed = true; }
                if let Some(v) = payload.get("featureOsd").and_then(Value::as_bool) { c.features.osd = v; features_changed = true; }
                if let Some(v) = payload.get("featureCalendar").and_then(Value::as_bool) { c.features.calendar = v; core.calendar.set_enabled(v); features_changed = true; }
                if idle_dirty {
                    if c.features.power {
                        core.idle.apply(c.power.idle_lock_sec, c.power.idle_suspend_sec);
                    } else {
                        core.idle.apply(0, 0);
                    }
                }
                let cursor_sync = if cursor_dirty {
                    Some((
                        c.appearance.cursor_theme.clone(),
                        c.appearance.cursor_size.clamp(16, 64),
                    ))
                } else {
                    None
                };
                let _ = c.save();
                let ev = config_json(&c);
                let snap = c.clone();
                drop(c);
                core.sink.emit("config", &ev);
                if features_changed {
                    core.plugins.set_master_enabled(snap.features.plugins, &snap);
                }
                core.plugins.sync_runners(&snap);
                if updates_cfg_changed {
                    core.updates.refresh_local();
                }
                if let Some((ct, cs)) = cursor_sync {
                    let _ = core.cursor_apply_tx.send(Some((ct, cs)));
                }
            }
        }
        "plugin.setConfig" => {
            let plugin_id = payload.get("pluginId").and_then(Value::as_str).unwrap_or("");
            let instance_id = payload.get("instanceId").and_then(Value::as_str).unwrap_or("");
            let key = payload.get("key").and_then(Value::as_str).unwrap_or("");
            let scope = payload.get("scope").and_then(Value::as_str).unwrap_or("instance");
            if !key.is_empty() && plugins::is_valid_id(plugin_id) {
                if let Ok(mut c) = core.cfg.lock() {
                    let val = payload.get("value").cloned().unwrap_or(Value::Null);
                    let target = if scope == "global" || instance_id.is_empty() {
                        c.plugins.settings.entry(plugin_id.to_string()).or_default()
                    } else {
                        c.plugins.instances.entry(instance_id.to_string()).or_default()
                    };
                    if let Some(tv) = plugins::json_to_toml(&val) {
                        target.insert(key.to_string(), tv);
                    } else {
                        target.remove(key);
                    }
                    let _ = c.save();
                    let ev = config_json(&c);
                    let snap = c.clone();
                    drop(c);
                    core.sink.emit("config", &ev);
                    core.plugins.on_config_changed(plugin_id, &snap);
                }
            }
        }
        "plugin.refresh" => {
            if let Some(pid) = payload.get("pluginId").and_then(Value::as_str) {
                let sid = payload.get("slotId").and_then(Value::as_str);
                let _ = core.plugins.refresh(pid, sid);
            }
        }
        "plugin.reload" => {
            let snap_cfg = core.cfg.lock().ok().map(|c| c.clone());
            if let Some(c) = snap_cfg {
                if let Some(pid) = payload.get("pluginId").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    if let Ok(snap) = core.plugins.reload_one(pid, &c) {
                        core.sink.emit("plugins", &snap);
                        core.sink.emit("clearQmlCache", &json!({}));
                    }
                } else {
                    let snap = core.plugins.reload(&c);
                    core.sink.emit("plugins", &snap);
                    core.sink.emit("clearQmlCache", &json!({}));
                }
            }
        }
        "plugin.enable" => {
            if let Some(pid) = payload.get("pluginId").and_then(Value::as_str) {
                let res = core.cfg.lock().ok().map(|mut c| {
                    let ev = if !c.plugins.enabled.iter().any(|x| x == pid) {
                        c.plugins.enabled.push(pid.to_string());
                        let _ = c.save();
                        Some(config_json(&c))
                    } else {
                        None
                    };
                    (c.clone(), ev)
                });
                if let Some((c, ev)) = res {
                    if let Some(ev) = ev {
                        core.sink.emit("config", &ev);
                    }
                    let snap = core.plugins.reload(&c);
                    core.sink.emit("plugins", &snap);
                }
            }
        }
        "plugin.disable" => {
            if let Some(pid) = payload.get("pluginId").and_then(Value::as_str) {
                let res = core.cfg.lock().ok().map(|mut c| {
                    c.plugins.enabled.retain(|x| x != pid);
                    let _ = c.save();
                    let ev = config_json(&c);
                    (c.clone(), ev)
                });
                if let Some((c, ev)) = res {
                    core.sink.emit("config", &ev);
                    let snap = core.plugins.reload(&c);
                    core.sink.emit("plugins", &snap);
                }
            }
        }
        "plugin.run" => {
            if let Some(arr) = payload.get("args").and_then(Value::as_array) {
                let args: Vec<String> = arr
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|s| s.to_string())
                    .collect();
                let pid = payload.get("pluginId").and_then(Value::as_str);
                let inst = payload.get("instanceId").and_then(Value::as_str);
                let run_id = payload
                    .get("runId")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let on_done: Option<Box<dyn FnOnce(bool, i32, String, String) + Send>> =
                    run_id.map(|rid| {
                        let sink = core.sink.clone();
                        let pid_s = pid.unwrap_or("").to_string();
                        Box::new(move |ok, exit_code, stdout, stderr| {
                            sink.emit(
                                "pluginRunResult",
                                &json!({
                                    "runId": rid,
                                    "pluginId": pid_s,
                                    "ok": ok,
                                    "exitCode": exit_code,
                                    "stdout": stdout,
                                    "stderr": stderr,
                                }),
                            );
                        }) as Box<dyn FnOnce(bool, i32, String, String) + Send>
                    });
                core.plugins.run_for_plugin(pid, inst, &args, on_done);
            }
        }
        "plugin.openUrl" => {
            if let Some(url) = payload.get("url").and_then(Value::as_str)
                && (url.starts_with("https://") || url.starts_with("http://"))
            {
                let _ = std::process::Command::new("xdg-open")
                    .arg(url)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
            }
        }
        "plugin.copy" => {
            if let Some(text) = payload.get("text").and_then(Value::as_str) {
                let text = text.to_string();
                h.spawn(async move {
                    if let Ok(mut child) = tokio::process::Command::new("wl-copy")
                        .stdin(std::process::Stdio::piped())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                    {
                        if let Some(mut stdin) = child.stdin.take() {
                            use tokio::io::AsyncWriteExt;
                            let _ = stdin.write_all(text.as_bytes()).await;
                        }
                        let _ = child.wait().await;
                    }
                });
            }
        }
        "plugin.openDir" => {
            let dir = plugins::plugins_dir();
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::process::Command::new("xdg-open")
                .arg(&dir)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        }
        "plugin.clearCache" => {
            plugins::clear_all_caches();
        }
        "plugin.storage.set" => {
            let pid = payload.get("pluginId").and_then(Value::as_str).unwrap_or("");
            let key = payload.get("key").and_then(Value::as_str).unwrap_or("");
            let val = payload.get("value").cloned().unwrap_or(Value::Null);
            if plugins::write_plugin_storage_key(pid, key, val).is_ok() {
                core.sink.emit("plugins", &core.plugins.snapshot());
            }
        }
        "plugin.http" => {
            let req_id = payload.get("reqId").and_then(Value::as_str).unwrap_or("").to_string();
            let pid = payload.get("pluginId").and_then(Value::as_str).unwrap_or("").to_string();
            let method = payload.get("method").and_then(Value::as_str).unwrap_or("GET").to_uppercase();
            let url = payload.get("url").and_then(Value::as_str).unwrap_or("").to_string();
            let body = payload.get("body").and_then(Value::as_str).map(str::to_string);
            let timeout_sec = payload.get("timeoutSec").and_then(Value::as_u64).unwrap_or(10).clamp(1, 30);
            let headers: Vec<(String, String)> = payload
                .get("headers")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            if !req_id.is_empty() && (url.starts_with("https://") || url.starts_with("http://")) {
                let sink = core.sink.clone();
                h.spawn(async move {
                    let (ok, status, text, err) =
                        plugins::http_request(&method, &url, body, headers, timeout_sec).await;
                    sink.emit(
                        "pluginHttpResult",
                        &json!({
                            "reqId": req_id,
                            "pluginId": pid,
                            "ok": ok,
                            "status": status,
                            "body": text,
                            "error": err,
                        }),
                    );
                });
            }
        }
        "plugin.pw.listNodes" => {
            let req_id = payload.get("reqId").and_then(Value::as_str).unwrap_or("").to_string();
            let pid = payload.get("pluginId").and_then(Value::as_str).unwrap_or("").to_string();
            let media_class = payload
                .get("mediaClass")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string);
            let pw = Arc::clone(&core.pw_bridge);
            let sink = core.sink.clone();
            h.spawn(async move {
                let res = pw.list_nodes(media_class).await;
                let (ok, data, error) = match res {
                    Ok(nodes) => (true, json!(nodes), String::new()),
                    Err(e) => (false, Value::Null, e),
                };
                if !req_id.is_empty() {
                    sink.emit(
                        "pluginPwResult",
                        &json!({ "reqId": req_id, "pluginId": pid, "ok": ok, "data": data, "error": error }),
                    );
                }
            });
        }
        "plugin.pw.getNodeParams" => {
            let req_id = payload.get("reqId").and_then(Value::as_str).unwrap_or("").to_string();
            let pid = payload.get("pluginId").and_then(Value::as_str).unwrap_or("").to_string();
            let node_ref = payload.get("node").and_then(PwNodeRef::from_json);
            let pw = Arc::clone(&core.pw_bridge);
            let sink = core.sink.clone();
            h.spawn(async move {
                let (ok, data, error) = match node_ref {
                    Some(nr) => match pw.get_node_params(nr).await {
                        Ok(p) => (true, json!(p), String::new()),
                        Err(e) => (false, Value::Null, e),
                    },
                    None => (false, Value::Null, "missing or invalid node reference".to_string()),
                };
                if !req_id.is_empty() {
                    sink.emit(
                        "pluginPwResult",
                        &json!({ "reqId": req_id, "pluginId": pid, "ok": ok, "data": data, "error": error }),
                    );
                }
            });
        }
        "plugin.pw.setNodeParams" => {
            let req_id = payload.get("reqId").and_then(Value::as_str).unwrap_or("").to_string();
            let pid = payload.get("pluginId").and_then(Value::as_str).unwrap_or("").to_string();
            let node_ref = payload.get("node").and_then(PwNodeRef::from_json);
            let params = payload
                .get("params")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let pw = Arc::clone(&core.pw_bridge);
            let sink = core.sink.clone();
            h.spawn(async move {
                let (ok, error) = match node_ref {
                    Some(nr) => match pw.set_node_params(nr, params).await {
                        Ok(()) => (true, String::new()),
                        Err(e) => (false, e),
                    },
                    None => (false, "missing or invalid node reference".to_string()),
                };
                if !req_id.is_empty() {
                    sink.emit(
                        "pluginPwResult",
                        &json!({ "reqId": req_id, "pluginId": pid, "ok": ok, "data": Value::Null, "error": error }),
                    );
                }
            });
        }
        "plugin.pw.setDefaultNode" => {
            let req_id = payload.get("reqId").and_then(Value::as_str).unwrap_or("").to_string();
            let pid = payload.get("pluginId").and_then(Value::as_str).unwrap_or("").to_string();
            let node_ref = payload.get("node").and_then(PwNodeRef::from_json);
            let pw = Arc::clone(&core.pw_bridge);
            let sink = core.sink.clone();
            h.spawn(async move {
                let (ok, error) = match node_ref {
                    Some(nr) => match pw.set_default_node(nr).await {
                        Ok(()) => (true, String::new()),
                        Err(e) => (false, e),
                    },
                    None => (false, "missing or invalid node reference".to_string()),
                };
                if !req_id.is_empty() {
                    sink.emit(
                        "pluginPwResult",
                        &json!({ "reqId": req_id, "pluginId": pid, "ok": ok, "data": Value::Null, "error": error }),
                    );
                }
            });
        }
        "plugin.pw.setMute" => {
            let req_id = payload.get("reqId").and_then(Value::as_str).unwrap_or("").to_string();
            let pid = payload.get("pluginId").and_then(Value::as_str).unwrap_or("").to_string();
            let node_ref = payload.get("node").and_then(PwNodeRef::from_json);
            let muted = payload.get("muted").and_then(Value::as_bool).unwrap_or(false);
            let pw = Arc::clone(&core.pw_bridge);
            let sink = core.sink.clone();
            h.spawn(async move {
                let (ok, error) = match node_ref {
                    Some(nr) => match pw.set_mute(nr, muted).await {
                        Ok(()) => (true, String::new()),
                        Err(e) => (false, e),
                    },
                    None => (false, "missing or invalid node reference".to_string()),
                };
                if !req_id.is_empty() {
                    sink.emit(
                        "pluginPwResult",
                        &json!({ "reqId": req_id, "pluginId": pid, "ok": ok, "data": Value::Null, "error": error }),
                    );
                }
            });
        }
        "plugin.pw.setVolume" => {
            let req_id = payload.get("reqId").and_then(Value::as_str).unwrap_or("").to_string();
            let pid = payload.get("pluginId").and_then(Value::as_str).unwrap_or("").to_string();
            let node_ref = payload.get("node").and_then(PwNodeRef::from_json);
            let volume = payload.get("volume").and_then(Value::as_f64).unwrap_or(1.0) as f32;
            let pw = Arc::clone(&core.pw_bridge);
            let sink = core.sink.clone();
            h.spawn(async move {
                let (ok, error) = match node_ref {
                    Some(nr) => match pw.set_volume(nr, volume).await {
                        Ok(()) => (true, String::new()),
                        Err(e) => (false, e),
                    },
                    None => (false, "missing or invalid node reference".to_string()),
                };
                if !req_id.is_empty() {
                    sink.emit(
                        "pluginPwResult",
                        &json!({ "reqId": req_id, "pluginId": pid, "ok": ok, "data": Value::Null, "error": error }),
                    );
                }
            });
        }
        "plugin.pw.subscribeMeter" => {
            let req_id = payload.get("reqId").and_then(Value::as_str).unwrap_or("").to_string();
            let pid = payload.get("pluginId").and_then(Value::as_str).unwrap_or("").to_string();
            let sub_id = payload.get("subId").and_then(Value::as_str).unwrap_or("").to_string();
            let target_node = payload.get("targetNode").and_then(PwNodeRef::from_json);
            let rate_hz = payload.get("rateHz").and_then(Value::as_f64).unwrap_or(30.0) as f32;
            let pw = Arc::clone(&core.pw_bridge);
            let sink = core.sink.clone();
            h.spawn(async move {
                let (ok, data, error) = if sub_id.is_empty() {
                    (false, Value::Null, "missing subId".to_string())
                } else if let Some(nr) = target_node {
                    match pw.subscribe_meter(sub_id.clone(), nr, rate_hz).await {
                        Ok(()) => (true, json!({ "subId": sub_id }), String::new()),
                        Err(e) => (false, Value::Null, e),
                    }
                } else {
                    (false, Value::Null, "missing or invalid targetNode".to_string())
                };
                if !req_id.is_empty() {
                    sink.emit(
                        "pluginPwResult",
                        &json!({ "reqId": req_id, "pluginId": pid, "ok": ok, "data": data, "error": error }),
                    );
                }
            });
        }
        "plugin.pw.unsubscribeMeter" => {
            if let Some(sub_id) = payload.get("subId").and_then(Value::as_str)
                && !sub_id.is_empty()
            {
                core.pw_bridge.unsubscribe_meter(sub_id.to_string());
            }
        }
        "plugin.catalog.refresh" => {
            let force = payload.get("force").and_then(Value::as_bool).unwrap_or(false);
            let extra = core
                .cfg
                .lock()
                .map(|c| c.plugins.registries.clone())
                .unwrap_or_default();
            let installed_versions: std::collections::HashMap<String, String> = {
                let snap = core.plugins.snapshot();
                let mut map = std::collections::HashMap::new();
                if let Some(items) = snap.get("items").and_then(Value::as_object) {
                    for (id, rec) in items {
                        if let Some(v) = rec.get("version").and_then(Value::as_str) {
                            map.insert(id.clone(), v.to_string());
                        }
                    }
                }
                map
            };
            let sink = core.sink.clone();
            h.spawn(async move {
                let all_regs = expressive_core::plugins_registry::effective_registries(&extra);
                let (views, errs) = expressive_core::plugins_registry::fetch_all_catalogs(
                    &extra,
                    &installed_versions,
                    force,
                )
                .await;
                sink.emit(
                    "pluginCatalog",
                    &expressive_core::plugins_registry::catalog_snapshot_json(
                        &views, &errs, &all_regs,
                    ),
                );
            });
        }
        "plugin.catalog.install" => {
            if let Some(pid) = payload.get("pluginId").and_then(Value::as_str) {
                let pid = pid.to_string();
                let extra = core
                    .cfg
                    .lock()
                    .map(|c| c.plugins.registries.clone())
                    .unwrap_or_default();
                let cfg_c = Arc::clone(&core.cfg);
                let pm_c = Arc::clone(&core.plugins);
                let sink = core.sink.clone();
                h.spawn(async move {
                    let (views, _) = expressive_core::plugins_registry::fetch_all_catalogs(
                        &extra,
                        &std::collections::HashMap::new(),
                        false,
                    )
                    .await;
                    if let Some(entry) = views.iter().find(|v| v.id == pid) {
                        if expressive_core::plugins_registry::install_from_catalog(entry)
                            .await
                            .is_ok()
                        {
                            let res = cfg_c.lock().ok().map(|mut c| {
                                if !c.plugins.installed.iter().any(|x| x == &pid) {
                                    c.plugins.installed.push(pid.clone());
                                }
                                if !c.plugins.enabled.iter().any(|x| x == &pid) {
                                    c.plugins.enabled.push(pid.clone());
                                }
                                let _ = c.save();
                                let ev = config_json(&c);
                                (c.clone(), ev)
                            });
                            if let Some((c, ev)) = res {
                                sink.emit("config", &ev);
                                let snap = pm_c.reload(&c);
                                sink.emit("plugins", &snap);
                                sink.emit("clearQmlCache", &json!({}));
                            }
                        }
                    }
                });
            }
        }
        "plugin.catalog.remove" => {
            if let Some(pid) = payload.get("pluginId").and_then(Value::as_str) {
                let dir_to_remove = {
                    let snap = core.plugins.snapshot();
                    snap.get("items")
                        .and_then(|m| m.get(pid))
                        .and_then(|rec| rec.get("dir"))
                        .and_then(Value::as_str)
                        .map(std::path::PathBuf::from)
                };
                if let Some(dir) = dir_to_remove {
                    let _ = std::fs::remove_dir_all(&dir);
                    let res = core.cfg.lock().ok().map(|mut c| {
                        c.plugins.enabled.retain(|x| x != pid);
                        c.plugins.installed.retain(|x| x != pid);
                        let _ = c.save();
                        let ev = config_json(&c);
                        (c.clone(), ev)
                    });
                    if let Some((c, ev)) = res {
                        core.sink.emit("config", &ev);
                        let snap = core.plugins.reload(&c);
                        core.sink.emit("plugins", &snap);
                        core.sink.emit("clearQmlCache", &json!({}));
                    }
                }
            }
        }
        "plugin.catalog.addRegistry" => {
            if let Some(url) = payload.get("url").and_then(Value::as_str) {
                let url = url.trim().to_string();
                if url.starts_with("https://") || url.starts_with("http://") {
                    let cfg_c = Arc::clone(&core.cfg);
                    let pm_c = Arc::clone(&core.plugins);
                    let sink = core.sink.clone();
                    h.spawn(async move {
                        let (extra, cfg_ev) = match expressive_core::plugins_registry::fetch_catalog(&url, true).await {
                            Ok(_) => {
                                cfg_c
                                    .lock()
                                    .ok()
                                    .map(|mut c| {
                                        let ev = if !c.plugins.registries.iter().any(|x| x == &url)
                                            && url != expressive_core::plugins_registry::OFFICIAL_CATALOG_URL
                                        {
                                            c.plugins.registries.push(url.clone());
                                            let _ = c.save();
                                            Some(config_json(&c))
                                        } else {
                                            None
                                        };
                                        (c.plugins.registries.clone(), ev)
                                    })
                                    .unwrap_or_default()
                            }
                            Err(e) => {
                                let extra = cfg_c
                                    .lock()
                                    .map(|c| c.plugins.registries.clone())
                                    .unwrap_or_default();
                                let all_regs = expressive_core::plugins_registry::effective_registries(&extra);
                                sink.emit(
                                    "pluginCatalog",
                                    &expressive_core::plugins_registry::catalog_snapshot_json(
                                        &[],
                                        &[e],
                                        &all_regs,
                                    ),
                                );
                                return;
                            }
                        };
                        if let Some(ev) = cfg_ev {
                            sink.emit("config", &ev);
                        }
                        let installed_versions: std::collections::HashMap<String, String> = {
                            let snap = pm_c.snapshot();
                            let mut map = std::collections::HashMap::new();
                            if let Some(items) = snap.get("items").and_then(Value::as_object) {
                                for (id, rec) in items {
                                    if let Some(v) = rec.get("version").and_then(Value::as_str) {
                                        map.insert(id.clone(), v.to_string());
                                    }
                                }
                            }
                            map
                        };
                        let all_regs = expressive_core::plugins_registry::effective_registries(&extra);
                        let (views, errs) = expressive_core::plugins_registry::fetch_all_catalogs(
                            &extra,
                            &installed_versions,
                            false,
                        )
                        .await;
                        sink.emit(
                            "pluginCatalog",
                            &expressive_core::plugins_registry::catalog_snapshot_json(
                                &views, &errs, &all_regs,
                            ),
                        );
                    });
                }
            }
        }
        "plugin.catalog.removeRegistry" => {
            if let Some(url) = payload.get("url").and_then(Value::as_str)
                && url != expressive_core::plugins_registry::OFFICIAL_CATALOG_URL
            {
                let (extra, cfg_ev) = core
                    .cfg
                    .lock()
                    .ok()
                    .map(|mut c| {
                        c.plugins.registries.retain(|x| x != url);
                        let _ = c.save();
                        let ev = config_json(&c);
                        (c.plugins.registries.clone(), Some(ev))
                    })
                    .unwrap_or_default();
                if let Some(ev) = cfg_ev {
                    core.sink.emit("config", &ev);
                }
                let pm_c = Arc::clone(&core.plugins);
                let sink = core.sink.clone();
                h.spawn(async move {
                    let installed_versions: std::collections::HashMap<String, String> = {
                        let snap = pm_c.snapshot();
                        let mut map = std::collections::HashMap::new();
                        if let Some(items) = snap.get("items").and_then(Value::as_object) {
                            for (id, rec) in items {
                                if let Some(v) = rec.get("version").and_then(Value::as_str) {
                                    map.insert(id.clone(), v.to_string());
                                }
                            }
                        }
                        map
                    };
                    let all_regs = expressive_core::plugins_registry::effective_registries(&extra);
                    let (views, errs) = expressive_core::plugins_registry::fetch_all_catalogs(
                        &extra,
                        &installed_versions,
                        false,
                    )
                    .await;
                    sink.emit(
                        "pluginCatalog",
                        &expressive_core::plugins_registry::catalog_snapshot_json(
                            &views, &errs, &all_regs,
                        ),
                    );
                });
            }
        }
        "plugin.notify" => {
            let title = payload.get("title").and_then(Value::as_str).unwrap_or("Plugin").to_string();
            let body = payload.get("body").and_then(Value::as_str).unwrap_or("").to_string();
            let nh = Arc::clone(&core.notifications);
            h.spawn(async move {
                nh.push_local("expd", "dialog-information", &title, &body).await;
            });
        }
        "deps.refresh" => {
            core.wallpaper.refresh_awww();
            core.sink.emit("deps", &deps_json(""));
        }
        "deps.install" => {
            let env = expressive_core::deps::detect_env();
            let Some(pm) = env.pm else {
                core.sink.emit(
                    "deps",
                    &expressive_core::deps::deps_json("", "", &env.unsupported_reason),
                );
                return;
            };
            if !env.has_pkexec {
                core.sink.emit(
                    "deps",
                    &expressive_core::deps::deps_json("", "", &env.unsupported_reason),
                );
                return;
            }
            let (primary, pkgs) = match expressive_core::deps::resolve_install_request(&payload, pm) {
                Ok(pair) => pair,
                Err(msg) => {
                    let err_dep = payload
                        .get("ids")
                        .and_then(Value::as_array)
                        .and_then(|a| a.first())
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    core.sink.emit(
                        "deps",
                        &expressive_core::deps::deps_json("", err_dep, &msg),
                    );
                    return;
                }
            };
            let argv = pm.install_argv(&pkgs);
            let sink = core.sink.clone();
            let wallpaper = Arc::clone(&core.wallpaper);
            sink.emit("deps", &expressive_core::deps::deps_json(&primary, "", ""));
            h.spawn(async move {
                let mut cmd = tokio::process::Command::new("pkexec");
                cmd.args(&argv);
                cmd.stdout(std::process::Stdio::piped());
                cmd.stderr(std::process::Stdio::piped());
                match cmd.output().await {
                    Ok(out) if out.status.success() => {
                        wallpaper.refresh_awww();
                        sink.emit("deps", &expressive_core::deps::deps_json("", "", ""));
                    }
                    Ok(out) => {
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        let stdout = String::from_utf8_lossy(&out.stdout);
                        let msg = expressive_core::deps::extract_install_error(
                            out.status.code(),
                            &stderr,
                            &stdout,
                        );
                        sink.emit("deps", &expressive_core::deps::deps_json("", &primary, &msg));
                    }
                    Err(err) => {
                        sink.emit(
                            "deps",
                            &expressive_core::deps::deps_json(
                                "",
                                &primary,
                                &format!("Failed to launch pkexec: {err}"),
                            ),
                        );
                    }
                }
            });
        }
        "nightlight.setEnabled" => {
            let enabled = payload
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or_else(|| {
                    core.cfg.lock().map(|c| !c.night_light.enabled).unwrap_or(true)
                });
            let ev = if let Ok(mut c) = core.cfg.lock() {
                c.night_light.enabled = enabled;
                let _ = c.save();
                Some(config_json(&c))
            } else {
                None
            };
            if let Some(ev) = ev {
                core.sink.emit("config", &ev);
            }
            core.nightlight.set_enabled(enabled);
        }
        "nightlight.setSchedule" => {
            if let Some(raw_sched) = payload.get("schedule")
                && let Ok(parsed) = serde_json::from_value::<Vec<expressive_core::config::NightLightStop>>(raw_sched.clone())
            {
                let norm = expressive_core::nightlight::normalize_schedule(&parsed);
                let ev = if let Ok(mut c) = core.cfg.lock() {
                    c.night_light.schedule = norm.clone();
                    let _ = c.save();
                    Some(config_json(&c))
                } else {
                    None
                };
                if let Some(ev) = ev {
                    core.sink.emit("config", &ev);
                }
                core.nightlight.set_schedule(norm);
            }
        }
        "nightlight.addStop" => {
            let time = payload
                .get("time")
                .and_then(Value::as_str)
                .unwrap_or("21:00");
            let intensity = payload
                .get("intensity")
                .and_then(Value::as_u64)
                .unwrap_or(50)
                .min(100) as u8;
            let formatted = expressive_core::nightlight::format_time_str(time);
            let mut next_sched = None;
            let ev = if let Ok(mut c) = core.cfg.lock() {
                c.night_light.schedule.retain(|s| expressive_core::nightlight::format_time_str(&s.time) != formatted);
                c.night_light.schedule.push(expressive_core::config::NightLightStop {
                    time: formatted,
                    intensity,
                });
                c.night_light.schedule = expressive_core::nightlight::normalize_schedule(&c.night_light.schedule);
                next_sched = Some(c.night_light.schedule.clone());
                let _ = c.save();
                Some(config_json(&c))
            } else {
                None
            };
            if let Some(ev) = ev {
                core.sink.emit("config", &ev);
            }
            if let Some(sched) = next_sched {
                core.nightlight.set_schedule(sched);
            }
        }
        "nightlight.updateStop" => {
            if let Some(idx) = payload.get("index").and_then(Value::as_u64).map(|i| i as usize) {
                let mut next_sched = None;
                let ev = if let Ok(mut c) = core.cfg.lock() {
                    if idx < c.night_light.schedule.len() {
                        if let Some(t) = payload.get("time").and_then(Value::as_str) {
                            c.night_light.schedule[idx].time = expressive_core::nightlight::format_time_str(t);
                        }
                        if let Some(iv) = payload.get("intensity").and_then(Value::as_u64) {
                            c.night_light.schedule[idx].intensity = iv.min(100) as u8;
                        }
                        c.night_light.schedule = expressive_core::nightlight::normalize_schedule(&c.night_light.schedule);
                        next_sched = Some(c.night_light.schedule.clone());
                        let _ = c.save();
                        Some(config_json(&c))
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(ev) = ev {
                    core.sink.emit("config", &ev);
                }
                if let Some(sched) = next_sched {
                    core.nightlight.set_schedule(sched);
                }
            }
        }
        "nightlight.setStopIntensity" => {
            if let Some(idx) = payload.get("index").and_then(Value::as_u64).map(|i| i as usize)
                && let Some(iv) = payload.get("intensity").and_then(Value::as_u64)
            {
                let mut next_sched = None;
                let ev = if let Ok(mut c) = core.cfg.lock() {
                    if idx < c.night_light.schedule.len() {
                        c.night_light.schedule[idx].intensity = iv.min(100) as u8;
                        next_sched = Some(c.night_light.schedule.clone());
                        let _ = c.save();
                        Some(config_json(&c))
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(ev) = ev {
                    core.sink.emit("config", &ev);
                }
                if let Some(sched) = next_sched {
                    core.nightlight.set_schedule(sched);
                }
            }
        }
        "nightlight.removeStop" => {
            if let Some(idx) = payload.get("index").and_then(Value::as_u64).map(|i| i as usize) {
                let mut next_sched = None;
                let ev = if let Ok(mut c) = core.cfg.lock() {
                    if c.night_light.schedule.len() > 1 && idx < c.night_light.schedule.len() {
                        c.night_light.schedule.remove(idx);
                        next_sched = Some(c.night_light.schedule.clone());
                        let _ = c.save();
                        Some(config_json(&c))
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(ev) = ev {
                    core.sink.emit("config", &ev);
                }
                if let Some(sched) = next_sched {
                    core.nightlight.set_schedule(sched);
                }
            }
        }
        "nightlight.apply" => {
            let explicit_temp = payload
                .get("temp")
                .and_then(Value::as_u64)
                .map(|t| (t as u32).clamp(2000, 6500));
            let (enabled, temp, cfg_ev) = if let Ok(mut c) = core.cfg.lock() {
                if let Some(v) = payload.get("enabled").and_then(Value::as_bool) {
                    c.night_light.enabled = v;
                }
                if let Some(t) = explicit_temp {
                    c.night_light.temperature_k = t;
                }
                let _ = c.save();
                let ev = config_json(&c);
                (c.night_light.enabled, c.night_light.temperature_k, Some(ev))
            } else {
                (false, 4000, None)
            };
            if let Some(ev) = cfg_ev {
                core.sink.emit("config", &ev);
            }
            if explicit_temp.is_some() {
                core.nightlight.apply(enabled, temp);
            } else {
                core.nightlight.set_enabled(enabled);
            }
        }

        // Procedural UI Sounds (DSP + custom packs + evdev)
        "sound.setEnabled" => {
            let enabled = payload
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let next_cfg = core.cfg.lock().ok().map(|mut c| {
                c.sounds.enabled = enabled;
                let _ = c.save();
                (c.sounds.clone(), config_json(&c))
            });
            if let Some((sc, ev)) = next_cfg {
                core.sink.emit("config", &ev);
                core.sounds.apply_config(sc);
            }
        }
        "sound.setVolume" => {
            let vol = payload
                .get("volume")
                .or_else(|| payload.get("value"))
                .and_then(Value::as_f64);
            if let Some(v) = vol {
                let next_cfg = core.cfg.lock().ok().map(|mut c| {
                    c.sounds.volume = v.clamp(0.0, 1.0);
                    let _ = c.save();
                    (c.sounds.clone(), config_json(&c))
                });
                if let Some((sc, ev)) = next_cfg {
                    core.sink.emit("config", &ev);
                    core.sounds.apply_config(sc);
                }
            }
        }
        "sound.setProfile" => {
            if let Some(raw) = payload.get("profile").and_then(Value::as_str) {
                let clean = raw.trim();
                if !clean.is_empty()
                    && !clean.contains('/')
                    && !clean.contains('\\')
                    && !clean.contains("..")
                {
                    let next_cfg = core.cfg.lock().ok().map(|mut c| {
                        c.sounds.profile = clean.to_string();
                        let _ = c.save();
                        (c.sounds.clone(), config_json(&c))
                    });
                    if let Some((sc, ev)) = next_cfg {
                        core.sink.emit("config", &ev);
                        core.sounds.apply_config(sc);
                    }
                }
            }
        }
        "sound.setEventEnabled" => {
            if let (Some(ev), Some(enabled)) = (
                payload.get("event").and_then(Value::as_str),
                payload.get("enabled").and_then(Value::as_bool),
            ) {
                let next_cfg = core.cfg.lock().ok().and_then(|mut c| {
                    match ev {
                        "mouseClick" | "mouse_click" => c.sounds.events.mouse_click = enabled,
                        "keyPress" | "key_press" => c.sounds.events.key_press = enabled,
                        "mouseMove" | "mouse_move" => c.sounds.events.mouse_move = enabled,
                        "scrollWheel" | "scroll_wheel" | "scroll" => {
                            c.sounds.events.scroll_wheel = enabled
                        }
                        "panels" => c.sounds.events.panels = enabled,
                        "tiles" => c.sounds.events.tiles = enabled,
                        "sliders" => c.sounds.events.sliders = enabled,
                        "toggles" => c.sounds.events.toggles = enabled,
                        "settingsButtons" | "settings_buttons" => {
                            c.sounds.events.settings_buttons = enabled
                        }
                        "hover" => c.sounds.events.hover = enabled,
                        _ => return None,
                    }
                    let _ = c.save();
                    Some((c.sounds.clone(), config_json(&c)))
                });
                if let Some((sc, ev)) = next_cfg {
                    core.sink.emit("config", &ev);
                    core.sounds.apply_config(sc);
                }
            }
        }
        "sound.setEventTuning" => {
            if let Some(ev) = payload.get("event").and_then(Value::as_str) {
                let vol = payload.get("volume").and_then(Value::as_f64);
                let pitch = payload.get("pitch").and_then(Value::as_f64);
                if vol.is_some() || pitch.is_some() {
                    let next_cfg = core.cfg.lock().ok().and_then(|mut c| {
                        let slot = c.sounds.tuning.get_mut(ev)?;
                        if let Some(v) = vol {
                            slot.volume = (v.clamp(0.0, 1.5) * 100.0).round() / 100.0;
                        }
                        if let Some(p) = pitch {
                            slot.pitch = (p.clamp(0.5, 2.0) * 1000.0).round() / 1000.0;
                        }
                        let _ = c.save();
                        Some((c.sounds.clone(), config_json(&c)))
                    });
                    if let Some((sc, ev)) = next_cfg {
                        core.sink.emit("config", &ev);
                        core.sounds.apply_config(sc);
                    }
                }
            }
        }
        "sound.resetEventTuning" => {
            let ev = payload
                .get("event")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let next_cfg = core.cfg.lock().ok().and_then(|mut c| {
                if let Some(key) = ev {
                    let slot = c.sounds.tuning.get_mut(key)?;
                    *slot = expressive_core::config::SoundEventTuning::default();
                    if matches!(key, "scrollWheel" | "scroll_wheel" | "scroll") {
                        c.sounds.scroll = expressive_core::config::ScrollSoundConfig::default();
                    } else if matches!(key, "mouseMove" | "mouse_move") {
                        c.sounds.glide_roughness = 1.0;
                    }
                } else {
                    c.sounds.tuning = expressive_core::config::SoundTuningConfig::default();
                    c.sounds.scroll = expressive_core::config::ScrollSoundConfig::default();
                    c.sounds.glide_roughness = 1.0;
                }
                let _ = c.save();
                Some((c.sounds.clone(), config_json(&c)))
            });
            if let Some((sc, ev)) = next_cfg {
                core.sink.emit("config", &ev);
                core.sounds.apply_config(sc);
            }
        }
        "sound.setGlideRoughness" => {
            if let Some(v) = payload
                .get("roughness")
                .or_else(|| payload.get("value"))
                .and_then(Value::as_f64)
            {
                let next_cfg = core.cfg.lock().ok().map(|mut c| {
                    c.sounds.glide_roughness = (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
                    let _ = c.save();
                    (c.sounds.clone(), config_json(&c))
                });
                if let Some((sc, ev)) = next_cfg {
                    core.sink.emit("config", &ev);
                    core.sounds.apply_config(sc);
                }
            }
        }
        "sound.setScrollOptions" => {
            let next_cfg = core.cfg.lock().ok().map(|mut c| {
                if let Some(raw) = payload.get("style").and_then(Value::as_str) {
                    let s = raw.trim().to_ascii_lowercase();
                    if matches!(s.as_str(), "ratchet" | "crown" | "detent" | "crisp") {
                        c.sounds.scroll.style = s;
                    }
                }
                if let Some(v) = payload.get("clickiness").and_then(Value::as_f64) {
                    c.sounds.scroll.clickiness = (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
                }
                if let Some(v) = payload.get("decay").and_then(Value::as_f64) {
                    c.sounds.scroll.decay = (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
                }
                if let Some(v) = payload
                    .get("directionPitch")
                    .or_else(|| payload.get("direction_pitch"))
                    .and_then(Value::as_f64)
                {
                    c.sounds.scroll.direction_pitch = (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
                }
                if let Some(v) = payload
                    .get("speedAccent")
                    .or_else(|| payload.get("speed_accent"))
                    .and_then(Value::as_f64)
                {
                    c.sounds.scroll.speed_accent = (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
                }
                if let Some(v) = payload.get("horizontal").and_then(Value::as_bool) {
                    c.sounds.scroll.horizontal = v;
                }
                let _ = c.save();
                (c.sounds.clone(), config_json(&c))
            });
            if let Some((sc, ev)) = next_cfg {
                core.sink.emit("config", &ev);
                core.sounds.apply_config(sc);
            }
        }
        "sound.resetScrollOptions" => {
            let next_cfg = core.cfg.lock().ok().map(|mut c| {
                c.sounds.scroll = expressive_core::config::ScrollSoundConfig::default();
                let _ = c.save();
                (c.sounds.clone(), config_json(&c))
            });
            if let Some((sc, ev)) = next_cfg {
                core.sink.emit("config", &ev);
                core.sounds.apply_config(sc);
            }
        }
        "sound.setMuteOptions" => {
            let next_cfg = core.cfg.lock().ok().map(|mut c| {
                if let Some(v) = payload
                    .get("muteInFullscreen")
                    .or_else(|| payload.get("mute_in_fullscreen"))
                    .and_then(Value::as_bool)
                {
                    c.sounds.mute_in_fullscreen = v;
                }
                if let Some(v) = payload
                    .get("muteInDnd")
                    .or_else(|| payload.get("mute_in_dnd"))
                    .and_then(Value::as_bool)
                {
                    c.sounds.mute_in_dnd = v;
                }
                let _ = c.save();
                (c.sounds.clone(), config_json(&c))
            });
            if let Some((sc, ev)) = next_cfg {
                core.sink.emit("config", &ev);
                core.sounds.apply_config(sc);
            }
        }
        "sound.refreshPacks" => {
            core.sounds.refresh_packs();
        }
        "sound.play" => {
            if let Some(ev) = payload.get("event").and_then(Value::as_str) {
                let val = payload
                    .get("value")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                core.sounds.play_event(ev, val);
            }
        }
        "theme.regenerate" => {
            let cur = core.wallpaper.snapshot().current;
            let dark = core.dark_mode.load(Ordering::Relaxed);
            if !cur.is_empty() {
                core.wallpaper.apply_wallpaper(&cur, dark, true);
            }
        }
        "templates.list" => {
            let sink = core.sink.clone();
            let enabled = core
                .cfg
                .lock()
                .map(|c| c.appearance.enabled_templates.clone())
                .unwrap_or_default();
            h.spawn(async move {
                let items =
                    tokio::task::spawn_blocking(expressive_core::templates::list_available_templates)
                        .await
                        .unwrap_or_default();
                sink.emit(
                    "templates",
                    &json!({
                        "items": items,
                        "enabled": enabled,
                    }),
                );
            });
        }
        "templates.toggle" => {
            if !core.cfg.lock().map(|c| c.features.templates).unwrap_or(true) {
                return;
            }
            let id = payload
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if id.is_empty() {
                return;
            }
            let (enabled_list, turned_on, cfg_ev) = if let Ok(mut c) = core.cfg.lock() {
                let turned_on = if let Some(pos) =
                    c.appearance.enabled_templates.iter().position(|x| x == &id)
                {
                    c.appearance.enabled_templates.remove(pos);
                    false
                } else {
                    c.appearance.enabled_templates.push(id.clone());
                    true
                };
                let _ = c.save();
                let ev = config_json(&c);
                (c.appearance.enabled_templates.clone(), turned_on, Some(ev))
            } else {
                (Vec::new(), false, None)
            };
            if let Some(ev) = cfg_ev {
                core.sink.emit("config", &ev);
            }
            let dark = core.dark_mode.load(Ordering::Relaxed);
            let mode = if dark { "dark" } else { "light" };
            if turned_on {
                let one = vec![id];
                h.spawn(async move {
                    let _ = tokio::task::spawn_blocking(move || {
                        expressive_core::templates::apply_enabled_templates(&one, Some(mode));
                    })
                    .await;
                });
            } else {
                h.spawn(async move {
                    let _ = tokio::task::spawn_blocking(move || {
                        expressive_core::templates::run_template_undo(&id, mode);
                    })
                    .await;
                });
            }
            let _ = enabled_list;
        }
        "templates.apply" => {
            let (tpl_on, enabled) = core
                .cfg
                .lock()
                .map(|c| (c.features.templates, c.appearance.enabled_templates.clone()))
                .unwrap_or((true, Vec::new()));
            if !tpl_on {
                return;
            }
            let dark = core.dark_mode.load(Ordering::Relaxed);
            let mode = if dark { "dark" } else { "light" };
            h.spawn(async move {
                let _ = tokio::task::spawn_blocking(move || {
                    expressive_core::templates::apply_enabled_templates(&enabled, Some(mode));
                })
                .await;
            });
        }

        // Compositor configuration (modular adapter; currently Umbriel)
        "compositor.read" => {
            let sink = core.sink.clone();
            h.spawn(async move {
                let state = tokio::task::spawn_blocking(
                    expressive_core::compositor_config::read_compositor_state,
                )
                .await
                .unwrap_or_else(|_| json!({ "ok": false, "available": false }));
                sink.emit("compositor", &state);
            });
        }
        "compositor.patch" => {
            let sink = core.sink.clone();
            let patch = payload.clone();
            h.spawn(async move {
                let res = tokio::task::spawn_blocking(move || {
                    expressive_core::compositor_config::apply_compositor_patch(&patch)
                })
                .await
                .unwrap_or_else(|_| json!({ "ok": false, "error": "Compositor config task failed" }));
                sink.emit("compositor", &res);
            });
        }
        "compositor.openConfig" => {
            if let Some(adapter) = expressive_core::compositor_config::active_adapter()
                && let Some(path) = adapter.config_path()
            {
                let _ = std::process::Command::new("xdg-open").arg(path).spawn();
            }
        }

        // Agnostic wlr-output-management display configuration
        "displays.applyPositions" => {
            if let Some(arr) = payload.get("positions").and_then(Value::as_array) {
                let list: Vec<(String, i32, i32)> = arr
                    .iter()
                    .filter_map(|p| {
                        let name = p.get("config_name").and_then(Value::as_str)?.to_string();
                        let x = p.get("x").and_then(Value::as_i64)? as i32;
                        let y = p.get("y").and_then(Value::as_i64)? as i32;
                        Some((name, x, y))
                    })
                    .collect();
                if !list.is_empty() {
                    core.displays.apply_positions(list);
                }
            }
        }
        "displays.applyOutput" => {
            if let Some(cname) = payload.get("config_name").and_then(Value::as_str) {
                core.displays.apply_output(OutputPatch {
                    config_name: cname.to_string(),
                    enabled: payload.get("enabled").and_then(Value::as_bool),
                    width: payload.get("width").and_then(Value::as_i64).map(|v| v as i32),
                    height: payload.get("height").and_then(Value::as_i64).map(|v| v as i32),
                    refresh_mhz: payload
                        .get("refresh_mhz")
                        .and_then(Value::as_i64)
                        .map(|v| v as i32),
                    scale: payload.get("scale").and_then(Value::as_f64),
                    transform: payload
                        .get("transform")
                        .and_then(Value::as_str)
                        .map(String::from),
                    adaptive_sync: payload.get("adaptive_sync").and_then(Value::as_bool),
                });
            }
        }
        "displays.confirm" => core.displays.confirm(),
        "displays.revert" => core.displays.revert(),
        "displays.setPersist" => {
            if let Some(en) = payload.get("enabled").and_then(Value::as_bool) {
                core.displays.set_persist(en);
            }
        }
        "displays.refresh" => core.displays.refresh(),

        // Screen recording (wf-recorder)
        "capture.startRecord" => {
            if !core.cfg.lock().map(|c| c.features.screenshots).unwrap_or(true) || !has_bin("wf-recorder") {
                return;
            }
            let geometry = payload
                .get("geometry")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let output = payload
                .get("output")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let local_x = payload.get("localX").and_then(Value::as_f64).unwrap_or(0.0);
            let local_y = payload.get("localY").and_then(Value::as_f64).unwrap_or(0.0);
            let width = payload.get("width").and_then(Value::as_f64).unwrap_or(0.0);
            let height = payload.get("height").and_then(Value::as_f64).unwrap_or(0.0);
            let raw_dir = payload
                .get("dir")
                .and_then(Value::as_str)
                .unwrap_or("~/Pictures/Screenshots")
                .to_string();
            let dir_path = if let Some(rest) = raw_dir.strip_prefix("~/")
                && let Some(home) = std::env::var_os("HOME")
            {
                PathBuf::from(home).join(rest)
            } else {
                PathBuf::from(raw_dir)
            };
            let _ = std::fs::create_dir_all(&dir_path);
            let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
            let out_file = dir_path.join(format!("recording-{stamp}.mp4"));
            let out_str = out_file.to_string_lossy().to_string();
            let sink = core.sink.clone();
            let nh = Arc::clone(&core.notifications);
            h.spawn(async move {
                // Settle long enough for CaptureOverlay surfaces to fully unmap before frame 1.
                tokio::time::sleep(std::time::Duration::from_millis(120)).await;
                let audio_source = if has_bin("pactl") {
                    tokio::process::Command::new("pactl")
                        .arg("get-default-sink")
                        .output()
                        .await
                        .ok()
                        .filter(|o| o.status.success())
                        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                        .filter(|s| !s.is_empty())
                        .map(|s| format!("{s}.monitor"))
                } else {
                    None
                };
                let mut cmd = tokio::process::Command::new("wf-recorder");
                if !geometry.is_empty() {
                    cmd.args(["-g", &geometry]);
                } else if !output.is_empty() {
                    cmd.args(["-o", &output]);
                }
                if let Some(src) = audio_source {
                    cmd.arg(format!("--audio={src}"));
                }
                cmd.args(["-f", &out_str]);
                cmd.stdout(std::process::Stdio::null());
                cmd.stderr(std::process::Stdio::null());
                match cmd.spawn() {
                    Ok(mut child) => {
                        sink.emit(
                            "recording",
                            &json!({
                                "active": true,
                                "path": out_str,
                                "output": output,
                                "localX": local_x,
                                "localY": local_y,
                                "width": width,
                                "height": height,
                            }),
                        );
                        let _ = child.wait().await;
                        sink.emit("recording", &json!({ "active": false, "path": out_str }));
                        let has_file = std::fs::metadata(&out_file)
                            .map(|m| m.len() > 0)
                            .unwrap_or(false);
                        if has_file {
                            let path_for_clip = out_str.clone();
                            let copied = tokio::task::spawn_blocking(move || {
                                expressive_core::clipboard::copy_file_uri(&path_for_clip)
                            })
                            .await
                            .unwrap_or(false);
                            let body = if copied {
                                format!("{out_str} · copied to clipboard")
                            } else {
                                out_str.clone()
                            };
                            nh.push_local("Screen Recorder", "media-record", "Recording saved", &body)
                                .await;
                        }
                    }
                    Err(e) => {
                        sink.emit("recording", &json!({ "active": false, "path": "" }));
                        nh.push_local(
                            "Screen Recorder",
                            "dialog-error",
                            "Recording failed",
                            &e.to_string(),
                        )
                        .await;
                    }
                }
            });
        }
        "capture.stopRecord" => {
            let _ = std::process::Command::new("pkill")
                .args(["-INT", "-x", "wf-recorder"])
                .status();
        }
        "polkit.submit" => {
            let pw = payload.get("password").and_then(Value::as_str).unwrap_or("");
            core.polkit.submit(pw);
        }
        "polkit.cancel" => {
            core.polkit.cancel();
        }
        "polkit.test" => {
            core.polkit.trigger_mock();
        }
        "clipboard.list" => {
            core.clipboard.emit_list();
        }
        "clipboard.copyText" => {
            if let Some(text) = payload.get("text").and_then(Value::as_str) {
                core.clipboard.copy_text(text);
            }
        }
        "clipboard.pick" => {
            if let Some(id) = payload.get("id").and_then(Value::as_str) {
                core.clipboard.pick(id);
            }
        }
        "clipboard.delete" => {
            if let Some(id) = payload.get("id").and_then(Value::as_str) {
                core.clipboard.delete(id);
            }
        }
        "clipboard.clear" => {
            core.clipboard.clear();
        }
        "emoji.search" => {
            if !core.cfg.lock().map(|c| c.features.emoji).unwrap_or(true) {
                return;
            }
            let q = payload.get("query").and_then(Value::as_str).unwrap_or("");
            let cat = payload.get("category").and_then(Value::as_str).unwrap_or("all");
            let res = core.emoji.search(q, cat);
            if let Ok(v) = serde_json::to_value(res) {
                core.sink.emit("emoji", &v);
            }
        }
        "emoji.pick" => {
            if let Some(ch) = payload.get("ch").and_then(Value::as_str) {
                core.emoji.record_recent(ch);
                let q = payload.get("query").and_then(Value::as_str).unwrap_or("");
                let cat = payload.get("category").and_then(Value::as_str).unwrap_or("all");
                let res = core.emoji.search(q, cat);
                if let Ok(v) = serde_json::to_value(res) {
                    core.sink.emit("emoji", &v);
                }
            }
        }
        "emoji.preparePaste" => {
            if !core.cfg.lock().map(|c| c.features.emoji).unwrap_or(true) {
                return;
            }
            if let Some(ch) = payload.get("ch").and_then(Value::as_str) {
                expressive_core::emoji::prepare_paste(ch, &core.clipboard);
            }
        }
        "emoji.type" => {
            if !core.cfg.lock().map(|c| c.features.emoji).unwrap_or(true) {
                return;
            }
            if let Some(ch) = payload.get("ch").and_then(Value::as_str) {
                expressive_core::emoji::type_emoji(ch, &core.clipboard);
            }
        }
        "emoji.setSkinTone" => {
            let tone = payload.get("tone").and_then(Value::as_str).unwrap_or("");
            core.emoji.set_skin_tone(tone);
            let q = payload.get("query").and_then(Value::as_str).unwrap_or("");
            let cat = payload.get("category").and_then(Value::as_str).unwrap_or("all");
            let res = core.emoji.search(q, cat);
            if let Ok(v) = serde_json::to_value(res) {
                core.sink.emit("emoji", &v);
            }
        }
        "capture.notify" => {
            let title = payload.get("title").and_then(Value::as_str).unwrap_or("Capture").to_string();
            let body = payload.get("body").and_then(Value::as_str).unwrap_or("").to_string();
            let nh = Arc::clone(&core.notifications);
            h.spawn(async move {
                nh.push_local("Expressive Capture", "camera-photo", &title, &body).await;
            });
        }
        "capture.setColorFormat" => {
            if let Some(fmt) = payload.get("format").and_then(Value::as_str)
                && matches!(fmt, "hex" | "rgb" | "hsl")
                && let Ok(mut c) = core.cfg.lock()
            {
                c.screenshots.color_picker_format = fmt.to_string();
                let _ = c.save();
                let ev = config_json(&c);
                let snap = c.clone();
                drop(c);
                core.sink.emit("config", &ev);
                core.plugins.sync_runners(&snap);
            }
        }
        "qs.saveLayout" => {
            const KNOWN: [&str; 12] = [
                "wifi",
                "bluetooth",
                "mic",
                "theme",
                "nightlight",
                "dnd",
                "ppd",
                "audio",
                "visualizer",
                "sounds",
                "gamemode",
                "screenshot",
            ];
            if let Ok(mut c) = core.cfg.lock() {
                if let Some(arr) = payload.get("tiles").and_then(Value::as_array) {
                    let mut next = Vec::new();
                    for item in arr {
                        if let Some(id) = item.as_str()
                            && (KNOWN.contains(&id) || plugins::parse_slot_ref(id).is_some())
                            && !next.iter().any(|s: &String| s == id)
                        {
                            next.push(id.to_string());
                        }
                    }
                    if !next.is_empty() {
                        c.bar.qs_tiles = next;
                    }
                }
                if let Some(obj) = payload.get("spans").and_then(Value::as_object) {
                    for (k, v) in obj {
                        if (KNOWN.contains(&k.as_str()) || plugins::parse_slot_ref(k).is_some())
                            && let Some(sp) = v.as_u64()
                        {
                            c.bar
                                .qs_tile_spans
                                .insert(k.clone(), if sp <= 1 { 1 } else { 2 });
                        }
                    }
                }
                let _ = c.save();
                let ev = config_json(&c);
                let snap = c.clone();
                drop(c);
                core.sink.emit("config", &ev);
                core.plugins.sync_runners(&snap);
            }
        }
        "capture.addRecentColor" => {
            if let Some(raw) = payload.get("hex").and_then(Value::as_str) {
                let up = raw.trim().to_uppercase();
                if up.starts_with('#') && (up.len() == 7 || up.len() == 4)
                    && let Ok(mut c) = core.cfg.lock()
                {
                    let mut next = vec![up.clone()];
                    for existing in &c.screenshots.recent_colors {
                        let e = existing.to_uppercase();
                        if e != up && next.len() < 6 {
                            next.push(e);
                        }
                    }
                    c.screenshots.recent_colors = next;
                    let _ = c.save();
                    let ev = config_json(&c);
                    drop(c);
                    core.sink.emit("config", &ev);
                }
            }
        }

        // Wallpaper
        "wallpaper.refresh" => core.wallpaper.refresh_list(),
        "wallpaper.openDir" => {
            let dir = core.wallpaper.snapshot().dir;
            if !dir.is_empty() {
                let _ = std::fs::create_dir_all(&dir);
                desktop::open_url(&dir);
            }
        }
        "wallpaper.apply" => {
            if !core.cfg.lock().map(|c| c.features.wallpapers).unwrap_or(true) {
                return;
            }
            if let Some(p) = payload.get("path").and_then(Value::as_str) {
                let dark = core.dark_mode.load(Ordering::Relaxed);
                core.wallpaper.apply_wallpaper(p, dark, true);
                if let Ok(mut c) = core.cfg.lock() {
                    c.wallpaper.current = p.to_string();
                    let _ = c.save();
                }
            }
        }
        "wallpaper.random" => {
            if !core.cfg.lock().map(|c| c.features.wallpapers).unwrap_or(true) {
                return;
            }
            let dark = core.dark_mode.load(Ordering::Relaxed);
            core.wallpaper.random_next(dark);
            let cur = core.wallpaper.snapshot().current;
            if !cur.is_empty()
                && let Ok(mut c) = core.cfg.lock()
            {
                c.wallpaper.current = cur;
                let _ = c.save();
            }
        }
        "wallpaper.toggleAwww" => {
            core.wallpaper.toggle_awww();
            let use_awww = core.wallpaper.snapshot().use_awww;
            if let Ok(mut c) = core.cfg.lock() {
                c.wallpaper.use_awww = use_awww;
                let _ = c.save();
            }
        }
        "wallpaper.toggleAnimate" => {
            core.wallpaper.toggle_animate();
            let animate = core.wallpaper.snapshot().animate;
            if let Ok(mut c) = core.cfg.lock() {
                c.wallpaper.animate = animate;
                let _ = c.save();
            }
        }
        "wallpaper.toggleAutoRotate" => {
            let rot = core.wallpaper.toggle_auto_rotate();
            if let Ok(mut c) = core.cfg.lock() {
                c.wallpaper.auto_rotate = rot;
                let _ = c.save();
            }
        }

        // Session (Qt/QML LockScreen.qml by default; optional experimental native ext-session-lock-v1)
        "session.lock" => {
            if core.cfg.lock().map(|c| c.features.power).unwrap_or(true) {
                trigger_session_lock(core);
            }
        }
        "lock.submit" => {
            if let Some(pw) = payload.get("password").and_then(Value::as_str) {
                core.lock.submit_password(pw.to_string());
            }
        }
        "lock.retryFprint" => {
            core.lock.retry_fprint();
        }
        "lock.graceActivity" => {
            core.lock.unlock_if_in_grace();
        }
        "lock.unlockDirect" => {
            let allow_direct = core
                .cfg
                .lock()
                .map(|c| !c.power.lock_require_password)
                .unwrap_or(false);
            if allow_direct {
                core.lock.unlock_direct();
            }
        }
        "session.suspend" => {
            let was_locked = trigger_session_lock(core);
            h.spawn(async move {
                if !was_locked {
                    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                }
                let _ = logind::suspend_system().await;
            });
        }
        "session.reboot" => {
            h.spawn(async {
                let _ = logind::reboot_system().await;
            });
        }
        "session.poweroff" => {
            h.spawn(async {
                let _ = logind::poweroff_system().await;
            });
        }
        "session.logout" => {
            h.spawn(async {
                let _ = logind::logout_session().await;
            });
        }
        "sounds.grantInputAccess" => {
            let Some(user) = current_username() else {
                let st = core.sounds.status_snapshot();
                core.sink.emit(
                    "sounds",
                    &sounds_status_json_with(&st, false, "Could not determine current username"),
                );
                return;
            };
            let sink = core.sink.clone();
            let sounds = Arc::clone(&core.sounds);
            sink.emit(
                "sounds",
                &sounds_status_json_with(&sounds.status_snapshot(), true, ""),
            );
            h.spawn(async move {
                let out = tokio::process::Command::new("pkexec")
                    .args(["usermod", "-aG", "input", &user])
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .output()
                    .await;
                let st = sounds.status_snapshot();
                match out {
                    Ok(o) if o.status.success() => {
                        sink.emit("sounds", &sounds_status_json_with(&st, false, ""));
                    }
                    Ok(o) => {
                        let stderr = String::from_utf8_lossy(&o.stderr);
                        let stdout = String::from_utf8_lossy(&o.stdout);
                        let msg = expressive_core::deps::extract_install_error(
                            o.status.code(),
                            &stderr,
                            &stdout,
                        );
                        sink.emit("sounds", &sounds_status_json_with(&st, false, &msg));
                    }
                    Err(err) => {
                        sink.emit(
                            "sounds",
                            &sounds_status_json_with(
                                &st,
                                false,
                                &format!("Failed to launch pkexec: {err}"),
                            ),
                        );
                    }
                }
            });
        }
        _ => {}
    }
}

/// Locks the session if not already locked.
/// Returns `true` if the session was already locked, `false` if a fresh lock was triggered.
fn trigger_session_lock_parts(
    cfg: &Arc<Mutex<ShellConfig>>,
    session_locking: &Arc<AtomicBool>,
    lock: &Arc<expressive_core::lock::LockHandle>,
) -> bool {
    trigger_session_lock_parts_with_grace(cfg, session_locking, lock, std::time::Duration::ZERO)
}

fn trigger_session_lock_parts_with_grace(
    cfg: &Arc<Mutex<ShellConfig>>,
    session_locking: &Arc<AtomicBool>,
    lock: &Arc<expressive_core::lock::LockHandle>,
    grace: std::time::Duration,
) -> bool {
    let was_locked = lock.is_locked() || session_locking.load(Ordering::SeqCst);
    let (use_experimental, require_password) = cfg
        .lock()
        .map(|c| (c.power.experimental_lock, c.power.lock_require_password))
        .unwrap_or((false, true));
    if !use_experimental {
        lock.lock_with_grace_and_auth(grace, require_password);
    } else if session_locking
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        let locking_flag = Arc::clone(session_locking);
        let fallback_lock = Arc::clone(lock);
        let spawned = std::thread::Builder::new()
            .name("session-lock".into())
            .spawn(move || {
                let ok = expressive_core::session_lock::run_ext_session_lock();
                locking_flag.store(false, Ordering::SeqCst);
                if !ok {
                    // Never reopen grace on ext-session-lock-v1 fallback.
                    fallback_lock.lock_with_grace_and_auth(std::time::Duration::ZERO, require_password);
                }
            });
        if spawned.is_err() {
            session_locking.store(false, Ordering::SeqCst);
            lock.lock_with_grace_and_auth(grace, require_password);
        }
    }
    was_locked
}

fn trigger_session_lock(core: &EsCore) -> bool {
    trigger_session_lock_parts(&core.cfg, &core.session_locking, &core.lock)
}

#[unsafe(no_mangle)]
pub extern "C" fn es_core_get_image(
    core: *mut EsCore,
    key: *const c_char,
    out: *mut EsImageOut,
) -> c_int {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if core.is_null() || key.is_null() || out.is_null() {
            return 1;
        }
        let core = unsafe { &*core };
        let key_str = parse_cstr(key);

        let found: Option<(i32, i32, Vec<u8>)> = if let Some(tray_key) = key_str.strip_prefix("tray/") {
            core.tray
                .items_rx
                .borrow()
                .iter()
                .find(|it| it.key == tray_key)
                .and_then(|it| it.pixmap.as_ref())
                .map(|p| (p.width, p.height, p.rgba.clone()))
        } else if let Some(id_s) = key_str.strip_prefix("notif/")
            && let Ok(id) = id_s.parse::<u32>()
        {
            core.notifications
                .history_rx
                .borrow()
                .iter()
                .find(|n| n.id == id)
                .and_then(|n| n.image_data.as_ref())
                .map(|img| (img.width, img.height, img.rgba.clone()))
        } else {
            None
        };

        if let Some((w, h, rgba)) = found {
            let boxed = rgba.into_boxed_slice();
            let len = boxed.len();
            let ptr = Box::into_raw(boxed) as *mut u8;
            unsafe {
                (*out).rgba_ptr = ptr;
                (*out).rgba_len = len;
                (*out).width = w;
                (*out).height = h;
            }
            0
        } else {
            1
        }
    }))
    .unwrap_or(1)
}

#[unsafe(no_mangle)]
pub extern "C" fn es_core_resolve_icon(
    core: *mut EsCore,
    app_id: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> c_int {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if core.is_null() || app_id.is_null() || out_buf.is_null() || out_len == 0 {
            return 1;
        }
        let core = unsafe { &*core };
        let id = parse_cstr(app_id);
        let icon = core
            .catalog
            .read()
            .ok()
            .and_then(|c| c.icon_for_app_id(&id));
        if let Some(icon) = icon {
            let mut end = icon.len().min(out_len - 1);
            while end > 0 && !icon.is_char_boundary(end) {
                end -= 1;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(icon.as_ptr(), out_buf as *mut u8, end);
                *out_buf.add(end) = 0;
            }
            0
        } else {
            1
        }
    }))
    .unwrap_or(1)
}

#[unsafe(no_mangle)]
pub extern "C" fn es_free_bytes(ptr: *mut u8, len: usize) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !ptr.is_null() && len > 0 {
            unsafe {
                drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
            }
        }
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn es_capture_screen_png(path: *const c_char) -> i32 {
    es_capture_output_png(path, std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn es_capture_output_png(path: *const c_char, output_name: *const c_char) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if path.is_null() {
            return -1;
        }
        let Ok(p) = unsafe { CStr::from_ptr(path) }.to_str() else {
            return -1;
        };
        let out_name = if output_name.is_null() {
            None
        } else {
            unsafe { CStr::from_ptr(output_name) }.to_str().ok().filter(|s| !s.is_empty())
        };
        match expressive_core::screencopy::capture_output_to_png(out_name, std::path::Path::new(p)) {
            Ok(()) => 0,
            Err(err) => {
                tracing::warn!("screencopy failed: {err:#}");
                -1
            }
        }
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn es_plugin_validate(
    path: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> c_int {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let p_str = parse_cstr(path);
        let (code, msg) = match plugins::validate_plugin_dir(std::path::Path::new(&p_str)) {
            Ok(m) => (0, m),
            Err(e) => (1, format!("err:{e}")),
        };
        if !out_buf.is_null() && out_len > 0 {
            let mut end = msg.len().min(out_len - 1);
            while end > 0 && !msg.is_char_boundary(end) {
                end -= 1;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(msg.as_ptr(), out_buf as *mut u8, end);
                *out_buf.add(end) = 0;
            }
        }
        code
    }))
    .unwrap_or(1)
}

#[unsafe(no_mangle)]
pub extern "C" fn es_core_play_sound(core: *mut EsCore, event: *const c_char, value: f64) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if core.is_null() || event.is_null() {
            return;
        }
        let core = unsafe { &*core };
        if let Ok(ev) = unsafe { CStr::from_ptr(event) }.to_str() {
            core.sounds.play_event(ev, value);
        }
    }));
}

type EsVideoPosterFn = extern "C" fn(*const c_char, *const c_char) -> i32;
static HOST_VIDEO_POSTER_FN: std::sync::RwLock<Option<EsVideoPosterFn>> =
    std::sync::RwLock::new(None);

fn host_poster_adapter(video_path: &std::path::Path, out_path: &std::path::Path) -> bool {
    let Some(cb) = HOST_VIDEO_POSTER_FN.read().ok().and_then(|g| *g) else {
        return false;
    };
    let (Ok(vc), Ok(oc)) = (
        std::ffi::CString::new(video_path.to_string_lossy().as_bytes()),
        std::ffi::CString::new(out_path.to_string_lossy().as_bytes()),
    ) else {
        return false;
    };
    cb(vc.as_ptr(), oc.as_ptr()) != 0
}

#[unsafe(no_mangle)]
pub extern "C" fn es_core_set_video_wallpapers_enabled(enabled: i32) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        expressive_core::wallpaper::set_video_wallpapers_enabled(enabled != 0);
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn es_core_set_video_poster_fn(cb: Option<EsVideoPosterFn>) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Ok(mut g) = HOST_VIDEO_POSTER_FN.write() {
            *g = cb;
        }
        if cb.is_some() {
            expressive_core::wallpaper::set_video_poster_extractor(Some(host_poster_adapter));
        } else {
            expressive_core::wallpaper::set_video_poster_extractor(None);
        }
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn es_core_stop(core: *mut EsCore) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !core.is_null() {
            let boxed = unsafe { Box::from_raw(core) };
            boxed.sink.disarm();
            drop(boxed);
        }
    }));
}
