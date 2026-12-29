pub mod audio;
pub mod audio_viz;
pub mod backlight;
pub mod bangs;
pub mod bluetooth;
pub mod calendar;
pub mod clipboard;
pub mod compositor;
pub mod compositor_config;
pub mod config;
pub mod cursor_catalog;
pub mod deps;
pub mod desktop;
pub mod emoji;
pub mod file_search;
pub mod idle;
pub mod labwc_config;
pub mod lock;
pub mod logind;
pub mod mpris;
pub mod network;
pub mod nightlight;
pub mod notifications;
pub mod outputs;
pub mod palette_gen;
pub mod pipewire_bridge;
pub mod plugins;
pub mod plugins_registry;
pub mod polkit;
pub mod power_profiles;
pub mod screencopy;
pub mod session_lock;
pub mod sounds;
pub mod sounds_evdev;
pub mod sysmon;
pub mod system_theme;
pub mod templates;
pub mod theme;
pub mod tray;
pub mod umbriel;
pub mod updater;
pub mod upower;
pub mod wallpaper;
pub mod wlroots;

/// Read live PSS and RSS (in MiB) for the current process from `/proc/self/smaps_rollup`.
pub fn read_self_memory_mib() -> (f64, f64) {
    let Ok(content) = std::fs::read_to_string("/proc/self/smaps_rollup") else {
        return (0.0, 0.0);
    };
    let mut pss_kb = 0.0f64;
    let mut rss_kb = 0.0f64;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("Pss:") {
            pss_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0);
        } else if let Some(rest) = line.strip_prefix("Rss:") {
            rss_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0);
        }
    }
    (pss_kb / 1024.0, rss_kb / 1024.0)
}
