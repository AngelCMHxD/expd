use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct DesktopApp {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub exec: String,
    pub comment: String,
    pub generic_name: String,
    pub categories: Vec<String>,
    pub startup_wm_class: String,
    pub no_display: bool,
}

/// Fast in-memory XDG `.desktop` catalog + icon/name resolver matching `services/Umbriel.qml`.
#[derive(Debug, Default)]
pub struct AppCatalog {
    pub apps: Vec<DesktopApp>,
    by_id: HashMap<String, usize>,
    by_wm_class: HashMap<String, usize>,
    by_name: HashMap<String, usize>,
}

impl AppCatalog {
    pub fn scan() -> Self {
        let mut dirs_to_scan = Vec::new();
        if let Some(data_home) = dirs::data_dir() {
            dirs_to_scan.push(data_home.join("applications"));
            dirs_to_scan.push(data_home.join("flatpak/exports/share/applications"));
        }
        dirs_to_scan.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
        dirs_to_scan.push(PathBuf::from("/usr/local/share/applications"));
        dirs_to_scan.push(PathBuf::from("/usr/share/applications"));

        let mut catalog = Self::default();
        for dir in dirs_to_scan {
            scan_dir(&dir, &mut catalog);
        }
        catalog
    }

    pub fn lookup(&self, app_id: &str) -> Option<&DesktopApp> {
        let raw = app_id.trim();
        if raw.is_empty() {
            return None;
        }
        let low = raw.to_lowercase();
        let stripped = low.strip_suffix(".desktop").unwrap_or(&low);

        if let Some(&idx) = self.by_id.get(stripped) {
            return self.apps.get(idx);
        }
        if let Some(&idx) = self.by_wm_class.get(stripped) {
            return self.apps.get(idx);
        }
        if let Some(&idx) = self.by_name.get(stripped) {
            return self.apps.get(idx);
        }
        // Last dot-segment fallback (e.g. `com.discord.libdiscord` -> `libdiscord`, `dev.zed.Zed` -> `zed`)
        if let Some(last) = stripped.rsplit('.').next() {
            if let Some(&idx) = self.by_id.get(last) {
                return self.apps.get(idx);
            }
            if let Some(&idx) = self.by_wm_class.get(last) {
                return self.apps.get(idx);
            }
            if let Some(&idx) = self.by_name.get(last) {
                return self.apps.get(idx);
            }
        }
        None
    }

    /// Resolve a FreeDesktop icon name or absolute file path for an Umbriel `app_id`,
    /// preserving the exact overrides from `services/Umbriel.qml`.
    pub fn icon_for_app_id(&self, app_id: &str) -> Option<String> {
        let raw = app_id.trim();
        if raw.is_empty() {
            return None;
        }
        let low = raw.to_lowercase();

        // Exact overrides from `services/Umbriel.qml`
        let override_icon = match low.as_str() {
            "com.discord.libdiscord" | "discord" => Some("discord"),
            "com.mitchellh.ghostty" => Some("com.mitchellh.ghostty"),
            "helium" => Some("helium-browser"),
            "dev.zed.zed" => Some("zed"),
            "md.obsidian.obsidian" => Some("obsidian"),
            "spotify" => Some("spotify-launcher"),
            "slick" => Some("slack"),
            "reaper" => Some("cockos-reaper"),
            "sunbird" => Some("thunderbird"),
            _ => None,
        };
        if let Some(ov) = override_icon {
            return Some(ov.to_string());
        }

        if let Some(app) = self.lookup(raw)
            && !app.icon.is_empty()
        {
            return Some(app.icon.clone());
        }

        // Direct fallback candidates
        if let Some(last) = low.rsplit('.').next()
            && !last.is_empty()
        {
            return Some(last.to_string());
        }
        Some(low)
    }

    pub fn display_name_for_app_id(&self, app_id: &str) -> String {
        let raw = app_id.trim();
        if raw.is_empty() {
            return String::new();
        }
        if let Some(app) = self.lookup(raw)
            && !app.name.is_empty()
        {
            return app.name.clone();
        }
        raw.rsplit('.').next().unwrap_or(raw).to_string()
    }
}

pub fn initial_for_name(name: &str) -> String {
    let clean = name.trim().trim_start_matches(|c: char| {
        c.is_whitespace() || matches!(c, '"' | '\'' | '(' | '[' | '.' | '_' | '-')
    });
    clean
        .chars()
        .next()
        .or_else(|| name.trim().chars().next())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string())
}

fn scan_dir(dir: &Path, catalog: &mut AppCatalog) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let id_low = stem.to_lowercase();
        if catalog.by_id.contains_key(&id_low) {
            continue;
        }
        if let Some(app) = parse_desktop_file(&path, stem) {
            let idx = catalog.apps.len();
            catalog.by_id.insert(id_low, idx);
            if !app.startup_wm_class.is_empty() {
                catalog
                    .by_wm_class
                    .entry(app.startup_wm_class.to_lowercase())
                    .or_insert(idx);
            }
            if !app.name.is_empty() {
                catalog
                    .by_name
                    .entry(app.name.to_lowercase())
                    .or_insert(idx);
            }
            catalog.apps.push(app);
        }
    }
}

fn parse_desktop_file(path: &Path, id: &str) -> Option<DesktopApp> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut name = String::new();
    let mut icon = String::new();
    let mut exec = String::new();
    let mut comment = String::new();
    let mut generic_name = String::new();
    let mut categories = Vec::new();
    let mut startup_wm_class = String::new();
    let mut no_display = false;
    let mut entry_type = String::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_entry = trimmed == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        match k {
            "Type" => entry_type = v.to_string(),
            "Name" if name.is_empty() => name = v.to_string(),
            "Icon" if icon.is_empty() => icon = v.to_string(),
            "Exec" if exec.is_empty() => exec = v.to_string(),
            "Comment" if comment.is_empty() => comment = v.to_string(),
            "GenericName" if generic_name.is_empty() => generic_name = v.to_string(),
            "StartupWMClass" if startup_wm_class.is_empty() => startup_wm_class = v.to_string(),
            "Categories" if categories.is_empty() => {
                categories = v
                    .split(';')
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .collect();
            }
            "NoDisplay" | "Hidden" if v.eq_ignore_ascii_case("true") => no_display = true,
            _ => {}
        }
    }

    if entry_type != "Application" || name.is_empty() {
        return None;
    }

    Some(DesktopApp {
        id: id.to_string(),
        name,
        icon,
        exec,
        comment,
        generic_name,
        categories,
        startup_wm_class,
        no_display,
    })
}
