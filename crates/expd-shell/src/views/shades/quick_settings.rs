//! Exact `v2.1.0` `QuickSettingsContent` (`372px` wide) & all 5 built-in subpages:
//! - Main page: header buttons, Brightness & Volume `A17Slider`s, 4-column greedy-packed
//!   dynamic tile grid (`1×1` compact & `2×1` `WideTile`/`SplitTile`), footer (battery + PSS)
//! - Wi-Fi / Ethernet subpage (scan, hotspot with eye-reveal & create form, inline password prompt)
//! - Bluetooth subpage (discovery auto-stopped on leave, device list)
//! - Audio / Sound & Mixer subpage (master output, sinks, mic, sources, per-app streams, hardware profiles)
//! - Night Light subpage (`2000K–6500K` slider + 5 presets)
//! - Edit Tiles subpage (select, resize `1×1 <-> 2×1`, reorder, undo stack, add/remove tray)

use expd_core::audio::AudioState;
use expd_core::backlight::BacklightState;
use expd_core::bluetooth::BluetoothState;
use expd_core::config::ShellConfig;
use expd_core::network::NetworkState;
use expd_core::power_profiles::PowerProfileState;
use expd_core::runtime::MemoryStats;
use expd_core::upower::BatteryState;
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::widgets::{
    a17_slider, compact_tile, m3_switch, smooth_pill_button, split_tile, wide_tile,
};
use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text, text_input};
use iced::{Alignment, Background, Border, Color, Element, Length};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QsPage {
    #[default]
    Main,
    Wifi,
    Bluetooth,
    Audio,
    NightLight,
    Edit,
}

#[derive(Debug, Clone)]
pub enum QsMessage {
    Navigate(QsPage),
    Back,
    // Header shortcuts
    OpenWallpapers,
    OpenSettings,
    LockSession,
    OpenPowerSession,
    // Sliders & Quick toggles
    SetBrightness(f32),
    SetVolume(f32),
    ToggleMute,
    SetMicVolume(f32),
    ToggleMicMute,
    ToggleDarkMode,
    ToggleWifi,
    ToggleBluetooth,
    ToggleDnd,
    CyclePowerProfile,
    ToggleGameMode,
    ToggleVisualizer,
    ToggleNightLight,
    SetNightLightTemp(u32),
    // Wi-Fi / Ethernet subpage
    ScanWifi,
    ClickWifiAp {
        ap_path: String,
        ssid: String,
        secured: bool,
        known: bool,
        active: bool,
    },
    PromptWifiPassword {
        ap_path: String,
        ssid: String,
    },
    WifiPasswordChanged(String),
    SubmitWifiPassword,
    CancelWifiPassword,
    ToggleHotspotForm,
    HotspotSsidChanged(String),
    HotspotPassChanged(String),
    StartHotspot,
    StopHotspot,
    ToggleHotspotPassReveal,
    ToggleEthernet {
        device: String,
        connected: bool,
    },
    // Bluetooth subpage
    ToggleBtDiscovery,
    ConnectBt(String),
    DisconnectBt(String),
    // Audio subpage
    SetDefaultSink(String),
    SetDefaultSource(String),
    SetAppVolume(u32, f32),
    ToggleAppMute(u32),
    ToggleProfilesAccordion,
    SetCardProfile {
        card: String,
        profile: String,
    },
    // Edit Tiles subpage
    EditSelect(String),
    EditToggleSpan(String),
    EditMove {
        id: String,
        delta: i32,
    },
    EditRemove(String),
    EditAdd(String),
    EditUndo,
}

#[derive(Debug, Clone)]
struct EditSnapshot {
    tiles: Vec<String>,
    spans: HashMap<String, u8>,
    selected: Option<String>,
}

#[derive(Debug, Default)]
pub struct QsShadeState {
    pub page: QsPage,
    // Wi-Fi password prompt
    pub wifi_pw_target: Option<(String, String)>, // (ap_path, ssid)
    pub wifi_pw_input: String,
    // Hotspot UI
    pub hotspot_form_open: bool,
    pub hotspot_ssid_input: String,
    pub hotspot_pass_input: String,
    pub hotspot_pass_revealed: bool,
    // Audio profiles accordion
    pub profiles_expanded: bool,
    // Edit tiles state
    pub edit_tiles: Vec<String>,
    pub edit_spans: HashMap<String, u8>,
    pub edit_selected: Option<String>,
    edit_undo: Vec<EditSnapshot>,
}

impl QsShadeState {
    pub fn has_text_input(&self) -> bool {
        self.page == QsPage::Wifi && (self.wifi_pw_target.is_some() || self.hotspot_form_open)
    }

    pub fn load_edit_from_config(&mut self, cfg: &ShellConfig) {
        let mut tiles: Vec<String> = Vec::new();
        for id in &cfg.bar.qs_tiles {
            if tile_meta(id).is_some() && !tiles.contains(id) {
                tiles.push(id.clone());
            }
        }
        if tiles.is_empty() {
            tiles = vec![
                "wifi".into(),
                "bluetooth".into(),
                "mic".into(),
                "dnd".into(),
                "ppd".into(),
                "audio".into(),
                "visualizer".into(),
            ];
        }
        let mut spans = HashMap::new();
        for &id in ALL_TILE_IDS {
            let sp = cfg.bar.qs_tile_spans.get(id).copied().unwrap_or(2);
            spans.insert(id.to_string(), if sp <= 1 { 1 } else { 2 });
        }
        self.edit_selected = tiles.first().cloned();
        self.edit_tiles = tiles;
        self.edit_spans = spans;
        self.edit_undo.clear();
    }

    pub fn push_edit_undo(&mut self) {
        self.edit_undo.push(EditSnapshot {
            tiles: self.edit_tiles.clone(),
            spans: self.edit_spans.clone(),
            selected: self.edit_selected.clone(),
        });
        if self.edit_undo.len() > 24 {
            self.edit_undo.remove(0);
        }
    }

    pub fn pop_edit_undo(&mut self) -> bool {
        if let Some(snap) = self.edit_undo.pop() {
            self.edit_tiles = snap.tiles;
            self.edit_spans = snap.spans;
            self.edit_selected = snap.selected;
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.edit_undo.is_empty()
    }
}

pub struct QsContext<'a, 't> {
    pub state: &'a QsShadeState,
    pub cfg: &'a ShellConfig,
    pub audio: &'a AudioState,
    pub backlight: &'a BacklightState,
    pub network: &'a NetworkState,
    pub bluetooth: &'a BluetoothState,
    pub power: &'a PowerProfileState,
    pub battery: &'a BatteryState,
    pub dnd: bool,
    pub memory: MemoryStats,
    pub theme: &'t ExpdTheme,
}

struct TileMeta {
    label: &'static str,
    icon: IconName,
    group: &'static str,
}

const ALL_TILE_IDS: &[&str] = &[
    "wifi",
    "bluetooth",
    "audio",
    "mic",
    "visualizer",
    "theme",
    "nightlight",
    "dnd",
    "gamemode",
    "ppd",
];

fn tile_meta(id: &str) -> Option<TileMeta> {
    Some(match id {
        "wifi" => TileMeta {
            label: "Wi-Fi",
            icon: IconName::Wifi,
            group: "Connectivity",
        },
        "bluetooth" => TileMeta {
            label: "Bluetooth",
            icon: IconName::Bluetooth,
            group: "Connectivity",
        },
        "audio" => TileMeta {
            label: "Sound",
            icon: IconName::VolumeHigh,
            group: "Sound & Media",
        },
        "mic" => TileMeta {
            label: "Microphone",
            icon: IconName::Mic,
            group: "Sound & Media",
        },
        "visualizer" => TileMeta {
            label: "Visualizer",
            icon: IconName::Visualizer,
            group: "Sound & Media",
        },
        "theme" => TileMeta {
            label: "Theme",
            icon: IconName::Moon,
            group: "System & Power",
        },
        "nightlight" => TileMeta {
            label: "Night Light",
            icon: IconName::NightLight,
            group: "System & Power",
        },
        "dnd" => TileMeta {
            label: "Do Not Disturb",
            icon: IconName::BellOff,
            group: "System & Power",
        },
        "gamemode" => TileMeta {
            label: "Game Mode",
            icon: IconName::Gamepad,
            group: "System & Power",
        },
        "ppd" => TileMeta {
            label: "Power",
            icon: IconName::PowerBalanced,
            group: "System & Power",
        },
        _ => return None,
    })
}

pub fn view<'a>(ctx: &QsContext<'a, '_>) -> Element<'a, QsMessage> {
    match ctx.state.page {
        QsPage::Main => view_main(ctx),
        QsPage::Wifi => view_wifi(ctx),
        QsPage::Bluetooth => view_bluetooth(ctx),
        QsPage::Audio => view_audio(ctx),
        QsPage::NightLight => view_nightlight(ctx),
        QsPage::Edit => view_edit_tiles(ctx),
    }
}

// ───────────────────── Main Page ─────────────────────

fn header_circle<'a>(
    icon: IconName,
    theme: &ExpdTheme,
    msg: QsMessage,
) -> Element<'a, QsMessage> {
    let c = theme.colors;
    smooth_pill_button(
        vector_icon(icon, 17.0, c.on_surface),
        Length::Fixed(32.0),
        32.0,
        0.0,
        with_alpha(c.surface_container_highest, 0.0),
        c.surface_container_highest,
        msg,
    )
}

fn slider_side_circle<'a>(
    icon: IconName,
    active: bool,
    theme: &ExpdTheme,
    msg: QsMessage,
) -> Element<'a, QsMessage> {
    let c = theme.colors;
    let fg = if active {
        c.on_primary_container
    } else {
        c.on_surface
    };
    let bg_rest = if active {
        c.primary_container
    } else {
        c.surface_container_high
    };
    let bg_hover = if active {
        expd_ui::theme::lerp_color(c.primary_container, c.on_primary_container, 0.08)
    } else {
        c.surface_container_highest
    };
    smooth_pill_button(
        vector_icon(icon, 16.0, fg),
        Length::Fixed(34.0),
        34.0,
        0.0,
        bg_rest,
        bg_hover,
        msg,
    )
}

fn view_main<'a>(ctx: &QsContext<'a, '_>) -> Element<'a, QsMessage> {
    let c = ctx.theme.colors;
    let is_dark = ctx.cfg.appearance.dark_mode;

    // 1. Exact v2.1.0 header row: transparent circles fading smoothly on hover + Power chevron pill
    let power_btn = smooth_pill_button(
        row![
            vector_icon(IconName::Power, 16.0, c.on_surface),
            vector_icon(IconName::ChevronDown, 11.0, c.on_surface_variant),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
        Length::Shrink,
        32.0,
        7.0,
        with_alpha(c.surface_container_highest, 0.0),
        c.surface_container_highest,
        QsMessage::OpenPowerSession,
    );

    let header = row![
        header_circle(IconName::Wallpaper, ctx.theme, QsMessage::OpenWallpapers),
        header_circle(IconName::Settings, ctx.theme, QsMessage::OpenSettings),
        header_circle(IconName::Edit, ctx.theme, QsMessage::Navigate(QsPage::Edit)),
        header_circle(IconName::Lock, ctx.theme, QsMessage::LockSession),
        Space::new().width(Length::Fill),
        power_btn,
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // 2. Brightness & Volume A17Sliders (with exact v2.1.0 34×34 companion circles)
    let mut sliders_col = column![].spacing(10).width(Length::Fill);

    if ctx.backlight.available && ctx.backlight.max_brightness > 0 {
        let br_val = (ctx.backlight.brightness as f32 / ctx.backlight.max_brightness as f32)
            .clamp(0.0, 1.0);
        sliders_col = sliders_col.push(
            row![
                a17_slider(
                    IconName::Brightness,
                    br_val,
                    0.02..=1.0,
                    false,
                    ctx.theme,
                    QsMessage::SetBrightness,
                ),
                slider_side_circle(
                    if is_dark { IconName::Moon } else { IconName::Sun },
                    is_dark,
                    ctx.theme,
                    QsMessage::ToggleDarkMode,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    let vol_icon = if ctx.audio.muted || ctx.audio.volume <= 0.005 {
        IconName::VolumeMute
    } else if ctx.audio.volume < 0.45 {
        IconName::VolumeLow
    } else {
        IconName::VolumeHigh
    };
    let mut vol_row = row![
        a17_slider(
            vol_icon,
            ctx.audio.volume.clamp(0.0, 1.0) as f32,
            0.0..=1.0,
            ctx.audio.muted,
            ctx.theme,
            QsMessage::SetVolume,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if !(ctx.backlight.available && ctx.backlight.max_brightness > 0) {
        vol_row = vol_row.push(slider_side_circle(
            if is_dark { IconName::Moon } else { IconName::Sun },
            is_dark,
            ctx.theme,
            QsMessage::ToggleDarkMode,
        ));
    }
    vol_row = vol_row.push(slider_side_circle(
        IconName::Sliders,
        false,
        ctx.theme,
        QsMessage::Navigate(QsPage::Audio),
    ));
    sliders_col = sliders_col.push(vol_row);

    // 3. 4-Column Dynamic Greedy-Packed Tile Grid (exact v2.1.0 gap=10, rowH=58)
    let raw_tiles: Vec<&str> = if ctx.cfg.bar.qs_tiles.is_empty() {
        vec!["wifi", "bluetooth", "mic", "dnd", "ppd", "audio", "visualizer"]
    } else {
        ctx.cfg.bar.qs_tiles.iter().map(|s| s.as_str()).collect()
    };

    let mut rows_of_tiles: Vec<Vec<(&str, u8)>> = Vec::new();
    let mut cur_row: Vec<(&str, u8)> = Vec::new();
    let mut cur_cols = 0u8;

    for id in raw_tiles {
        if id == "ppd" && !ctx.power.available {
            continue;
        }
        if tile_meta(id).is_none() {
            continue;
        }
        let span = ctx
            .cfg
            .bar
            .qs_tile_spans
            .get(id)
            .copied()
            .map(|s| if s <= 1 { 1 } else { 2 })
            .unwrap_or(2);
        if cur_cols + span > 4 {
            rows_of_tiles.push(cur_row);
            cur_row = Vec::new();
            cur_cols = 0;
        }
        cur_row.push((id, span));
        cur_cols += span;
    }
    if !cur_row.is_empty() {
        rows_of_tiles.push(cur_row);
    }

    let mut grid_col = column![].spacing(10).width(Length::Fill);
    for tile_row in rows_of_tiles {
        let mut r = row![].spacing(10).width(Length::Fill);
        let mut used = 0u8;
        for (id, span) in tile_row {
            used += span;
            let el = render_qs_tile(ctx, id, span);
            r = r.push(container(el).width(Length::FillPortion(span as u16)));
        }
        if used < 4 {
            r = r.push(Space::new().width(Length::FillPortion((4 - used) as u16)));
        }
        grid_col = grid_col.push(r);
    }

    // 4. Footer: Compositor + Battery + PSS
    let left_footer = if ctx.battery.has_battery {
        let verb = if ctx.battery.charging {
            "Charging"
        } else {
            "Battery"
        };
        format!("Umbriel · {verb} {}%", ctx.battery.percent.min(100))
    } else {
        "Umbriel · Desktop".to_string()
    };

    let mut footer = row![
        text(left_footer)
            .size(10.5)
            .font(ctx.theme.font_sans_medium)
            .color(c.on_surface_variant),
        Space::new().width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    if ctx.memory.pss_mib > 0.0 {
        footer = footer.push(
            text(format!("PSS {:.1} MiB", ctx.memory.pss_mib))
                .size(10.0)
                .font(ctx.theme.font_mono)
                .color(with_alpha(c.on_surface_variant, 0.85)),
        );
    }

    column![header, sliders_col, grid_col, footer]
        .spacing(11)
        .width(Length::Fill)
        .into()
}

fn render_qs_tile<'a>(ctx: &QsContext<'a, '_>, id: &str, span: u8) -> Element<'a, QsMessage> {
    let t = ctx.theme;
    match id {
        "wifi" => {
            let eth_only = !ctx.network.has_wifi;
            let active = if eth_only {
                ctx.network.ethernet_connected
            } else {
                ctx.network.wifi_enabled || ctx.network.ethernet_connected
            };
            let icon = if ctx.network.ethernet_connected && !ctx.network.wifi_connected {
                IconName::Ethernet
            } else if active {
                IconName::Wifi
            } else {
                IconName::WifiOff
            };
            let label = if eth_only { "Ethernet" } else { "Wi-Fi" };
            let sub = if ctx.network.wifi_connected && !ctx.network.active_ssid.is_empty() {
                ctx.network.active_ssid.clone()
            } else if ctx.network.ethernet_connected {
                "Connected".into()
            } else if ctx.network.wifi_enabled {
                "Not connected".into()
            } else {
                "Off".into()
            };
            if span <= 1 {
                compact_tile(icon, active, t, QsMessage::ToggleWifi, Some(QsMessage::Navigate(QsPage::Wifi)))
            } else {
                split_tile(icon, label, sub, active, t, QsMessage::ToggleWifi, QsMessage::Navigate(QsPage::Wifi))
            }
        }
        "bluetooth" => {
            let active = ctx.bluetooth.powered;
            let icon = if active {
                IconName::Bluetooth
            } else {
                IconName::BluetoothOff
            };
            let sub = if !ctx.bluetooth.connected_name.is_empty() {
                ctx.bluetooth.connected_name.clone()
            } else if active {
                "On".into()
            } else {
                "Off".into()
            };
            if span <= 1 {
                compact_tile(icon, active, t, QsMessage::ToggleBluetooth, Some(QsMessage::Navigate(QsPage::Bluetooth)))
            } else {
                split_tile(icon, "Bluetooth", sub, active, t, QsMessage::ToggleBluetooth, QsMessage::Navigate(QsPage::Bluetooth))
            }
        }
        "audio" => {
            let active = !ctx.audio.muted;
            let icon = if ctx.audio.muted || ctx.audio.volume <= 0.005 {
                IconName::VolumeMute
            } else if ctx.audio.volume < 0.45 {
                IconName::VolumeLow
            } else {
                IconName::VolumeHigh
            };
            let sub = if ctx.audio.muted {
                "Muted".into()
            } else {
                format!("{}%", (ctx.audio.volume * 100.0).round() as i32)
            };
            if span <= 1 {
                compact_tile(icon, active, t, QsMessage::ToggleMute, Some(QsMessage::Navigate(QsPage::Audio)))
            } else {
                split_tile(icon, "Sound", sub, active, t, QsMessage::ToggleMute, QsMessage::Navigate(QsPage::Audio))
            }
        }
        "nightlight" => {
            let active = ctx.cfg.night_light.enabled;
            let sub = if active {
                format!("{}K", ctx.cfg.night_light.temperature_k)
            } else {
                "Off".into()
            };
            if span <= 1 {
                compact_tile(IconName::NightLight, active, t, QsMessage::ToggleNightLight, Some(QsMessage::Navigate(QsPage::NightLight)))
            } else {
                split_tile(IconName::NightLight, "Night Light", sub, active, t, QsMessage::ToggleNightLight, QsMessage::Navigate(QsPage::NightLight))
            }
        }
        "mic" => {
            let active = !ctx.audio.mic_muted;
            let icon = if active { IconName::Mic } else { IconName::MicOff };
            let sub = if active { "Active" } else { "Muted" };
            if span <= 1 {
                compact_tile(icon, active, t, QsMessage::ToggleMicMute, None)
            } else {
                wide_tile(icon, "Mic", sub, active, t, QsMessage::ToggleMicMute)
            }
        }
        "theme" => {
            let dark = ctx.cfg.appearance.dark_mode;
            let icon = if dark { IconName::Moon } else { IconName::Sun };
            let sub = if dark { "Dark" } else { "Light" };
            if span <= 1 {
                compact_tile(icon, dark, t, QsMessage::ToggleDarkMode, None)
            } else {
                wide_tile(icon, "Theme", sub, dark, t, QsMessage::ToggleDarkMode)
            }
        }
        "dnd" => {
            let active = ctx.dnd;
            let icon = if active { IconName::BellOff } else { IconName::Bell };
            let sub = if active { "Silenced" } else { "Off" };
            if span <= 1 {
                compact_tile(icon, active, t, QsMessage::ToggleDnd, None)
            } else {
                wide_tile(icon, "DND", sub, active, t, QsMessage::ToggleDnd)
            }
        }
        "ppd" => {
            let p = ctx.power.active.as_str();
            let (icon, sub, active) = match p {
                "performance" => (IconName::PowerPerf, "Performance", true),
                "power-saver" => (IconName::PowerSaver, "Power Saver", true),
                _ => (IconName::PowerBalanced, "Balanced", false),
            };
            if span <= 1 {
                compact_tile(icon, active, t, QsMessage::CyclePowerProfile, None)
            } else {
                wide_tile(icon, "Power", sub, active, t, QsMessage::CyclePowerProfile)
            }
        }
        "gamemode" => {
            let active = ctx.cfg.dock.game_mode;
            let sub = if active { "Active" } else { "Off" };
            if span <= 1 {
                compact_tile(IconName::Gamepad, active, t, QsMessage::ToggleGameMode, None)
            } else {
                wide_tile(IconName::Gamepad, "Game Mode", sub, active, t, QsMessage::ToggleGameMode)
            }
        }
        "visualizer" => {
            let active = ctx.cfg.media.visualizer_enabled;
            let sub = if active { "On" } else { "Off" };
            if span <= 1 {
                compact_tile(IconName::Visualizer, active, t, QsMessage::ToggleVisualizer, None)
            } else {
                wide_tile(IconName::Visualizer, "Visualizer", sub, active, t, QsMessage::ToggleVisualizer)
            }
        }
        _ => Space::new().into(),
    }
}

// ───────────────────── Shared Subpage Header & Row Helpers ─────────────────────

fn subpage_header<'a>(
    title: &'static str,
    theme: &ExpdTheme,
    trailing: Vec<Element<'a, QsMessage>>,
) -> Element<'a, QsMessage> {
    let c = theme.colors;
    let back_btn = button(
        container(vector_icon(IconName::ChevronLeft, 16.0, c.on_surface))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(30.0))
    .height(Length::Fixed(30.0))
    .padding(0)
    .style(move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => c.surface_container_highest,
            _ => c.surface_container_high,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: c.on_surface,
            border: Border {
                radius: 15.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press(QsMessage::Back);

    let mut r = row![
        back_btn,
        text(title)
            .size(15.0)
            .font(theme.font_sans_semibold)
            .color(c.on_surface),
        Space::new().width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    for el in trailing {
        r = r.push(el);
    }
    r.into()
}

fn input_style(
    theme: &ExpdTheme,
) -> impl Fn(&iced::Theme, text_input::Status) -> text_input::Style + 'static {
    let c = theme.colors;
    move |_t, status| {
        let focused = matches!(status, text_input::Status::Focused { .. });
        text_input::Style {
            background: Background::Color(c.surface_container),
            border: Border {
                color: if focused { c.primary } else { c.outline_variant },
                width: if focused { 1.5 } else { 1.0 },
                radius: 10.0.into(),
            },
            icon: c.on_surface_variant,
            placeholder: with_alpha(c.on_surface_variant, 0.65),
            value: c.on_surface,
            selection: c.primary_container,
        }
    }
}

// ───────────────────── Wi-Fi / Ethernet Subpage ─────────────────────

fn view_wifi<'a>(ctx: &QsContext<'a, '_>) -> Element<'a, QsMessage> {
    let c = ctx.theme.colors;
    let net = ctx.network;
    let hotspot_active = net.hotspot_active;
    let hotspot_form_open = ctx.state.hotspot_form_open;

    let mut trailing: Vec<Element<'_, QsMessage>> = Vec::new();
    if net.has_wifi {
        trailing.push(header_circle(IconName::Refresh, ctx.theme, QsMessage::ScanWifi));
        trailing.push(
            button(
                container(vector_icon(
                    IconName::Hotspot,
                    15.0,
                    if hotspot_active || hotspot_form_open {
                        c.on_primary
                    } else {
                        c.on_surface
                    },
                ))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            )
            .width(Length::Fixed(32.0))
            .height(Length::Fixed(32.0))
            .padding(0)
            .style(move |_, status| {
                let on = hotspot_active || hotspot_form_open;
                let bg = if on {
                    c.primary
                } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    c.surface_container_highest
                } else {
                    c.surface_container_high
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: if on { c.on_primary } else { c.on_surface },
                    border: Border {
                        radius: 16.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(QsMessage::ToggleHotspotForm)
            .into(),
        );
        trailing.push(m3_switch(None, net.wifi_enabled, ctx.theme, |_| QsMessage::ToggleWifi).into());
    }

    let mut col = column![subpage_header(
        if net.has_wifi { "Network" } else { "Ethernet" },
        ctx.theme,
        trailing,
    )]
    .spacing(10)
    .width(Length::Fill);

    // Status / error banner
    if !net.status_msg.is_empty() {
        col = col.push(
            container(
                text(net.status_msg.as_str())
                    .size(11.0)
                    .font(ctx.theme.font_sans_medium)
                    .color(c.error),
            )
            .width(Length::Fill)
            .padding([7.0, 10.0])
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(c.error, 0.14))),
                border: Border {
                    color: with_alpha(c.error, 0.38),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    // Active Hotspot card
    if net.hotspot_active {
        let pass_display = if ctx.state.hotspot_pass_revealed {
            net.hotspot_password.as_str()
        } else {
            "••••••••"
        };
        col = col.push(
            container(
                column![
                    row![
                        vector_icon(IconName::Hotspot, 16.0, c.on_primary_container),
                        column![
                            text(format!("Hotspot · {}", net.hotspot_ssid))
                                .size(12.0)
                                .font(ctx.theme.font_sans_semibold)
                                .color(c.on_primary_container),
                            text(format!("Password: {pass_display}"))
                                .size(10.5)
                                .font(ctx.theme.font_mono)
                                .color(with_alpha(c.on_primary_container, 0.85)),
                        ]
                        .spacing(1)
                        .width(Length::Fill),
                        button(vector_icon(
                            if ctx.state.hotspot_pass_revealed {
                                IconName::EyeOff
                            } else {
                                IconName::Eye
                            },
                            14.0,
                            c.on_primary_container,
                        ))
                        .padding(6.0)
                        .style(|_, _| button::Style {
                            background: None,
                            ..Default::default()
                        })
                        .on_press(QsMessage::ToggleHotspotPassReveal),
                        button(text("Stop").size(11.0).font(ctx.theme.font_sans_semibold))
                            .padding([4.0, 10.0])
                            .style(move |_, _| button::Style {
                                background: Some(Background::Color(c.error)),
                                text_color: c.on_error(),
                                border: Border {
                                    radius: 10.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .on_press(QsMessage::StopHotspot),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding(10.0)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.primary_container)),
                border: Border {
                    radius: 16.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    } else if ctx.state.hotspot_form_open {
        col = col.push(
            container(
                column![
                    text("Start Wi-Fi Hotspot")
                        .size(12.0)
                        .font(ctx.theme.font_sans_semibold)
                        .color(c.on_surface),
                    text_input("Hotspot SSID (optional)", &ctx.state.hotspot_ssid_input)
                        .on_input(QsMessage::HotspotSsidChanged)
                        .size(12.0)
                        .padding([6.0, 10.0])
                        .style(input_style(ctx.theme)),
                    text_input("Password (8+ chars, optional)", &ctx.state.hotspot_pass_input)
                        .on_input(QsMessage::HotspotPassChanged)
                        .on_submit(QsMessage::StartHotspot)
                        .secure(true)
                        .size(12.0)
                        .padding([6.0, 10.0])
                        .style(input_style(ctx.theme)),
                    row![
                        Space::new().width(Length::Fill),
                        button(text("Cancel").size(11.0))
                            .padding([5.0, 10.0])
                            .style(move |_, _| button::Style {
                                background: Some(Background::Color(c.surface_container)),
                                text_color: c.on_surface_variant,
                                border: Border {
                                    radius: 10.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .on_press(QsMessage::ToggleHotspotForm),
                        button(text("Start").size(11.0).font(ctx.theme.font_sans_semibold))
                            .padding([5.0, 12.0])
                            .style(move |_, _| button::Style {
                                background: Some(Background::Color(c.primary)),
                                text_color: c.on_primary,
                                border: Border {
                                    radius: 10.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .on_press(QsMessage::StartHotspot),
                    ]
                    .spacing(6),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding(10.0)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.surface_container_high)),
                border: Border {
                    radius: 16.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }

    // Inline Wi-Fi password prompt
    if let Some((_, ssid)) = &ctx.state.wifi_pw_target {
        col = col.push(
            container(
                column![
                    text(format!("Connect to {ssid}"))
                        .size(12.0)
                        .font(ctx.theme.font_sans_semibold)
                        .color(c.on_surface),
                    text_input("Wi-Fi password", &ctx.state.wifi_pw_input)
                        .on_input(QsMessage::WifiPasswordChanged)
                        .on_submit(QsMessage::SubmitWifiPassword)
                        .secure(true)
                        .size(12.0)
                        .padding([6.0, 10.0])
                        .style(input_style(ctx.theme)),
                    row![
                        Space::new().width(Length::Fill),
                        button(text("Cancel").size(11.0))
                            .padding([5.0, 10.0])
                            .style(move |_, _| button::Style {
                                background: Some(Background::Color(c.surface_container)),
                                text_color: c.on_surface_variant,
                                border: Border {
                                    radius: 10.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .on_press(QsMessage::CancelWifiPassword),
                        button(text("Connect").size(11.0).font(ctx.theme.font_sans_semibold))
                            .padding([5.0, 12.0])
                            .style(move |_, _| button::Style {
                                background: Some(Background::Color(c.primary)),
                                text_color: c.on_primary,
                                border: Border {
                                    radius: 10.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .on_press(QsMessage::SubmitWifiPassword),
                    ]
                    .spacing(6),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding(10.0)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.surface_container_high)),
                border: Border {
                    color: c.primary,
                    width: 1.0,
                    radius: 16.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    // Ethernet devices
    if !net.ethernet_devices.is_empty() {
        let mut eth_col = column![
            text("Ethernet")
                .size(11.0)
                .font(ctx.theme.font_sans_semibold)
                .color(c.on_surface_variant),
        ]
        .spacing(4)
        .width(Length::Fill);

        for dev in &net.ethernet_devices {
            let fg = if dev.connected {
                c.on_primary_container
            } else {
                c.on_surface
            };
            let bg = if dev.connected {
                c.primary_container
            } else {
                c.surface_container_high
            };
            let mut detail_parts = Vec::new();
            if !dev.ip.is_empty() {
                detail_parts.push(dev.ip.as_str());
            }
            if !dev.speed.is_empty() {
                detail_parts.push(dev.speed.as_str());
            }
            if detail_parts.is_empty() {
                detail_parts.push(dev.state.as_str());
            }
            let detail = detail_parts.join(" · ");

            eth_col = eth_col.push(
                button(
                    row![
                        vector_icon(IconName::Ethernet, 16.0, fg),
                        column![
                            row![
                                text(if dev.connection.is_empty() {
                                    dev.device.as_str()
                                } else {
                                    dev.connection.as_str()
                                })
                                .size(12.0)
                                .font(ctx.theme.font_sans_semibold)
                                .color(fg),
                                text(dev.bus.as_str())
                                    .size(9.5)
                                    .font(ctx.theme.font_mono)
                                    .color(with_alpha(fg, 0.72)),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                            text(detail)
                                .size(10.5)
                                .font(ctx.theme.font_sans)
                                .color(with_alpha(fg, 0.78)),
                        ]
                        .spacing(1)
                        .width(Length::Fill),
                        text(if dev.connected { "Disconnect" } else { "Connect" })
                            .size(11.0)
                            .font(ctx.theme.font_sans_semibold)
                            .color(fg),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8.0, 12.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hov && !dev.connected {
                            c.surface_container_highest
                        } else {
                            bg
                        })),
                        text_color: fg,
                        border: Border {
                            radius: 14.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .on_press(QsMessage::ToggleEthernet {
                    device: dev.device.clone(),
                    connected: !dev.connected,
                }),
            );
        }
        col = col.push(eth_col);
    }

    // Wi-Fi AP list (top 7)
    if net.has_wifi {
        if !net.wifi_enabled {
            col = col.push(
                text("Wi-Fi is turned off")
                    .size(12.0)
                    .font(ctx.theme.font_sans)
                    .color(c.on_surface_variant),
            );
        } else if net.networks.is_empty() {
            col = col.push(
                text(if net.scanning {
                    "Scanning for networks…"
                } else {
                    "No Wi-Fi networks found"
                })
                .size(12.0)
                .font(ctx.theme.font_sans)
                .color(c.on_surface_variant),
            );
        } else {
            let mut ap_col = column![].spacing(4).width(Length::Fill);
            for ap in net.networks.iter().take(7) {
                let is_connecting = !net.connecting_ssid.is_empty() && net.connecting_ssid == ap.ssid;
                let fg = if ap.active {
                    c.on_primary_container
                } else {
                    c.on_surface
                };
                let bg = if ap.active {
                    c.primary_container
                } else {
                    c.surface_container_high
                };

                let mut trailing_row = row![].spacing(6).align_y(Alignment::Center);
                if ap.secured {
                    trailing_row = trailing_row.push(vector_icon(
                        IconName::Lock,
                        12.0,
                        with_alpha(fg, 0.72),
                    ));
                }
                if ap.active {
                    trailing_row = trailing_row.push(vector_icon(IconName::Check, 14.0, fg));
                } else {
                    trailing_row = trailing_row.push(
                        text(format!("{}%", ap.strength))
                            .size(10.5)
                            .font(ctx.theme.font_mono)
                            .color(with_alpha(fg, 0.72)),
                    );
                }

                let btn = button(
                    row![
                        vector_icon(IconName::Wifi, 16.0, fg),
                        column![
                            text(ap.ssid.as_str())
                                .size(12.5)
                                .font(ctx.theme.font_sans_semibold)
                                .color(fg)
                                .width(Length::Fill)
                                .wrapping(text::Wrapping::Glyph)
                                .ellipsize(iced::advanced::text::Ellipsize::End(
                                    iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                                )),
                            text(if is_connecting {
                                "Connecting…"
                            } else if ap.active {
                                "Connected · click to disconnect"
                            } else if ap.known {
                                "Saved"
                            } else if ap.secured {
                                "Secured"
                            } else {
                                "Open"
                            })
                            .size(10.0)
                            .font(ctx.theme.font_sans)
                            .color(with_alpha(fg, 0.75)),
                        ]
                        .spacing(0)
                        .width(Length::Fill),
                        trailing_row,
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8.0, 12.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hov && !ap.active {
                            c.surface_container_highest
                        } else {
                            bg
                        })),
                        text_color: fg,
                        border: Border {
                            radius: 14.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .on_press(QsMessage::ClickWifiAp {
                    ap_path: ap.ap_path.clone(),
                    ssid: ap.ssid.clone(),
                    secured: ap.secured,
                    known: ap.known,
                    active: ap.active,
                });

                let el: Element<'_, QsMessage> = if ap.secured {
                    mouse_area(btn)
                        .on_right_press(QsMessage::PromptWifiPassword {
                            ap_path: ap.ap_path.clone(),
                            ssid: ap.ssid.clone(),
                        })
                        .into()
                } else {
                    btn.into()
                };
                ap_col = ap_col.push(el);
            }
            col = col.push(ap_col);
        }
    }

    col.into()
}

// ───────────────────── Bluetooth Subpage ─────────────────────

fn view_bluetooth<'a>(ctx: &QsContext<'a, '_>) -> Element<'a, QsMessage> {
    let c = ctx.theme.colors;
    let bt = ctx.bluetooth;

    let scan_btn = button(
        container(vector_icon(
            IconName::Refresh,
            15.0,
            if bt.discovering {
                c.on_primary
            } else {
                c.on_surface
            },
        ))
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(Length::Fixed(32.0))
    .height(Length::Fixed(32.0))
    .padding(0)
    .style(move |_, status| {
        let bg = if bt.discovering {
            c.primary
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            c.surface_container_highest
        } else {
            c.surface_container_high
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if bt.discovering {
                c.on_primary
            } else {
                c.on_surface
            },
            border: Border {
                radius: 16.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press(QsMessage::ToggleBtDiscovery);

    let trailing = vec![
        scan_btn.into(),
        m3_switch(None, bt.powered, ctx.theme, |_| QsMessage::ToggleBluetooth).into(),
    ];

    let mut col = column![subpage_header("Bluetooth", ctx.theme, trailing)]
        .spacing(10)
        .width(Length::Fill);

    if !bt.available {
        col = col.push(
            text("No Bluetooth adapter detected")
                .size(12.0)
                .color(c.on_surface_variant),
        );
    } else if !bt.powered {
        col = col.push(
            text("Bluetooth is turned off")
                .size(12.0)
                .color(c.on_surface_variant),
        );
    } else if bt.devices.is_empty() {
        col = col.push(
            text(if bt.discovering {
                "Scanning for devices…"
            } else {
                "No devices found"
            })
            .size(12.0)
            .color(c.on_surface_variant),
        );
    } else {
        let mut dev_col = column![].spacing(4).width(Length::Fill);
        for dev in bt.devices.iter().take(7) {
            let fg = if dev.connected {
                c.on_primary_container
            } else {
                c.on_surface
            };
            let bg = if dev.connected {
                c.primary_container
            } else {
                c.surface_container_high
            };
            let status_txt = if dev.connected {
                "Connected"
            } else if dev.paired {
                "Paired"
            } else {
                "Available"
            };
            let msg = if dev.connected {
                QsMessage::DisconnectBt(dev.path.clone())
            } else {
                QsMessage::ConnectBt(dev.path.clone())
            };
            dev_col = dev_col.push(
                button(
                    row![
                        vector_icon(IconName::Bluetooth, 16.0, fg),
                        column![
                            text(if dev.name.is_empty() {
                                dev.address.as_str()
                            } else {
                                dev.name.as_str()
                            })
                            .size(12.5)
                            .font(ctx.theme.font_sans_semibold)
                            .color(fg)
                            .width(Length::Fill)
                            .wrapping(text::Wrapping::Glyph)
                            .ellipsize(iced::advanced::text::Ellipsize::End(
                                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                            )),
                            text(status_txt)
                                .size(10.0)
                                .color(with_alpha(fg, 0.75)),
                        ]
                        .spacing(0)
                        .width(Length::Fill),
                        if dev.connected {
                            Element::from(vector_icon(IconName::Check, 14.0, fg))
                        } else {
                            Space::new().width(0.0).into()
                        },
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8.0, 12.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hov && !dev.connected {
                            c.surface_container_highest
                        } else {
                            bg
                        })),
                        text_color: fg,
                        border: Border {
                            radius: 14.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .on_press(msg),
            );
        }
        col = col.push(dev_col);
    }

    col.into()
}

// ───────────────────── Audio / Sound & Mixer Subpage ─────────────────────

fn view_audio<'a>(ctx: &QsContext<'a, '_>) -> Element<'a, QsMessage> {
    let c = ctx.theme.colors;
    let audio = ctx.audio;

    let vol_icon = if audio.muted || audio.volume <= 0.005 {
        IconName::VolumeMute
    } else if audio.volume < 0.45 {
        IconName::VolumeLow
    } else {
        IconName::VolumeHigh
    };
    let mic_icon = if audio.mic_muted {
        IconName::MicOff
    } else {
        IconName::Mic
    };

    let mut body = column![
        // Master Output
        row![
            text("Output")
                .size(11.0)
                .font(ctx.theme.font_sans_semibold)
                .color(c.on_surface_variant),
            Space::new().width(Length::Fill),
            text(if audio.muted {
                "Muted".to_string()
            } else {
                format!("{}%", (audio.volume * 100.0).round() as i32)
            })
            .size(11.0)
            .font(ctx.theme.font_mono)
            .color(if audio.muted { c.error } else { c.primary }),
        ],
        row![
            a17_slider(
                vol_icon,
                audio.volume.clamp(0.0, 1.0) as f32,
                0.0..=1.0,
                audio.muted,
                ctx.theme,
                QsMessage::SetVolume,
            ),
            slider_side_circle(vol_icon, audio.muted, ctx.theme, QsMessage::ToggleMute),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .width(Length::Fill);

    // Output Sinks radio list
    if !audio.sinks.is_empty() {
        let mut sink_col = column![].spacing(4).width(Length::Fill);
        for sink in &audio.sinks {
            let active = sink.is_default;
            let fg = if active {
                c.on_primary_container
            } else {
                c.on_surface
            };
            let bg = if active {
                c.primary_container
            } else {
                c.surface_container_high
            };
            sink_col = sink_col.push(
                button(
                    row![
                        vector_icon(IconName::VolumeHigh, 14.0, fg),
                        text(sink.description.as_str())
                            .size(11.5)
                            .font(if active {
                                ctx.theme.font_sans_semibold
                            } else {
                                ctx.theme.font_sans
                            })
                            .color(fg)
                            .wrapping(text::Wrapping::Glyph)
                            .ellipsize(iced::advanced::text::Ellipsize::End(
                                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                            ))
                            .width(Length::Fill),
                        if active {
                            Element::from(vector_icon(IconName::Check, 13.0, fg))
                        } else {
                            Space::new().width(0.0).into()
                        },
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([7.0, 11.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hov && !active {
                            c.surface_container_highest
                        } else {
                            bg
                        })),
                        text_color: fg,
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .on_press(QsMessage::SetDefaultSink(sink.name.clone())),
            );
        }
        body = body.push(sink_col);
    }

    // Input Mic
    body = body
        .push(Space::new().height(2.0))
        .push(row![
            text("Input")
                .size(11.0)
                .font(ctx.theme.font_sans_semibold)
                .color(c.on_surface_variant),
            Space::new().width(Length::Fill),
            text(if audio.mic_muted {
                "Muted".to_string()
            } else {
                format!("{}%", (audio.mic_volume * 100.0).round() as i32)
            })
            .size(11.0)
            .font(ctx.theme.font_mono)
            .color(if audio.mic_muted { c.error } else { c.primary }),
        ])
        .push(
            row![
                a17_slider(
                    mic_icon,
                    audio.mic_volume.clamp(0.0, 1.0) as f32,
                    0.0..=1.0,
                    audio.mic_muted,
                    ctx.theme,
                    QsMessage::SetMicVolume,
                ),
                slider_side_circle(
                    mic_icon,
                    audio.mic_muted,
                    ctx.theme,
                    QsMessage::ToggleMicMute,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

    // Input Sources radio list
    if !audio.sources.is_empty() {
        let mut src_col = column![].spacing(4).width(Length::Fill);
        for src in &audio.sources {
            let active = src.is_default;
            let fg = if active {
                c.on_primary_container
            } else {
                c.on_surface
            };
            let bg = if active {
                c.primary_container
            } else {
                c.surface_container_high
            };
            src_col = src_col.push(
                button(
                    row![
                        vector_icon(IconName::Mic, 14.0, fg),
                        text(src.description.as_str())
                            .size(11.5)
                            .font(if active {
                                ctx.theme.font_sans_semibold
                            } else {
                                ctx.theme.font_sans
                            })
                            .color(fg)
                            .wrapping(text::Wrapping::Glyph)
                            .ellipsize(iced::advanced::text::Ellipsize::End(
                                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                            ))
                            .width(Length::Fill),
                        if active {
                            Element::from(vector_icon(IconName::Check, 13.0, fg))
                        } else {
                            Space::new().width(0.0).into()
                        },
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([7.0, 11.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hov && !active {
                            c.surface_container_highest
                        } else {
                            bg
                        })),
                        text_color: fg,
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .on_press(QsMessage::SetDefaultSource(src.name.clone())),
            );
        }
        body = body.push(src_col);
    }

    // Per-App Streams (top 6)
    if !audio.app_streams.is_empty() {
        body = body.push(Space::new().height(2.0)).push(
            text("Applications")
                .size(11.0)
                .font(ctx.theme.font_sans_semibold)
                .color(c.on_surface_variant),
        );
        for st in audio.app_streams.iter().take(6) {
            let idx = st.index;
            let st_icon = if st.muted || st.volume <= 0.005 {
                IconName::VolumeMute
            } else {
                IconName::VolumeHigh
            };
            let max_v = if st.volume > 1.02 { 1.5_f32 } else { 1.0_f32 };
            body = body.push(
                column![
                    row![
                        text(if st.name.is_empty() {
                            st.binary.as_str()
                        } else {
                            st.name.as_str()
                        })
                        .size(11.5)
                        .font(ctx.theme.font_sans_medium)
                        .color(c.on_surface)
                        .wrapping(text::Wrapping::Glyph)
                        .ellipsize(iced::advanced::text::Ellipsize::End(
                            iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                        ))
                        .width(Length::Fill),
                        text(if st.muted {
                            "Muted".to_string()
                        } else {
                            format!("{}%", (st.volume * 100.0).round() as i32)
                        })
                        .size(10.5)
                        .font(ctx.theme.font_mono)
                        .color(if st.muted { c.error } else { c.primary }),
                    ],
                    row![
                        a17_slider(
                            st_icon,
                            st.volume as f32,
                            0.0..=max_v,
                            st.muted,
                            ctx.theme,
                            move |v| QsMessage::SetAppVolume(idx, v),
                        ),
                        slider_side_circle(
                            st_icon,
                            st.muted,
                            ctx.theme,
                            QsMessage::ToggleAppMute(idx),
                        ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(4),
            );
        }
    }

    // Hardware Profiles collapsible accordion
    if !audio.cards.is_empty() {
        let acc_btn = button(
            row![
                text("Hardware Profiles")
                    .size(11.5)
                    .font(ctx.theme.font_sans_semibold)
                    .color(c.on_surface),
                Space::new().width(Length::Fill),
                vector_icon(
                    if ctx.state.profiles_expanded {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    },
                    14.0,
                    c.on_surface_variant,
                ),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([8.0, 12.0])
        .style(move |_, status| {
            let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hov {
                    c.surface_container_highest
                } else {
                    c.surface_container_high
                })),
                text_color: c.on_surface,
                border: Border {
                    radius: 14.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(QsMessage::ToggleProfilesAccordion);

        body = body.push(Space::new().height(2.0)).push(acc_btn);

        if ctx.state.profiles_expanded {
            for card in &audio.cards {
                let mut card_col = column![
                    text(card.description.as_str())
                        .size(11.0)
                        .font(ctx.theme.font_sans_semibold)
                        .color(c.on_surface_variant),
                ]
                .spacing(3)
                .width(Length::Fill);

                for prof in &card.profiles {
                    let active = prof.name == card.active_profile;
                    let fg = if active {
                        c.on_primary_container
                    } else if prof.available {
                        c.on_surface
                    } else {
                        with_alpha(c.on_surface_variant, 0.5)
                    };
                    let bg = if active {
                        c.primary_container
                    } else {
                        c.surface_container_high
                    };
                    card_col = card_col.push(
                        button(
                            row![
                                text(prof.description.as_str())
                                    .size(11.0)
                                    .color(fg)
                                    .wrapping(text::Wrapping::Glyph)
                                    .ellipsize(iced::advanced::text::Ellipsize::End(
                                        iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                                    ))
                                    .width(Length::Fill),
                                text(format!("{}out/{}in", prof.sinks, prof.sources))
                                    .size(9.5)
                                    .font(ctx.theme.font_mono)
                                    .color(with_alpha(fg, 0.72)),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([6.0, 10.0])
                        .style(move |_, status| {
                            let hov =
                                matches!(status, button::Status::Hovered | button::Status::Pressed);
                            button::Style {
                                background: Some(Background::Color(if hov && !active {
                                    c.surface_container_highest
                                } else {
                                    bg
                                })),
                                text_color: fg,
                                border: Border {
                                    radius: 10.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        })
                        .on_press(QsMessage::SetCardProfile {
                            card: card.name.clone(),
                            profile: prof.name.clone(),
                        }),
                    );
                }
                body = body.push(card_col);
            }
        }
    }

    column![
        subpage_header("Sound & Mixer", ctx.theme, Vec::new()),
        container(scrollable(body).height(Length::Shrink)).max_height(460.0),
    ]
    .spacing(10)
    .width(Length::Fill)
    .into()
}

// ───────────────────── Night Light Subpage ─────────────────────

fn view_nightlight<'a>(ctx: &QsContext<'a, '_>) -> Element<'a, QsMessage> {
    let c = ctx.theme.colors;
    let enabled = ctx.cfg.night_light.enabled;
    let temp = ctx.cfg.night_light.temperature_k.clamp(2000, 6500);

    let trailing = vec![
        m3_switch(None, enabled, ctx.theme, |_| QsMessage::ToggleNightLight).into(),
    ];

    let presets: [(&str, u32); 5] = [
        ("Candle", 2700),
        ("Warm", 3400),
        ("Evening", 4000),
        ("Neutral", 5000),
        ("Daylight", 6500),
    ];

    let mut preset_row = row![].spacing(6).width(Length::Fill);
    for (name, k) in presets {
        let active = temp.abs_diff(k) <= 100;
        preset_row = preset_row.push(
            button(
                column![
                    text(name)
                        .size(10.5)
                        .font(ctx.theme.font_sans_semibold),
                    text(format!("{k}K"))
                        .size(9.5)
                        .font(ctx.theme.font_mono),
                ]
                .align_x(Alignment::Center)
                .spacing(1),
            )
            .width(Length::Fill)
            .padding([7.0, 4.0])
            .style(move |_, status| {
                let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if active {
                        c.primary
                    } else if hov {
                        c.surface_container_highest
                    } else {
                        c.surface_container_high
                    })),
                    text_color: if active { c.on_primary } else { c.on_surface },
                    border: Border {
                        radius: 12.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(QsMessage::SetNightLightTemp(k)),
        );
    }

    column![
        subpage_header("Night Light", ctx.theme, trailing),
        row![
            text("Color temperature")
                .size(12.0)
                .font(ctx.theme.font_sans_medium)
                .color(c.on_surface_variant),
            Space::new().width(Length::Fill),
            text(format!("{temp}K"))
                .size(12.0)
                .font(ctx.theme.font_mono)
                .color(c.primary),
        ],
        a17_slider(
            IconName::NightLight,
            temp as f32,
            2000.0..=6500.0,
            !enabled,
            ctx.theme,
            |v| QsMessage::SetNightLightTemp((v / 50.0).round() as u32 * 50),
        ),
        preset_row,
    ]
    .spacing(10)
    .width(Length::Fill)
    .into()
}

// ───────────────────── Edit Tiles Subpage ─────────────────────

fn view_edit_tiles<'a>(ctx: &QsContext<'a, '_>) -> Element<'a, QsMessage> {
    let c = ctx.theme.colors;
    let st = ctx.state;

    let mut trailing: Vec<Element<'_, QsMessage>> = Vec::new();
    if st.can_undo() {
        trailing.push(header_circle(IconName::Undo, ctx.theme, QsMessage::EditUndo));
    }
    if let Some(sel) = &st.edit_selected
        && st.edit_tiles.len() > 1
    {
        trailing.push(
            button(
                container(text("Remove").size(11.0).font(ctx.theme.font_sans_semibold))
                    .height(Length::Fill)
                    .center_y(Length::Fill),
            )
            .height(Length::Fixed(30.0))
            .padding([0.0, 12.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hov {
                            c.error
                        } else {
                            c.primary_container
                        })),
                        text_color: if hov {
                            c.on_error()
                        } else {
                            c.on_primary_container
                        },
                        border: Border {
                            radius: 15.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .on_press(QsMessage::EditRemove(sel.clone()))
                .into(),
        );
    }

    // Active 4-column tile grid inside primary-tinted container
    let mut rows_of: Vec<Vec<(&str, u8)>> = Vec::new();
    let mut cur_row: Vec<(&str, u8)> = Vec::new();
    let mut cur_cols = 0u8;
    for id in &st.edit_tiles {
        let sp = st.edit_spans.get(id).copied().unwrap_or(2).min(2).max(1);
        if cur_cols + sp > 4 {
            rows_of.push(cur_row);
            cur_row = Vec::new();
            cur_cols = 0;
        }
        cur_row.push((id.as_str(), sp));
        cur_cols += sp;
    }
    if !cur_row.is_empty() {
        rows_of.push(cur_row);
    }

    let mut grid_col = column![].spacing(8).width(Length::Fill);
    for r_items in rows_of {
        let mut r = row![].spacing(8).width(Length::Fill);
        let mut used = 0u8;
        for (id, span) in r_items {
            used += span;
            let meta = tile_meta(id).unwrap();
            let selected = st.edit_selected.as_deref() == Some(id);
            let fg = if selected {
                c.on_primary_container
            } else {
                c.on_surface
            };
            let inner: Element<'_, QsMessage> = if span <= 1 {
                container(vector_icon(meta.icon, 18.0, fg))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
            } else {
                container(
                    row![
                        vector_icon(meta.icon, 17.0, fg),
                        text(meta.label)
                            .size(11.5)
                            .font(ctx.theme.font_sans_semibold)
                            .color(fg)
                            .width(Length::Fill)
                            .wrapping(text::Wrapping::Glyph)
                            .ellipsize(iced::advanced::text::Ellipsize::End(
                                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                            )),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_y(Length::Fill)
                .into()
            };

            let tile_btn = button(inner)
                .width(Length::Fill)
                .height(Length::Fixed(54.0))
                .padding([0.0, 12.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if selected {
                            c.primary_container
                        } else if hov {
                            c.surface_container_highest
                        } else {
                            c.surface_container_high
                        })),
                        text_color: fg,
                        border: Border {
                            color: if selected { c.primary } else { Color::TRANSPARENT },
                            width: if selected { 2.0 } else { 0.0 },
                            radius: 18.0.into(),
                        },
                        ..Default::default()
                    }
                })
                .on_press(QsMessage::EditSelect(id.to_string()));

            r = r.push(container(tile_btn).width(Length::FillPortion(span as u16)));
        }
        if used < 4 {
            r = r.push(Space::new().width(Length::FillPortion((4 - used) as u16)));
        }
        grid_col = grid_col.push(r);
    }

    let active_box = container(grid_col)
        .width(Length::Fill)
        .padding(10.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(c.primary, 0.08))),
            border: Border {
                color: with_alpha(c.primary, 0.35),
                width: 1.0,
                radius: 24.0.into(),
            },
            ..Default::default()
        });

    let mut root_col = column![
        subpage_header("Edit Tiles", ctx.theme, trailing),
        active_box,
    ]
    .spacing(10)
    .width(Length::Fill);

    // Selected tile controls: Move left/right + Toggle 1×1 <-> 2×1
    if let Some(sel) = &st.edit_selected {
        let cur_span = st.edit_spans.get(sel).copied().unwrap_or(2);
        let pos = st.edit_tiles.iter().position(|x| x == sel).unwrap_or(0);
        let can_left = pos > 0;
        let can_right = pos + 1 < st.edit_tiles.len();

        let ctrl_btn = |label: &'static str, enabled: bool, msg: QsMessage| {
            let b = button(text(label).size(11.0).font(ctx.theme.font_sans_semibold))
                .padding([6.0, 12.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if !enabled {
                            with_alpha(c.surface_container_high, 0.45)
                        } else if hov {
                            c.surface_container_highest
                        } else {
                            c.surface_container_high
                        })),
                        text_color: if enabled {
                            c.on_surface
                        } else {
                            with_alpha(c.on_surface_variant, 0.45)
                        },
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                });
            if enabled { b.on_press(msg) } else { b }
        };

        root_col = root_col.push(
            row![
                ctrl_btn(
                    "← Move",
                    can_left,
                    QsMessage::EditMove {
                        id: sel.clone(),
                        delta: -1
                    }
                ),
                ctrl_btn(
                    "Move →",
                    can_right,
                    QsMessage::EditMove {
                        id: sel.clone(),
                        delta: 1
                    }
                ),
                Space::new().width(Length::Fill),
                ctrl_btn(
                    if cur_span <= 1 {
                        "Expand 2×1"
                    } else {
                        "Compact 1×1"
                    },
                    true,
                    QsMessage::EditToggleSpan(sel.clone()),
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    // Available Tiles tray (grouped)
    let available: Vec<&str> = ALL_TILE_IDS
        .iter()
        .copied()
        .filter(|id| {
            (*id != "ppd" || ctx.power.available) && !st.edit_tiles.iter().any(|x| x == id)
        })
        .collect();

    if !available.is_empty() {
        let mut tray_col = column![
            text("Available Tiles")
                .size(11.0)
                .font(ctx.theme.font_sans_semibold)
                .color(c.on_surface_variant),
        ]
        .spacing(6)
        .width(Length::Fill);

        for group_name in ["Connectivity", "Sound & Media", "System & Power"] {
            let items: Vec<&str> = available
                .iter()
                .copied()
                .filter(|id| tile_meta(id).is_some_and(|m| m.group == group_name))
                .collect();
            if items.is_empty() {
                continue;
            }
            tray_col = tray_col.push(
                text(group_name)
                    .size(10.0)
                    .font(ctx.theme.font_sans_medium)
                    .color(with_alpha(c.on_surface_variant, 0.8)),
            );
            for chunk in items.chunks(2) {
                let mut r = row![].spacing(6).width(Length::Fill);
                for &id in chunk {
                    let meta = tile_meta(id).unwrap();
                    r = r.push(
                        button(
                            row![
                                vector_icon(meta.icon, 15.0, c.on_surface),
                                text(meta.label)
                                    .size(11.5)
                                    .font(ctx.theme.font_sans_medium)
                                    .color(c.on_surface)
                                    .width(Length::Fill),
                                vector_icon(IconName::Plus, 13.0, c.primary),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([8.0, 10.0])
                        .style(move |_, status| {
                            let hov =
                                matches!(status, button::Status::Hovered | button::Status::Pressed);
                            button::Style {
                                background: Some(Background::Color(if hov {
                                    c.surface_container_highest
                                } else {
                                    c.surface_container_high
                                })),
                                text_color: c.on_surface,
                                border: Border {
                                    radius: 14.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        })
                        .on_press(QsMessage::EditAdd(id.to_string())),
                    );
                }
                if chunk.len() == 1 {
                    r = r.push(Space::new().width(Length::Fill));
                }
                tray_col = tray_col.push(r);
            }
        }

        root_col = root_col.push(tray_col);
    }

    root_col.into()
}
