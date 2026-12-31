//! Pure-Rust Freedesktop XDG application icon resolver & bounded LRU cache
//! (replaces `host/ImageProvider.cpp` without `QIcon::fromTheme`).

use iced::widget::{image, svg};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

const MAX_CACHE_ENTRIES: usize = 256;

#[derive(Debug, Clone)]
pub enum ResolvedIcon {
    Svg(svg::Handle),
    Raster(image::Handle),
    Missing,
}

pub struct AppIconCache {
    theme_name: String,
    entries: HashMap<String, ResolvedIcon>,
    order: VecDeque<String>,
}

impl Default for AppIconCache {
    fn default() -> Self {
        Self::new(String::new())
    }
}

impl AppIconCache {
    pub fn new(theme_name: String) -> Self {
        Self {
            theme_name,
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn set_theme(&mut self, theme_name: String) {
        if self.theme_name != theme_name {
            self.theme_name = theme_name;
            self.entries.clear();
            self.order.clear();
        }
    }

    /// Resolve an icon name or absolute path using the XDG fallback chain:
    /// `icon_key -> lowercase -> preferences-system -> applications-system`.
    pub fn resolve(&mut self, icon_key: &str) -> ResolvedIcon {
        let trimmed = icon_key.trim();
        if trimmed.is_empty() {
            return ResolvedIcon::Missing;
        }
        if let Some(hit) = self.entries.get(trimmed) {
            return hit.clone();
        }

        let resolved = resolve_icon_path(trimmed, &self.theme_name)
            .and_then(|p| load_icon_handle(&p))
            .unwrap_or(ResolvedIcon::Missing);

        if self.entries.len() >= MAX_CACHE_ENTRIES
            && let Some(oldest) = self.order.pop_front()
        {
            self.entries.remove(&oldest);
        }
        self.order.push_back(trimmed.to_string());
        self.entries.insert(trimmed.to_string(), resolved.clone());
        resolved
    }
}

fn load_icon_handle(path: &Path) -> Option<ResolvedIcon> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "svg" || ext == "svgz" {
        Some(ResolvedIcon::Svg(svg::Handle::from_path(path)))
    } else if matches!(ext.as_str(), "png" | "webp" | "jpg" | "jpeg" | "ico") {
        Some(ResolvedIcon::Raster(image::Handle::from_path(path)))
    } else {
        None
    }
}

fn resolve_icon_path(icon_key: &str, active_theme: &str) -> Option<PathBuf> {
    let direct = Path::new(icon_key);
    if direct.is_absolute() && direct.is_file() {
        return Some(direct.to_path_buf());
    }

    let lower = icon_key.to_ascii_lowercase();
    let mut names = vec![icon_key.to_string()];
    if lower != icon_key {
        names.push(lower);
    }
    names.push("preferences-system".to_string());
    names.push("applications-system".to_string());

    let mut themes = Vec::new();
    if !active_theme.is_empty() {
        themes.push(active_theme.to_string());
    }
    themes.push("Adwaita".to_string());
    themes.push("Papirus".to_string());
    themes.push("breeze".to_string());
    themes.push("hicolor".to_string());

    let bases = expd_core::system_theme::icon_theme_search_dirs();
    let size_dirs = [
        "scalable/apps",
        "scalable/categories",
        "scalable/status",
        "64x64/apps",
        "48x48/apps",
        "32x32/apps",
        "128x128/apps",
        "256x256/apps",
        "symbolic/apps",
    ];
    let exts = ["svg", "png", "webp"];

    for name in &names {
        for base in &bases {
            for theme in &themes {
                let theme_root = base.join(theme);
                if !theme_root.is_dir() {
                    continue;
                }
                for sub in &size_dirs {
                    let dir = theme_root.join(sub);
                    for ext in &exts {
                        let cand = dir.join(format!("{name}.{ext}"));
                        if cand.is_file() {
                            return Some(cand);
                        }
                    }
                }
            }
        }
        // Fallback: `/usr/share/pixmaps`
        let pixmaps = Path::new("/usr/share/pixmaps");
        for ext in &exts {
            let cand = pixmaps.join(format!("{name}.{ext}"));
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}
