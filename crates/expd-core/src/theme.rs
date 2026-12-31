use crate::config::ShellConfig;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::watch;

/// Material 3 Expressive color palette loaded from `~/.config/expd/colors.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub dark_mode: bool,
    pub primary: String,
    pub on_primary: String,
    pub primary_container: String,
    pub on_primary_container: String,
    pub secondary: String,
    pub secondary_container: String,
    pub on_secondary_container: String,
    pub tertiary: String,
    pub surface: String,
    pub surface_container_low: String,
    pub surface_container: String,
    pub surface_container_high: String,
    pub surface_container_highest: String,
    pub on_surface: String,
    pub on_surface_variant: String,
    pub outline: String,
    pub outline_variant: String,
    pub error: String,
}

impl Palette {
    pub fn load(dark_mode: bool) -> Self {
        let path = ShellConfig::colors_path();
        let map = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| {
                let key = if dark_mode { "dark" } else { "light" };
                v.get(key).and_then(|m| m.as_object()).map(|obj| {
                    obj.iter()
                        .filter_map(|(k, val)| val.as_str().map(|s| (k.clone(), s.to_string())))
                        .collect::<HashMap<String, String>>()
                })
            })
            .unwrap_or_default();

        let get = |k: &str, fb: &str| map.get(k).cloned().unwrap_or_else(|| fb.to_string());

        Self {
            dark_mode,
            primary: get("primary", "#80d5c4"),
            on_primary: get("on_primary", "#00372f"),
            primary_container: get("primary_container", "#005045"),
            on_primary_container: get("on_primary_container", "#9cf2e0"),
            secondary: get("secondary", "#b1ccc4"),
            secondary_container: get("secondary_container", "#334b45"),
            on_secondary_container: get("on_secondary_container", "#cde8e0"),
            tertiary: get("tertiary", "#a9cbe3"),
            surface: get("surface", "#0e1513"),
            surface_container_low: get("surface_container_low", "#161d1b"),
            surface_container: get("surface_container", "#1a211f"),
            surface_container_high: get("surface_container_high", "#252b2a"),
            surface_container_highest: get("surface_container_highest", "#303634"),
            on_surface: get("on_surface", "#dee4e1"),
            on_surface_variant: get("on_surface_variant", "#bec9c5"),
            outline: get("outline", "#89938f"),
            outline_variant: get("outline_variant", "#3f4946"),
            error: get("error", "#ffb4ab"),
        }
    }
}

/// Watches `~/.config/expd/colors.json` via `inotify` and broadcasts updated palettes,
/// reading live `dark_mode` from `dark_mode_flag` instead of freezing boot-time mode.
pub fn spawn_palette_watcher(dark_mode_flag: Arc<AtomicBool>) -> watch::Receiver<Arc<Palette>> {
    let initial = Arc::new(Palette::load(dark_mode_flag.load(Ordering::Relaxed)));
    let (tx, rx) = watch::channel(initial);
    let colors_path = ShellConfig::colors_path();
    let watch_dir: PathBuf = colors_path
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(ShellConfig::config_dir);

    std::thread::Builder::new()
        .name("palette-watch".into())
        .spawn(move || {
            let (ev_tx, ev_rx) = std::sync::mpsc::channel::<notify::Result<Event>>();
            let Ok(mut watcher) = RecommendedWatcher::new(ev_tx, notify::Config::default()) else {
                tracing::warn!("Could not initialize inotify watcher for colors.json");
                return;
            };
            if let Err(err) = watcher.watch(&watch_dir, RecursiveMode::NonRecursive) {
                tracing::warn!("Could not watch {}: {err}", watch_dir.display());
                return;
            }
            let mut last_raw = std::fs::read(&colors_path).ok();
            while let Ok(res) = ev_rx.recv() {
                let Ok(event) = res else { continue };
                let is_write = matches!(
                    event.kind,
                    notify::EventKind::Create(_) | notify::EventKind::Modify(_)
                );
                if !is_write {
                    continue;
                }
                let touches_colors = event
                    .paths
                    .iter()
                    .any(|p| p.file_name().is_some_and(|n| n == "colors.json"));
                if touches_colors {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    while ev_rx.try_recv().is_ok() {}
                    let raw = std::fs::read(&colors_path).ok();
                    if raw != last_raw {
                        last_raw = raw;
                        let is_dark = dark_mode_flag.load(Ordering::Relaxed);
                        let next = Arc::new(Palette::load(is_dark));
                        let _ = tx.send(next);
                    }
                }
            }
        })
        .ok();

    rx
}
