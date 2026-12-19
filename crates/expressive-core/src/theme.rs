use crate::config::ShellConfig;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::sync::watch;

/// RGB color normalized to `[0.0, 1.0]` for Cairo 2D painting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Rgb {
    pub fn from_hex(hex: &str, fallback: (u8, u8, u8)) -> Self {
        let h = hex.trim().trim_start_matches('#');
        if h.len() == 6
            && let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&h[0..2], 16),
                u8::from_str_radix(&h[2..4], 16),
                u8::from_str_radix(&h[4..6], 16),
            )
        {
            return Self {
                r: r as f64 / 255.0,
                g: g as f64 / 255.0,
                b: b as f64 / 255.0,
            };
        }
        Self {
            r: fallback.0 as f64 / 255.0,
            g: fallback.1 as f64 / 255.0,
            b: fallback.2 as f64 / 255.0,
        }
    }

    pub fn css_rgba(&self, alpha: f64) -> String {
        format!(
            "rgba({}, {}, {}, {:.3})",
            (self.r * 255.0).round() as u8,
            (self.g * 255.0).round() as u8,
            (self.b * 255.0).round() as u8,
            alpha.clamp(0.0, 1.0)
        )
    }
}

/// Material 3 Expressive color palette loaded from `~/.config/expressive-shell/colors.json`.
#[derive(Debug, Clone)]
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
    pub primary_rgb: Rgb,
    pub on_primary_rgb: Rgb,
    pub surface_rgb: Rgb,
    pub surface_high_rgb: Rgb,
    pub on_surface_rgb: Rgb,
    pub outline_variant_rgb: Rgb,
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

        let primary = get("primary", "#80d5c4");
        let on_primary = get("on_primary", "#00372f");
        let primary_container = get("primary_container", "#005045");
        let on_primary_container = get("on_primary_container", "#9cf2e0");
        let secondary = get("secondary", "#b1ccc4");
        let secondary_container = get("secondary_container", "#334b45");
        let on_secondary_container = get("on_secondary_container", "#cde8e0");
        let tertiary = get("tertiary", "#a9cbe3");
        let surface = get("surface", "#0e1513");
        let surface_container_low = get("surface_container_low", "#161d1b");
        let surface_container = get("surface_container", "#1a211f");
        let surface_container_high = get("surface_container_high", "#252b2a");
        let surface_container_highest = get("surface_container_highest", "#303634");
        let on_surface = get("on_surface", "#dee4e1");
        let on_surface_variant = get("on_surface_variant", "#bec9c5");
        let outline = get("outline", "#89938f");
        let outline_variant = get("outline_variant", "#3f4946");
        let error = get("error", "#ffb4ab");

        let primary_rgb = Rgb::from_hex(&primary, (128, 213, 196));
        let on_primary_rgb = Rgb::from_hex(&on_primary, (0, 55, 47));
        let surface_rgb = Rgb::from_hex(&surface, (14, 21, 19));
        let surface_high_rgb = Rgb::from_hex(&surface_container_high, (37, 43, 42));
        let on_surface_rgb = Rgb::from_hex(&on_surface, (222, 228, 225));
        let outline_variant_rgb = Rgb::from_hex(&outline_variant, (63, 73, 70));

        Self {
            dark_mode,
            primary,
            on_primary,
            primary_container,
            on_primary_container,
            secondary,
            secondary_container,
            on_secondary_container,
            tertiary,
            surface,
            surface_container_low,
            surface_container,
            surface_container_high,
            surface_container_highest,
            on_surface,
            on_surface_variant,
            outline,
            outline_variant,
            error,
            primary_rgb,
            on_primary_rgb,
            surface_rgb,
            surface_high_rgb,
            on_surface_rgb,
            outline_variant_rgb,
        }
    }

    /// Generate GTK4 CSS `@define-color` definitions matching `theme/Theme.qml`.
    pub fn to_gtk_css_vars(&self) -> String {
        let sc_rgb = Rgb::from_hex(&self.surface_container, (26, 33, 31));
        let glass_surface = sc_rgb.css_rgba(if self.dark_mode { 0.62 } else { 0.74 });
        let glass_surface_soft = self
            .surface_high_rgb
            .css_rgba(if self.dark_mode { 0.42 } else { 0.56 });
        let glass_surface_high = self
            .surface_high_rgb
            .css_rgba(if self.dark_mode { 0.74 } else { 0.82 });
        let glass_border = self
            .outline_variant_rgb
            .css_rgba(if self.dark_mode { 0.50 } else { 0.42 });
        let topbar_top = self
            .surface_rgb
            .css_rgba(if self.dark_mode { 0.78 } else { 0.80 });
        let topbar_mid = self
            .surface_rgb
            .css_rgba(if self.dark_mode { 0.36 } else { 0.32 });
        let primary_soft = self.primary_rgb.css_rgba(0.35);
        let fg_border = self.on_surface_rgb.css_rgba(0.28);

        format!(
            r#"@define-color primary {primary};
@define-color on_primary {on_primary};
@define-color primary_container {primary_container};
@define-color on_primary_container {on_primary_container};
@define-color secondary {secondary};
@define-color secondary_container {secondary_container};
@define-color on_secondary_container {on_secondary_container};
@define-color tertiary {tertiary};
@define-color surface {surface};
@define-color surface_container_low {surface_container_low};
@define-color surface_container {surface_container};
@define-color surface_container_high {surface_container_high};
@define-color surface_container_highest {surface_container_highest};
@define-color on_surface {on_surface};
@define-color on_surface_variant {on_surface_variant};
@define-color outline {outline};
@define-color outline_variant {outline_variant};
@define-color error {error};
@define-color glass_surface {glass_surface};
@define-color glass_surface_soft {glass_surface_soft};
@define-color glass_surface_high {glass_surface_high};
@define-color glass_border {glass_border};
@define-color topbar_top {topbar_top};
@define-color topbar_mid {topbar_mid};
@define-color primary_soft {primary_soft};
@define-color fg_border {fg_border};
"#,
            primary = self.primary,
            on_primary = self.on_primary,
            primary_container = self.primary_container,
            on_primary_container = self.on_primary_container,
            secondary = self.secondary,
            secondary_container = self.secondary_container,
            on_secondary_container = self.on_secondary_container,
            tertiary = self.tertiary,
            surface = self.surface,
            surface_container_low = self.surface_container_low,
            surface_container = self.surface_container,
            surface_container_high = self.surface_container_high,
            surface_container_highest = self.surface_container_highest,
            on_surface = self.on_surface,
            on_surface_variant = self.on_surface_variant,
            outline = self.outline,
            outline_variant = self.outline_variant,
            error = self.error,
        )
    }
}

/// Watches `~/.config/expressive-shell/colors.json` via `inotify` and broadcasts updated palettes.
pub fn spawn_palette_watcher(dark_mode: bool) -> watch::Receiver<Palette> {
    let initial = Palette::load(dark_mode);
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
                    // Brief debounce so atomic writes finish, then drain burst events
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    while ev_rx.try_recv().is_ok() {}
                    let raw = std::fs::read(&colors_path).ok();
                    if raw != last_raw {
                        last_raw = raw;
                        let next = Palette::load(dark_mode);
                        let _ = tx.send(next);
                    }
                }
            }
        })
        .ok();

    rx
}
