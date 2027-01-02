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

    let mut themes = Vec::new();
    if !active_theme.is_empty() {
        themes.push(active_theme.to_string());
    }
    for fallback in ["Adwaita", "Papirus", "breeze", "Pop", "hicolor"] {
        if !themes.iter().any(|t| t.eq_ignore_ascii_case(fallback)) {
            themes.push(fallback.to_string());
        }
    }

    let bases = expd_core::system_theme::icon_theme_search_dirs();
    let size_dirs = [
        "scalable/apps",
        "apps/scalable",
        "64x64/apps",
        "48x48/apps",
        "128x128/apps",
        "256x256/apps",
        "512x512/apps",
        "1024x1024/apps",
        "192x192/apps",
        "96x96/apps",
        "72x72/apps",
        "32x32/apps",
        "36x36/apps",
        "24x24/apps",
        "22x22/apps",
        "16x16/apps",
        "apps/64",
        "apps/48",
        "apps/128",
        "apps/256",
        "apps/512",
        "apps/32",
        "apps/64x64",
        "apps/48x48",
        "apps/32x32",
        "scalable/categories",
        "scalable/status",
        "symbolic/apps",
    ];
    let exts = ["svg", "png", "webp", "xpm", "ico"];

    for name in &names {
        for theme in &themes {
            for base in &bases {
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
        // Loose icons directly inside icon roots or pixmaps dirs
        for base in &bases {
            for ext in &exts {
                let cand = base.join(format!("{name}.{ext}"));
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
        let mut pixmap_dirs = vec![PathBuf::from("/usr/share/pixmaps")];
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            pixmap_dirs.push(PathBuf::from(xdg).join("pixmaps"));
        } else if let Some(home) = std::env::var_os("HOME") {
            pixmap_dirs.push(PathBuf::from(home).join(".local/share/pixmaps"));
        }
        for pixmaps in &pixmap_dirs {
            for ext in &exts {
                let cand = pixmaps.join(format!("{name}.{ext}"));
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}
