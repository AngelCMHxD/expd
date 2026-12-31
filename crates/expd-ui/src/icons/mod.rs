//! Bundled theme-tinted SVG icon set (`VectorIcon`) replacing Nerd Font private-use glyphs,
//! plus Freedesktop XDG `AppIconCache`.

pub mod app_icon;
pub use app_icon::{AppIconCache, ResolvedIcon};

use iced::widget::{Svg, svg};
use iced::{Color, Length};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconName {
    Wifi,
    WifiOff,
    Ethernet,
    Bluetooth,
    BluetoothOff,
    VolumeHigh,
    VolumeLow,
    VolumeMute,
    Mic,
    MicOff,
    Brightness,
    Sun,
    Moon,
    NightLight,
    Caffeine,
    Power,
    Lock,
    Restart,
    Sleep,
    Logout,
    Settings,
    Bell,
    BellOff,
    Calendar,
    Clock,
    Play,
    Pause,
    SkipNext,
    SkipPrev,
    Search,
    Close,
    Check,
    ChevronRight,
    ChevronDown,
    Edit,
    Wallpaper,
    Camera,
    Record,
    Keyboard,
    Battery,
    BatteryCharging,
    Cpu,
    Gamepad,
    Visualizer,
    Plugins,
    Folder,
    Copy,
    Trash,
    Refresh,
    Plus,
    Minus,
    Info,
    Warning,
}

impl IconName {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "wifi" => Some(Self::Wifi),
            "wifi-off" | "wifi_off" => Some(Self::WifiOff),
            "ethernet" => Some(Self::Ethernet),
            "bluetooth" => Some(Self::Bluetooth),
            "bluetooth-off" | "bluetooth_off" => Some(Self::BluetoothOff),
            "volume" | "volume-high" | "audio" => Some(Self::VolumeHigh),
            "volume-low" => Some(Self::VolumeLow),
            "volume-mute" | "mute" => Some(Self::VolumeMute),
            "mic" => Some(Self::Mic),
            "mic-off" | "mic_off" => Some(Self::MicOff),
            "brightness" => Some(Self::Brightness),
            "sun" => Some(Self::Sun),
            "moon" => Some(Self::Moon),
            "nightlight" | "night-light" => Some(Self::NightLight),
            "caffeine" => Some(Self::Caffeine),
            "power" => Some(Self::Power),
            "lock" => Some(Self::Lock),
            "restart" => Some(Self::Restart),
            "sleep" | "suspend" => Some(Self::Sleep),
            "logout" => Some(Self::Logout),
            "settings" => Some(Self::Settings),
            "bell" | "notifications" => Some(Self::Bell),
            "bell-off" | "dnd" => Some(Self::BellOff),
            "calendar" => Some(Self::Calendar),
            "clock" => Some(Self::Clock),
            "play" => Some(Self::Play),
            "pause" => Some(Self::Pause),
            "next" | "skip-next" => Some(Self::SkipNext),
            "prev" | "skip-prev" => Some(Self::SkipPrev),
            "search" => Some(Self::Search),
            "close" => Some(Self::Close),
            "check" => Some(Self::Check),
            "chevron-right" => Some(Self::ChevronRight),
            "chevron-down" => Some(Self::ChevronDown),
            "edit" => Some(Self::Edit),
            "wallpaper" => Some(Self::Wallpaper),
            "camera" | "screenshot" => Some(Self::Camera),
            "record" => Some(Self::Record),
            "keyboard" => Some(Self::Keyboard),
            "battery" => Some(Self::Battery),
            "battery-charging" => Some(Self::BatteryCharging),
            "cpu" | "sysmon" => Some(Self::Cpu),
            "gamepad" | "gamemode" => Some(Self::Gamepad),
            "visualizer" => Some(Self::Visualizer),
            "plugins" => Some(Self::Plugins),
            "folder" => Some(Self::Folder),
            "copy" => Some(Self::Copy),
            "trash" => Some(Self::Trash),
            "refresh" => Some(Self::Refresh),
            "plus" => Some(Self::Plus),
            "minus" => Some(Self::Minus),
            "info" => Some(Self::Info),
            "warning" => Some(Self::Warning),
            _ => None,
        }
    }

    pub fn svg_markup(self) -> &'static str {
        let body = match self {
            Self::Wifi => r#"<path d="M5 12.55a11 11 0 0 1 14.08 0"/><path d="M1.42 9a16 16 0 0 1 21.16 0"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><circle cx="12" cy="20" r="1" fill="currentColor"/>"#,
            Self::WifiOff => r#"<path d="M2 2l20 20"/><path d="M8.5 16.5a5 5 0 0 1 7 0"/><path d="M5 12.5a10 10 0 0 1 5.17-2.39"/><path d="M19 12.5a10 10 0 0 0-2.75-1.78"/><circle cx="12" cy="20" r="1" fill="currentColor"/>"#,
            Self::Ethernet => r#"<rect x="3" y="4" width="18" height="14" rx="2"/><path d="M8 18v3m4-3v3m4-3v3"/><path d="M7 9h2v4H7zm8 0h2v4h-2z"/>"#,
            Self::Bluetooth => r#"<path d="m7 7 10 10-5 5V2l5 5L7 17"/>"#,
            Self::BluetoothOff => r#"<path d="M17 17l-5 5V12l-5 5"/><path d="M2 2l20 20"/><path d="M12 7V2l5 5-2.5 2.5"/>"#,
            Self::VolumeHigh => r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/>"#,
            Self::VolumeLow => r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/>"#,
            Self::VolumeMute => r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="22" y1="9" x2="16" y2="15"/><line x1="16" y1="9" x2="22" y2="15"/>"#,
            Self::Mic => r#"<rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 10a7 7 0 0 0 14 0"/><line x1="12" y1="19" x2="12" y2="22"/>"#,
            Self::MicOff => r#"<line x1="2" y1="2" x2="22" y2="22"/><path d="M18.89 13.23A7 7 0 0 1 5 10"/><path d="M9 9v2a3 3 0 0 0 5.12 2.12"/><path d="M15 9.34V5a3 3 0 0 0-5.68-1.33"/><line x1="12" y1="19" x2="12" y2="22"/>"#,
            Self::Brightness | Self::Sun => r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M4.93 19.07l1.41-1.41m11.32-11.32 1.41-1.41"/>"#,
            Self::Moon | Self::Sleep => r#"<path d="M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79z"/>"#,
            Self::NightLight => r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/><path d="M19 3v4m2-2h-4"/>"#,
            Self::Caffeine => r#"<path d="M17 8h1a4 4 0 0 1 0 8h-1"/><path d="M3 8h14v9a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4Z"/><line x1="6" y1="2" x2="6" y2="4"/><line x1="10" y1="2" x2="10" y2="4"/><line x1="14" y1="2" x2="14" y2="4"/>"#,
            Self::Power => r#"<path d="M18.36 6.64a9 9 0 1 1-12.73 0"/><line x1="12" y1="2" x2="12" y2="12"/>"#,
            Self::Lock => r#"<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>"#,
            Self::Restart | Self::Refresh => r#"<path d="M21 12a9 9 0 1 1-2.64-6.36L21 8"/><polyline points="21 3 21 8 16 8"/>"#,
            Self::Logout => r#"<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><polyline points="16 17 21 12 16 7"/><line x1="21" y1="12" x2="9" y2="12"/>"#,
            Self::Settings => r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09c-.66 0-1.25.4-1.51 1Z"/>"#,
            Self::Bell => r#"<path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.73 21a2 2 0 0 1-3.46 0"/>"#,
            Self::BellOff => r#"<path d="M13.73 21a2 2 0 0 1-3.46 0"/><path d="M18.63 13A17.89 17.89 0 0 1 18 8"/><path d="M6.26 6.26A5.86 5.86 0 0 0 6 8c0 7-3 9-3 9h14"/><path d="M18 8a6 6 0 0 0-9.33-5"/><line x1="2" y1="2" x2="22" y2="22"/>"#,
            Self::Calendar => r#"<rect x="3" y="4" width="18" height="18" rx="2"/><line x1="16" y1="2" x2="16" y2="6"/><line x1="8" y1="2" x2="8" y2="6"/><line x1="3" y1="10" x2="21" y2="10"/>"#,
            Self::Clock => r#"<circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15.5 14"/>"#,
            Self::Play => r#"<polygon points="6 4 20 12 6 20 6 4" fill="currentColor"/>"#,
            Self::Pause => r#"<rect x="6" y="4" width="4" height="16" rx="1" fill="currentColor"/><rect x="14" y="4" width="4" height="16" rx="1" fill="currentColor"/>"#,
            Self::SkipNext => r#"<polygon points="5 4 15 12 5 20 5 4" fill="currentColor"/><line x1="19" y1="5" x2="19" y2="19"/>"#,
            Self::SkipPrev => r#"<polygon points="19 20 9 12 19 4 19 20" fill="currentColor"/><line x1="5" y1="5" x2="5" y2="19"/>"#,
            Self::Search => r#"<circle cx="11" cy="11" r="7"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>"#,
            Self::Close => r#"<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>"#,
            Self::Check => r#"<polyline points="20 6 9 17 4 12"/>"#,
            Self::ChevronRight => r#"<polyline points="9 18 15 12 9 6"/>"#,
            Self::ChevronDown => r#"<polyline points="6 9 12 15 18 9"/>"#,
            Self::Edit => r#"<path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 1 1 3 3L7 19l-4 1 1-4Z"/>"#,
            Self::Wallpaper => r#"<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="m21 15-5-5L5 21"/>"#,
            Self::Camera => r#"<path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/><circle cx="12" cy="13" r="4"/>"#,
            Self::Record => r#"<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="4" fill="currentColor"/>"#,
            Self::Keyboard => r#"<rect x="2" y="5" width="20" height="14" rx="2"/><path d="M6 9h.01M10 9h.01M14 9h.01M18 9h.01M6 13h.01M18 13h.01M9 15h6"/>"#,
            Self::Battery => r#"<rect x="2" y="7" width="18" height="10" rx="2"/><line x1="22" y1="10" x2="22" y2="14"/>"#,
            Self::BatteryCharging => r#"<rect x="2" y="7" width="18" height="10" rx="2"/><line x1="22" y1="10" x2="22" y2="14"/><polyline points="12 9 9.5 12.5 12.5 12.5 10 15.5"/>"#,
            Self::Cpu => r#"<rect x="5" y="5" width="14" height="14" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M9 1v4m6-4v4M9 19v4m6-4v4M1 9h4m-4 6h4M19 9h4m-4 6h4"/>"#,
            Self::Gamepad => r#"<rect x="2" y="6" width="20" height="12" rx="4"/><path d="M6 12h4m-2-2v4"/><circle cx="15.5" cy="11" r="1" fill="currentColor"/><circle cx="17.5" cy="13" r="1" fill="currentColor"/>"#,
            Self::Visualizer => r#"<line x1="4" y1="10" x2="4" y2="14"/><line x1="8" y1="6" x2="8" y2="18"/><line x1="12" y1="3" x2="12" y2="21"/><line x1="16" y1="8" x2="16" y2="16"/><line x1="20" y1="10" x2="20" y2="14"/>"#,
            Self::Plugins => r#"<path d="M12 2v5m4-3v3M8 4v3"/><path d="M6 7h12v4a6 6 0 0 1-12 0V7Z"/><line x1="12" y1="17" x2="12" y2="22"/>"#,
            Self::Folder => r#"<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>"#,
            Self::Copy => r#"<rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>"#,
            Self::Trash => r#"<polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6m4-6v6"/>"#,
            Self::Plus => r#"<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>"#,
            Self::Minus => r#"<line x1="5" y1="12" x2="19" y2="12"/>"#,
            Self::Info => r#"<circle cx="12" cy="12" r="9"/><line x1="12" y1="16" x2="12" y2="12"/><circle cx="12" cy="8" r="0.8" fill="currentColor"/>"#,
            Self::Warning => r#"<path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0Z"/><line x1="12" y1="9" x2="12" y2="13"/><circle cx="12" cy="17" r="0.8" fill="currentColor"/>"#,
        };
        // Static-string leak avoided by boxing only on demand via svg_bytes().
        // Keep a &'static str template table or return the body and wrap in svg_bytes().
        body
    }

    pub fn svg_bytes(self) -> Vec<u8> {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
            self.svg_markup()
        )
        .into_bytes()
    }
}

/// Renders a crisp theme-tinted bundled SVG icon.
pub fn vector_icon<'a>(icon: IconName, size: f32, color: Color) -> Svg<'a> {
    svg(svg::Handle::from_memory(icon.svg_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}
