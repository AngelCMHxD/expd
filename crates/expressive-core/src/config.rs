use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Clean typed configuration for expd (`~/.config/expd/config.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellConfig {
    pub appearance: AppearanceConfig,
    pub motion: MotionConfig,
    pub media: MediaConfig,
    pub dock: DockConfig,
    pub bar: BarConfig,
    pub wallpaper: WallpaperConfig,
    pub launcher: LauncherConfig,
    pub night_light: NightLightConfig,
    pub screenshots: ScreenshotsConfig,
    pub power: PowerConfig,
    pub desktop: DesktopConfig,
    pub plugins: PluginsConfig,
    pub sounds: SoundsConfig,
    pub updates: UpdatesConfig,
    pub compositor: CompositorShellConfig,
    pub features: FeaturesConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FeaturesConfig {
    pub top_bar: bool,
    pub wallpapers: bool,
    pub templates: bool,
    pub screenshots: bool,
    pub power: bool,
    pub plugins: bool,
    pub notifications: bool,
    pub clipboard: bool,
    pub emoji: bool,
    pub osd: bool,
    pub calendar: bool,
    /// `"dim"` or `"hide"`
    pub disabled_sidebar_mode: String,
    /// Remembered non-off dock mode (`"popup"` | `"always"`)
    pub last_dock_mode: String,
}

impl Default for FeaturesConfig {
    fn default() -> Self {
        Self {
            top_bar: true,
            wallpapers: true,
            templates: true,
            screenshots: true,
            power: true,
            plugins: true,
            notifications: true,
            clipboard: true,
            emoji: true,
            osd: true,
            calendar: true,
            disabled_sidebar_mode: "dim".to_string(),
            last_dock_mode: "popup".to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CompositorShellConfig {
    /// Automatically move newly opened tiled windows to a fresh empty workspace on the same output (Umbriel).
    pub open_windows_in_new_workspace: bool,
    /// Optional app_ids whose backing process should be terminated if it lingers after `close-or-hide`
    /// closes the window (useful for apps that destroy their X11 window without exiting).
    pub force_terminate_on_close: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatesConfig {
    pub dev_mode: bool,
    pub auto_compile: bool,
    pub repo_path: String,
    /// Selected GitHub source repo (`owner/repo`, kept for backward-compatible TOML deserialization).
    pub source_repo: String,
    /// Selected branch inside `AngelCMHxD/expd` (e.g. `"main"` or `"bruno"`).
    pub branch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopWidgetItem {
    pub uid: String,
    #[serde(rename = "type")]
    pub widget_type: String,
    pub x: i32,
    pub y: i32,
}

impl Default for DesktopWidgetItem {
    fn default() -> Self {
        Self {
            uid: "w-clock".to_string(),
            widget_type: "clock".to_string(),
            x: 24,
            y: 52,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopConfig {
    pub widgets_visible: bool,
    pub widgets: Vec<DesktopWidgetItem>,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            widgets_visible: true,
            widgets: Vec::new(),
        }
    }
}

pub const ALL_TOP_BAR_ITEMS: &[&str] = &[
    "clock",
    "pss",
    "workspaces",
    "media",
    "tray",
    "keyboard",
    "notifications",
    "status",
];

fn is_valid_plugin_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Returns true if `id` matches `"plugin:<pluginId>:<slotId>"`.
pub fn is_plugin_bar_item(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("plugin:") else {
        return false;
    };
    let Some((pid, sid)) = rest.split_once(':') else {
        return false;
    };
    !sid.contains(':') && is_valid_plugin_ident(pid) && is_valid_plugin_ident(sid)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginsConfig {
    pub enabled: Vec<String>,
    pub registries: Vec<String>,
    pub installed: Vec<String>,
    pub settings: HashMap<String, HashMap<String, toml::Value>>,
    pub instances: HashMap<String, HashMap<String, toml::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PillOverride {
    /// `""` (inherit), `"none"`, `"filled"`, or `"border"`
    pub surface: String,
    /// `-1` (inherit global `pill_border_width`), `0..=6`
    pub border_width: i32,
    /// `""` (default), `"surface"`, `"primary"`, `"primaryContainer"`,
    /// `"secondary"`, `"secondaryContainer"`, `"tertiary"`
    pub bg_tone: String,
}

impl Default for PillOverride {
    fn default() -> Self {
        Self {
            surface: String::new(),
            border_width: -1,
            bg_tone: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BarConfig {
    pub top_bar_items: Vec<String>,
    pub top_bar_left: Vec<String>,
    pub top_bar_center: Vec<String>,
    pub top_bar_right: Vec<String>,
    pub qs_tiles: Vec<String>,
    pub qs_tile_spans: HashMap<String, u8>,
    // Geometry & surface
    pub height: u32,
    pub edge_margin: u32,
    pub section_spacing: u32,
    /// `"top"` or `"bottom"`
    pub position: String,
    /// `"gradient"`, `"solid"`, `"floating"`, or `"transparent"`
    pub bg_style: String,
    pub bg_opacity: f64,
    pub pill_opacity: f64,
    /// `-1` uses Theme.radiusPill; `0..=24` sets explicit pixel radius
    pub pill_radius: i32,
    pub pill_border_width: u32,
    /// `"default"` (workspaces/media only), `"filled"` (all pills), or `"border"` (border only on all pills)
    pub pill_surface_mode: String,
    pub pill_overrides: HashMap<String, PillOverride>,
    // Clock & Date
    pub clock_show_seconds: bool,
    pub clock_show_date: bool,
    /// `"short"`, `"numeric"`, `"iso"`, `"weekday"`, or `"custom"`
    pub clock_date_format: String,
    pub clock_strftime: String,
    /// Action for Google Calendar events: `"button"`, `"link"`, or `"none"`.
    pub calendar_event_action: String,
    // Workspaces
    pub ws_hide_empty: bool,
    pub ws_show_scratchpads: bool,
    pub ws_scroll_switch: bool,
    // Media pill
    pub media_always_show: bool,
    pub media_show_artist: bool,
    pub media_max_width: u32,
    pub media_show_play_controls: bool,
    pub media_dynamic_color: bool,
    pub media_right_click_volume: bool,
    // Status cluster
    pub status_show_audio: bool,
    pub status_show_network: bool,
    pub status_show_bluetooth: bool,
    pub status_show_battery: bool,
    pub status_show_battery_pct: bool,
    pub status_show_volume_pct: bool,
    // Notifications, tray, keyboard
    pub notif_hide_when_empty: bool,
    pub notif_show_badge: bool,
    pub tray_icon_size: u32,
    pub kb_always_show: bool,
}

impl BarConfig {
    /// Ensures every known top bar item appears at most once across left/center/right
    /// and strips unknown ids. Missing items remain hidden until re-added by the user.
    pub fn normalize_top_bar_sections(&mut self) {
        let mut seen = std::collections::HashSet::new();
        let filter_section = |items: &mut Vec<String>, seen: &mut std::collections::HashSet<String>| {
            items.retain(|id| {
                (ALL_TOP_BAR_ITEMS.contains(&id.as_str()) || is_plugin_bar_item(id))
                    && seen.insert(id.clone())
            });
        };
        filter_section(&mut self.top_bar_left, &mut seen);
        filter_section(&mut self.top_bar_center, &mut seen);
        filter_section(&mut self.top_bar_right, &mut seen);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct NightLightStop {
    pub time: String,
    pub intensity: u8,
}

impl Default for NightLightStop {
    fn default() -> Self {
        Self {
            time: "20:00".to_string(),
            intensity: 40,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NightLightConfig {
    pub enabled: bool,
    pub temperature_k: u32,
    pub schedule: Vec<NightLightStop>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenshotsConfig {
    pub dir: String,
    pub format: String,
    pub copy_to_clipboard: bool,
    pub instant_on_release: bool,
    pub window_snap: bool,
    pub delay_sec: u32,
    /// `"shift"` or `"ctrl"`
    pub move_key: String,
    /// `"hex"`, `"rgb"`, or `"hsl"`
    pub color_picker_format: String,
    pub recent_colors: Vec<String>,
    pub sticky_corners: bool,
    pub sticky_corner_margin: u32,
    pub show_crosshair: bool,
    pub show_loupe: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerConfig {
    pub battery_warn_threshold: u32,
    pub idle_lock_sec: u32,
    pub idle_lock_grace_sec: u32,
    pub idle_suspend_sec: u32,
    pub experimental_lock: bool,
    /// Whether the lock screen requires PAM authentication (false = curtain mode: unlock on Enter, Space, or click).
    pub lock_require_password: bool,
    /// What to display on secondary monitors while locked: "clock", "wallpaper", "mirror", or "black".
    pub secondary_lock_display: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DockConfig {
    /// `"popup"`, `"always"`, or `"off"`
    pub mode: String,
    /// `"none"`, `"name"`, or `"window"`
    pub tooltips: String,
    pub all_monitors: bool,
    pub game_mode: bool,
    pub suppress_apps: Vec<String>,
    pub pinned_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WallpaperConfig {
    pub dir: String,
    pub current: String,
    pub use_awww: bool,
    pub animate: bool,
    pub transition: String,
    pub auto_rotate: bool,
    pub rotate_interval_sec: u64,
    pub rotate_order: String,
    pub color_scheme: String,
}

pub const DEFAULT_FILE_SEARCH_IGNORES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "build",
    ".cache",
    ".cargo",
    ".rustup",
    "__pycache__",
    ".venv",
    "venv",
    ".npm",
    ".yarn",
    ".pnpm-store",
    "Cache",
    "Code Cache",
    "GPUCache",
    "CachedData",
    "ShaderCache",
    "GrShaderCache",
    "DawnCache",
    ".gradle",
    ".m2",
    "Trash",
    ".Trash-1000",
    ".local",
    ".var",
    ".steam",
    "SteamLibrary",
    ".wine",
    ".bun",
    ".dotnet",
    ".nuget",
    ".nv",
    ".pki",
    ".gnupg",
    ".mozilla",
    ".thunderbird",
    "containers",
    "flatpak",
    "overlay",
    "$RECYCLE.BIN",
    "System Volume Information",
    "Recovery",
    "Config.Msi",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub sort_by_usage: bool,
    pub monitor_mode: String,
    pub launch_counts: HashMap<String, u32>,
    pub file_search_roots: Vec<String>,
    pub file_search_ignores: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    pub dark_mode: bool,
    pub qs_theme_button: bool,
    pub use_24h_clock: bool,
    pub font_sans: String,
    pub font_mono: String,
    pub icon_theme: String,
    pub cursor_theme: String,
    pub cursor_size: u32,
    pub enabled_templates: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MotionConfig {
    /// Enable M3E spring physics and UI animations (false = instant transitions).
    pub springs_enabled: bool,
    /// Damping ratio for M3E morph springs (< 1.0 gives expressive overshoot).
    pub morph_damping_ratio: f64,
    /// Stiffness for M3E morph springs.
    pub morph_stiffness: f64,
    /// Damping ratio for shade pop-in springs.
    pub pop_damping_ratio: f64,
    /// Stiffness for shade pop-in springs.
    pub pop_stiffness: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaConfig {
    pub visualizer_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SoundEventsConfig {
    pub mouse_click: bool,
    pub key_press: bool,
    pub mouse_move: bool,
    pub scroll_wheel: bool,
    pub panels: bool,
    pub tiles: bool,
    pub sliders: bool,
    pub toggles: bool,
    pub settings_buttons: bool,
    pub hover: bool,
}

impl Default for SoundEventsConfig {
    fn default() -> Self {
        Self {
            mouse_click: true,
            key_press: true,
            mouse_move: true,
            scroll_wheel: true,
            panels: true,
            tiles: true,
            sliders: true,
            toggles: true,
            settings_buttons: true,
            hover: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SoundEventTuning {
    /// Per-event volume multiplier (`0.0 ..= 1.5`, default `1.0`).
    pub volume: f64,
    /// Per-event pitch multiplier (`0.5 ..= 2.0`, i.e. `-12..+12` semitones, default `1.0`).
    pub pitch: f64,
}

impl Default for SoundEventTuning {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pitch: 1.0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SoundTuningConfig {
    pub mouse_click: SoundEventTuning,
    pub key_press: SoundEventTuning,
    pub mouse_move: SoundEventTuning,
    pub scroll_wheel: SoundEventTuning,
    pub panels: SoundEventTuning,
    pub tiles: SoundEventTuning,
    pub sliders: SoundEventTuning,
    pub toggles: SoundEventTuning,
    pub settings_buttons: SoundEventTuning,
    pub hover: SoundEventTuning,
}

impl SoundTuningConfig {
    pub fn get_mut(&mut self, event: &str) -> Option<&mut SoundEventTuning> {
        match event {
            "mouseClick" | "mouse_click" => Some(&mut self.mouse_click),
            "keyPress" | "key_press" => Some(&mut self.key_press),
            "mouseMove" | "mouse_move" => Some(&mut self.mouse_move),
            "scrollWheel" | "scroll_wheel" | "scroll" => Some(&mut self.scroll_wheel),
            "panels" => Some(&mut self.panels),
            "tiles" => Some(&mut self.tiles),
            "sliders" => Some(&mut self.sliders),
            "toggles" => Some(&mut self.toggles),
            "settingsButtons" | "settings_buttons" => Some(&mut self.settings_buttons),
            "hover" => Some(&mut self.hover),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ScrollSoundConfig {
    /// Mechanical timbre: `"ratchet"` | `"crown"` | `"detent"` | `"crisp"`
    pub style: String,
    /// Click sharpness / transient bite (`0.0 ..= 1.0`, default `0.78`).
    pub clickiness: f64,
    /// Decay length (`0.0` = ultra-dry snap .. `1.0` = resonant click, default `0.22`).
    pub decay: f64,
    /// Pitch separation between scroll up and scroll down (`0.0 ..= 1.0`, default `0.35`).
    pub direction_pitch: f64,
    /// Dynamic pitch/brightness accent when spinning fast (`0.0 ..= 1.0`, default `0.45`).
    pub speed_accent: f64,
    /// Also play clicks for horizontal / tilt scroll wheels (`REL_HWHEEL`).
    pub horizontal: bool,
}

impl Default for ScrollSoundConfig {
    fn default() -> Self {
        Self {
            style: "ratchet".to_string(),
            clickiness: 0.78,
            decay: 0.22,
            direction_pitch: 0.35,
            speed_accent: 0.45,
            horizontal: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SoundsConfig {
    pub enabled: bool,
    pub volume: f64,
    pub profile: String,
    pub mute_in_fullscreen: bool,
    pub mute_in_dnd: bool,
    /// Surface texture roughness for `mouseMove` wood glide (`0.0` = silky smooth .. `1.0` = crisp textured wood grain, default `1.0`).
    pub glide_roughness: f64,
    pub events: SoundEventsConfig,
    pub tuning: SoundTuningConfig,
    pub scroll: ScrollSoundConfig,
}

impl Default for SoundsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            volume: 0.45,
            profile: "tactile".to_string(),
            mute_in_fullscreen: true,
            mute_in_dnd: true,
            glide_roughness: 1.0,
            events: SoundEventsConfig::default(),
            tuning: SoundTuningConfig::default(),
            scroll: ScrollSoundConfig::default(),
        }
    }
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            appearance: AppearanceConfig::default(),
            motion: MotionConfig::default(),
            media: MediaConfig::default(),
            dock: DockConfig::default(),
            bar: BarConfig::default(),
            wallpaper: WallpaperConfig::default(),
            launcher: LauncherConfig::default(),
            night_light: NightLightConfig::default(),
            screenshots: ScreenshotsConfig::default(),
            power: PowerConfig::default(),
            desktop: DesktopConfig::default(),
            plugins: PluginsConfig::default(),
            sounds: SoundsConfig::default(),
            updates: UpdatesConfig::default(),
            compositor: CompositorShellConfig::default(),
            features: FeaturesConfig::default(),
        }
    }
}

impl Default for BarConfig {
    fn default() -> Self {
        let qs_tiles = vec![
            "wifi".to_string(),
            "bluetooth".to_string(),
            "mic".to_string(),
            "dnd".to_string(),
            "ppd".to_string(),
            "screenshot".to_string(),
            "audio".to_string(),
            "visualizer".to_string(),
        ];
        let mut qs_tile_spans = HashMap::new();
        for id in &qs_tiles {
            qs_tile_spans.insert(id.clone(), 2);
        }
        Self {
            top_bar_items: vec![
                "media".to_string(),
                "tray".to_string(),
                "keyboard".to_string(),
                "notifications".to_string(),
                "status".to_string(),
            ],
            top_bar_left: vec!["clock".to_string()],
            top_bar_center: vec!["workspaces".to_string()],
            top_bar_right: vec![
                "media".to_string(),
                "tray".to_string(),
                "keyboard".to_string(),
                "notifications".to_string(),
                "status".to_string(),
            ],
            qs_tiles,
            qs_tile_spans,
            height: 34,
            edge_margin: 14,
            section_spacing: 8,
            position: "top".to_string(),
            bg_style: "gradient".to_string(),
            bg_opacity: 0.80,
            pill_opacity: 1.0,
            pill_radius: -1,
            pill_border_width: 1,
            pill_surface_mode: "default".to_string(),
            pill_overrides: HashMap::new(),
            clock_show_seconds: false,
            clock_show_date: true,
            clock_date_format: "short".to_string(),
            clock_strftime: String::new(),
            calendar_event_action: "button".to_string(),
            ws_hide_empty: false,
            ws_show_scratchpads: true,
            ws_scroll_switch: true,
            media_always_show: false,
            media_show_artist: false,
            media_max_width: 184,
            media_show_play_controls: true,
            media_dynamic_color: true,
            media_right_click_volume: false,
            status_show_audio: true,
            status_show_network: true,
            status_show_bluetooth: true,
            status_show_battery: true,
            status_show_battery_pct: false,
            status_show_volume_pct: false,
            notif_hide_when_empty: false,
            notif_show_badge: true,
            tray_icon_size: 16,
            kb_always_show: false,
        }
    }
}

impl Default for NightLightConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            temperature_k: 4000,
            schedule: vec![
                NightLightStop {
                    time: "07:00".to_string(),
                    intensity: 0,
                },
                NightLightStop {
                    time: "20:00".to_string(),
                    intensity: 40,
                },
                NightLightStop {
                    time: "23:00".to_string(),
                    intensity: 80,
                },
            ],
        }
    }
}

impl Default for ScreenshotsConfig {
    fn default() -> Self {
        Self {
            dir: "~/Pictures/Screenshots".to_string(),
            format: "png".to_string(),
            copy_to_clipboard: true,
            instant_on_release: false,
            window_snap: true,
            delay_sec: 0,
            move_key: "shift".to_string(),
            color_picker_format: "hex".to_string(),
            recent_colors: Vec::new(),
            sticky_corners: true,
            sticky_corner_margin: 8,
            show_crosshair: true,
            show_loupe: true,
        }
    }
}

impl Default for PowerConfig {
    fn default() -> Self {
        Self {
            battery_warn_threshold: 20,
            idle_lock_sec: 300,
            idle_lock_grace_sec: 0,
            idle_suspend_sec: 900,
            experimental_lock: false,
            lock_require_password: true,
            secondary_lock_display: "clock".to_string(),
        }
    }
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            mode: "popup".to_string(),
            tooltips: "name".to_string(),
            all_monitors: false,
            game_mode: false,
            suppress_apps: Vec::new(),
            pinned_apps: vec![
                "helium".to_string(),
                "dev.zed.Zed".to_string(),
                "md.obsidian.Obsidian".to_string(),
                "spotify".to_string(),
            ],
        }
    }
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            dir: "~/Pictures/Wallpapers".to_string(),
            current: String::new(),
            use_awww: false,
            animate: true,
            transition: "grow".to_string(),
            auto_rotate: false,
            rotate_interval_sec: 300,
            rotate_order: "random".to_string(),
            color_scheme: "scheme-vibrant".to_string(),
        }
    }
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            sort_by_usage: true,
            monitor_mode: "primary".to_string(),
            launch_counts: HashMap::new(),
            file_search_roots: vec!["~".to_string()],
            file_search_ignores: DEFAULT_FILE_SEARCH_IGNORES
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        }
    }
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            qs_theme_button: true,
            use_24h_clock: false,
            font_sans: "Poppins".to_string(),
            font_mono: "JetBrainsMono Nerd Font".to_string(),
            icon_theme: String::new(),
            cursor_theme: String::new(),
            cursor_size: 24,
            enabled_templates: Vec::new(),
        }
    }
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            springs_enabled: true,
            morph_damping_ratio: 0.72,
            morph_stiffness: 420.0,
            pop_damping_ratio: 0.68,
            pop_stiffness: 480.0,
        }
    }
}

impl Default for MediaConfig {
    fn default() -> Self {
        Self {
            visualizer_enabled: true,
        }
    }
}

impl ShellConfig {
    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("expd")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    pub fn colors_path() -> PathBuf {
        Self::config_dir().join("colors.json")
    }

    pub fn load_or_default() -> Self {
        let path = Self::config_path();
        let mut cfg = match std::fs::read_to_string(&path) {
            Ok(raw) => match toml::from_str(&raw) {
                Ok(cfg) => cfg,
                Err(err) => {
                    tracing::warn!("Failed to parse {}: {err}; using defaults", path.display());
                    Self::default()
                }
            },
            Err(_) => {
                let mut cfg = Self::default();
                cfg.seed_from_legacy_settings();
                let _ = cfg.save();
                cfg
            }
        };
        // Also seed wallpaper/pins/frecency from v1 settings.json if still unset in v2 config
        if cfg.wallpaper.current.is_empty() && cfg.launcher.launch_counts.is_empty() {
            cfg.seed_from_legacy_settings();
        }
        cfg.power.idle_lock_grace_sec = cfg.power.idle_lock_grace_sec.min(60);
        cfg.bar.normalize_top_bar_sections();
        cfg
    }

    /// Read-only migration helper: imports pinned apps, wallpapers dir, and frecency from
    /// existing `~/.config/expd/settings.json` without ever modifying it.
    fn seed_from_legacy_settings(&mut self) {
        let legacy = Self::config_dir().join("settings.json");
        let Ok(raw) = std::fs::read_to_string(&legacy) else {
            return;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return;
        };
        if let Some(wp_dir) = val.get("wallpapersDir").and_then(|v| v.as_str())
            && !wp_dir.is_empty()
        {
            self.wallpaper.dir = wp_dir.to_string();
        }
        if let Some(cur) = val.get("currentWallpaper").and_then(|v| v.as_str())
            && !cur.is_empty()
        {
            self.wallpaper.current = cur.to_string();
        }
        if let Some(awww) = val.get("useAwww").and_then(|v| v.as_bool()) {
            self.wallpaper.use_awww = awww;
        }
        if let Some(rot) = val.get("autoRotate").and_then(|v| v.as_bool()) {
            self.wallpaper.auto_rotate = rot;
        }
        if let Some(sec) = val.get("rotateIntervalSec").and_then(|v| v.as_u64()) {
            self.wallpaper.rotate_interval_sec = sec.max(30);
        }
        if let Some(pins) = val.get("pinnedApps").and_then(|v| v.as_array()) {
            let list: Vec<String> = pins
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            if !list.is_empty() {
                self.dock.pinned_apps = list;
            }
        }
        if let Some(counts) = val.get("appLaunchCounts").and_then(|v| v.as_object()) {
            for (k, v) in counts {
                if let Some(n) = v.as_u64() {
                    self.launcher.launch_counts.insert(k.clone(), n as u32);
                }
            }
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SAVE_SEQ: AtomicU64 = AtomicU64::new(0);

        let dir = Self::config_dir();
        std::fs::create_dir_all(&dir)?;
        let content = toml::to_string_pretty(self)?;
        let seq = SAVE_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = dir.join(format!("config.toml.{}.{}.tmp", std::process::id(), seq));
        if let Err(err) = std::fs::write(&tmp, content) {
            let _ = std::fs::remove_file(&tmp);
            return Err(err.into());
        }
        if let Err(err) = std::fs::rename(&tmp, Self::config_path()) {
            let _ = std::fs::remove_file(&tmp);
            return Err(err.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_config_defaults_when_upgrading_old_toml() {
        let old = r#"
[bar]
top_bar_items = ["media", "tray", "keyboard", "notifications", "status"]
"#;
        let mut cfg: ShellConfig = toml::from_str(old).expect("parse old config");
        cfg.power.idle_lock_grace_sec = cfg.power.idle_lock_grace_sec.min(60);
        cfg.bar.normalize_top_bar_sections();
        assert_eq!(cfg.bar.top_bar_left, vec!["clock"]);
        assert_eq!(cfg.bar.top_bar_center, vec!["workspaces"]);
        assert_eq!(
            cfg.bar.top_bar_right,
            vec!["media", "tray", "keyboard", "notifications", "status"]
        );
    }

    #[test]
    fn bar_config_preserves_removed_items_and_dedups() {
        let mut bar = BarConfig {
            top_bar_left: vec![],
            top_bar_center: vec!["workspaces".into(), "bogus".into()],
            top_bar_right: vec!["status".into(), "workspaces".into(), "status".into()],
            ..BarConfig::default()
        };
        bar.normalize_top_bar_sections();
        assert!(bar.top_bar_left.is_empty());
        assert_eq!(bar.top_bar_center, vec!["workspaces"]);
        assert_eq!(bar.top_bar_right, vec!["status"]);
    }

    #[test]
    fn bar_config_preserves_plugin_slot_refs() {
        let mut bar = BarConfig {
            top_bar_left: vec!["clock".into(), "plugin:weather:current".into()],
            top_bar_center: vec!["plugin:weather:bad:id".into()],
            top_bar_right: vec!["plugin:weather:current".into(), "plugin:foo-1:bar_2".into()],
            ..BarConfig::default()
        };
        bar.normalize_top_bar_sections();
        assert_eq!(bar.top_bar_left, vec!["clock", "plugin:weather:current"]);
        assert!(bar.top_bar_center.is_empty());
        assert_eq!(bar.top_bar_right, vec!["plugin:foo-1:bar_2"]);
    }

    #[test]
    fn sounds_config_defaults_disabled_on_upgrade() {
        let old = r#"
[appearance]
dark_mode = true
"#;
        let cfg: ShellConfig = toml::from_str(old).expect("parse config without sounds");
        assert!(!cfg.sounds.enabled);
        assert!((cfg.sounds.volume - 0.45).abs() < 1e-6);
        assert_eq!(cfg.sounds.profile, "tactile");
        assert!(cfg.sounds.mute_in_fullscreen);
        assert!(cfg.sounds.mute_in_dnd);
        assert!(cfg.sounds.events.mouse_click);
        assert!(cfg.sounds.events.key_press);
        assert!(cfg.sounds.events.mouse_move);
        assert!(cfg.sounds.events.scroll_wheel);
        assert!(cfg.sounds.events.panels);
        assert!(cfg.sounds.events.tiles);
        assert!(cfg.sounds.events.sliders);
        assert!(cfg.sounds.events.toggles);
        assert!(cfg.sounds.events.settings_buttons);
        assert!(cfg.sounds.events.hover);
        assert!((cfg.sounds.tuning.hover.volume - 1.0).abs() < 1e-6);
        assert!((cfg.sounds.tuning.hover.pitch - 1.0).abs() < 1e-6);
        assert_eq!(cfg.sounds.scroll.style, "ratchet");
        assert!(cfg.sounds.scroll.horizontal);
        assert!((cfg.sounds.tuning.key_press.volume - 1.0).abs() < 1e-6);
        assert!((cfg.sounds.tuning.key_press.pitch - 1.0).abs() < 1e-6);
        assert!((cfg.sounds.tuning.mouse_move.volume - 1.0).abs() < 1e-6);
        assert!((cfg.sounds.tuning.mouse_move.pitch - 1.0).abs() < 1e-6);

        let serialized = toml::to_string_pretty(&cfg).expect("serialize config");
        let roundtrip: ShellConfig = toml::from_str(&serialized).expect("roundtrip config");
        assert_eq!(roundtrip.sounds, cfg.sounds);
    }

    #[test]
    fn power_lock_require_password_defaults_true_and_roundtrips_false() {
        let old = r#"
[power]
idle_lock_sec = 120
"#;
        let mut cfg: ShellConfig = toml::from_str(old).expect("parse config without lock_require_password");
        assert!(cfg.power.lock_require_password);

        cfg.power.lock_require_password = false;
        let serialized = toml::to_string_pretty(&cfg).expect("serialize config");
        let roundtrip: ShellConfig = toml::from_str(&serialized).expect("roundtrip config");
        assert!(!roundtrip.power.lock_require_password);
    }
}
