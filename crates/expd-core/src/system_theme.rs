use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use tracing::{info, warn};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Validate a cursor theme identifier before persisting or writing to INI / environment.d.
/// Empty string `""` is allowed and means "System default".
pub fn is_valid_cursor_theme_name(theme: &str) -> bool {
    let t = theme.trim();
    if t.is_empty() {
        return true;
    }
    if t.len() > 128 || t == "." || t == ".." || t.contains("..") {
        return false;
    }
    !t.chars().any(|c| {
        c.is_control() || matches!(c, '\r' | '\n' | '=' | '/' | '\\' | '\'' | '"')
    })
}

fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"))
}

fn has_bin(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|p| p.join(name).is_file()))
        .unwrap_or(false)
}

fn atomic_write(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let pid = std::process::id();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let tmp = path.with_file_name(format!(".{fname}.{pid}.{seq}.tmp"));
    let res = std::fs::write(&tmp, content.as_bytes()).and_then(|()| std::fs::rename(&tmp, path));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

fn remove_ini_key(path: &Path, section: &str, key_to_remove: &str, delete_if_empty: bool) {
    let Ok(original) = std::fs::read_to_string(path) else {
        return;
    };
    let mut out: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut removed = false;
    let mut remaining_kv_count = 0usize;

    for line in original.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let sec_name = trimmed[1..trimmed.len() - 1].trim();
            in_section = sec_name == section;
            out.push(line.to_string());
            continue;
        }
        if in_section
            && !trimmed.starts_with('#')
            && !trimmed.starts_with(';')
            && let Some((raw_k, _)) = line.split_once('=')
        {
            if raw_k.trim() == key_to_remove {
                removed = true;
                continue;
            }
            remaining_kv_count += 1;
        } else if !trimmed.is_empty() && !trimmed.starts_with('#') && !trimmed.starts_with(';') {
            remaining_kv_count += 1;
        }
        out.push(line.to_string());
    }

    if !removed {
        return;
    }
    if delete_if_empty && remaining_kv_count == 0 {
        let _ = std::fs::remove_file(path);
        return;
    }
    let rendered = out.join("\n") + "\n";
    let _ = atomic_write(path, &rendered);
}

fn theme_exists(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    if name == "Adwaita" || name == "Adwaita-dark" {
        return true;
    }
    let home = home_dir();
    let roots = [
        home.join(".themes"),
        home.join(".local/share/themes"),
        PathBuf::from("/usr/share/themes"),
    ];
    roots.iter().any(|r| r.join(name).is_dir())
}

fn resolve_gtk_theme_for_mode(current: &str, dark_mode: bool) -> String {
    let cur = current.trim().trim_matches(|c| c == '\'' || c == '"');
    if cur.is_empty() {
        return if dark_mode {
            "Adwaita-dark".to_string()
        } else {
            "Adwaita".to_string()
        };
    }

    let lower = cur.to_ascii_lowercase();
    let base = if lower.ends_with("-dark")
        || lower.ends_with(":dark")
    {
        &cur[..cur.len() - 5]
    } else if lower.ends_with("-light") || lower.ends_with(":light") {
        &cur[..cur.len() - 6]
    } else {
        cur
    };
    let base = if base.is_empty() { "Adwaita" } else { base };

    if dark_mode {
        if lower.ends_with("-dark") || lower.ends_with(":dark") {
            return cur.to_string();
        }
        for cand in [
            format!("{base}-dark"),
            format!("{base}-Dark"),
            format!("{base}:dark"),
        ] {
            if theme_exists(&cand) {
                return cand;
            }
        }
        cur.to_string()
    } else {
        if !lower.ends_with("-dark") && !lower.ends_with(":dark") {
            return cur.to_string();
        }
        for cand in [
            base.to_string(),
            format!("{base}-light"),
            format!("{base}-Light"),
        ] {
            if theme_exists(&cand) {
                return cand;
            }
        }
        cur.to_string()
    }
}

fn update_ini_section(path: &Path, section: &str, updates: &[(&str, String)], create: bool) {
    if !path.is_file() {
        if !create {
            return;
        }
        let mut lines = vec![format!("[{section}]")];
        for (k, v) in updates {
            lines.push(format!("{k}={v}"));
        }
        let _ = atomic_write(path, &(lines.join("\n") + "\n"));
        return;
    }

    let Ok(original) = std::fs::read_to_string(path) else {
        return;
    };
    let mut out: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut found_section = false;
    let mut remaining: Vec<(&str, String)> = updates.to_vec();

    for line in original.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_section && !remaining.is_empty() {
                for (k, v) in remaining.drain(..) {
                    out.push(format!("{k}={v}"));
                }
            }
            let sec_name = trimmed[1..trimmed.len() - 1].trim();
            in_section = sec_name == section;
            if in_section {
                found_section = true;
            }
            out.push(line.to_string());
            continue;
        }

        if in_section
            && !trimmed.starts_with('#')
            && !trimmed.starts_with(';')
            && let Some((raw_k, _)) = line.split_once('=')
        {
            let key = raw_k.trim();
            if let Some(pos) = remaining.iter().position(|(k, _)| *k == key) {
                let (k, v) = remaining.remove(pos);
                out.push(format!("{k}={v}"));
                continue;
            }
        }
        out.push(line.to_string());
    }

    if in_section && !remaining.is_empty() {
        for (k, v) in remaining.drain(..) {
            out.push(format!("{k}={v}"));
        }
    }

    if !found_section && !remaining.is_empty() {
        if out.last().is_some_and(|l| !l.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(format!("[{section}]"));
        for (k, v) in remaining {
            out.push(format!("{k}={v}"));
        }
    }

    let rendered = out.join("\n") + "\n";
    if rendered != original {
        let _ = atomic_write(path, &rendered);
    }
}

fn sync_gsettings(dark_mode: bool) -> String {
    let desired_scheme = if dark_mode {
        "prefer-dark"
    } else {
        "prefer-light"
    };
    let mut resolved_gtk_theme = if dark_mode {
        "Adwaita-dark".to_string()
    } else {
        "Adwaita".to_string()
    };

    if !has_bin("gsettings") {
        return resolved_gtk_theme;
    }

    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .stderr(Stdio::null())
        .output()
        && out.status.success()
    {
        let cur = String::from_utf8_lossy(&out.stdout)
            .trim()
            .trim_matches(|c| c == '\'' || c == '"')
            .to_string();
        if cur != desired_scheme {
            let _ = Command::new("gsettings")
                .args([
                    "set",
                    "org.gnome.desktop.interface",
                    "color-scheme",
                    desired_scheme,
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }

    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
        .stderr(Stdio::null())
        .output()
        && out.status.success()
    {
        let cur_theme = String::from_utf8_lossy(&out.stdout)
            .trim()
            .trim_matches(|c| c == '\'' || c == '"')
            .to_string();
        resolved_gtk_theme = resolve_gtk_theme_for_mode(&cur_theme, dark_mode);
        if resolved_gtk_theme != cur_theme {
            let _ = Command::new("gsettings")
                .args([
                    "set",
                    "org.gnome.desktop.interface",
                    "gtk-theme",
                    &resolved_gtk_theme,
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }

    resolved_gtk_theme
}

fn sync_gtk_ini(dark_mode: bool, gtk_theme: &str) {
    let cfg = config_dir();
    let prefer_dark = if dark_mode { "1" } else { "0" };

    for gtk_dir in ["gtk-3.0", "gtk-4.0"] {
        let ini_path = cfg.join(gtk_dir).join("settings.ini");
        let mut theme_name = gtk_theme.to_string();
        if let Ok(existing) = std::fs::read_to_string(&ini_path) {
            for line in existing.lines() {
                if let Some((k, v)) = line.split_once('=')
                    && k.trim() == "gtk-theme-name"
                {
                    theme_name = resolve_gtk_theme_for_mode(v, dark_mode);
                    break;
                }
            }
        }
        update_ini_section(
            &ini_path,
            "Settings",
            &[
                ("gtk-application-prefer-dark-theme", prefer_dark.to_string()),
                ("gtk-theme-name", theme_name),
            ],
            true,
        );
    }

    let gtk2_rc = home_dir().join(".gtkrc-2.0");
    if let Ok(original) = std::fs::read_to_string(&gtk2_rc) {
        let mut changed = false;
        let updated: Vec<String> = original
            .lines()
            .map(|line| {
                let trimmed = line.trim_start();
                if let Some(rest) = trimmed.strip_prefix("gtk-theme-name")
                    && let Some((_, val)) = rest.split_once('=')
                {
                    let cur = val.trim().trim_matches('"');
                    let next = resolve_gtk_theme_for_mode(cur, dark_mode);
                    if next != cur {
                        changed = true;
                        return line.replace(&format!("\"{cur}\""), &format!("\"{next}\""));
                    }
                }
                line.to_string()
            })
            .collect();
        if changed {
            let _ = atomic_write(&gtk2_rc, &(updated.join("\n") + "\n"));
        }
    }
}

fn sync_cosmic_mode(dark_mode: bool) {
    let cosmic_mode = config_dir().join("cosmic/com.system76.CosmicTheme.Mode/v1/is_dark");
    let desired = if dark_mode { "true\n" } else { "false\n" };
    if std::fs::read_to_string(&cosmic_mode).ok().as_deref() == Some(desired) {
        return;
    }
    let _ = atomic_write(&cosmic_mode, desired);
}

fn sync_qtct_paths() {
    let cfg = config_dir();
    for tool in ["qt6ct", "qt5ct"] {
        let conf = cfg.join(tool).join(format!("{tool}.conf"));
        let Ok(text) = std::fs::read_to_string(&conf) else {
            continue;
        };
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=')
                && k.trim() == "color_scheme_path"
            {
                let raw = v.trim();
                let expanded = if let Some(rest) = raw.strip_prefix("~/") {
                    home_dir().join(rest)
                } else {
                    PathBuf::from(raw)
                };
                if !expanded.is_file()
                    && let Some(fname) = expanded.file_name()
                {
                    let local_candidate = cfg.join(tool).join("colors").join(fname);
                    if local_candidate.is_file() {
                        update_ini_section(
                            &conf,
                            "Appearance",
                            &[(
                                "color_scheme_path",
                                local_candidate.to_string_lossy().into_owned(),
                            )],
                            false,
                        );
                    }
                }
                break;
            }
        }
    }
}

fn sync_xsettingsd(gtk_theme: &str) {
    let conf = config_dir().join("xsettingsd/xsettingsd.conf");
    let Ok(original) = std::fs::read_to_string(&conf) else {
        return;
    };
    let mut changed = false;
    let updated: Vec<String> = original
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("Net/ThemeName")
                && let Some(start) = rest.find('"')
                && let Some(end_rel) = rest[start + 1..].find('"')
            {
                let cur = &rest[start + 1..start + 1 + end_rel];
                if cur != gtk_theme {
                    changed = true;
                    return line.replace(&format!("\"{cur}\""), &format!("\"{gtk_theme}\""));
                }
            }
            line.to_string()
        })
        .collect();
    if changed {
        let _ = atomic_write(&conf, &(updated.join("\n") + "\n"));
        if has_bin("pkill") {
            let _ = Command::new("pkill")
                .args(["-HUP", "-x", "xsettingsd"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// Propagate light/dark preference across gsettings (XDG portal), GTK 2/3/4, COSMIC, qt5ct/qt6ct, and xsettingsd.
pub fn sync_system_color_scheme(dark_mode: bool) {
    let mode_str = if dark_mode { "dark" } else { "light" };
    let gtk_theme = sync_gsettings(dark_mode);
    sync_gtk_ini(dark_mode, &gtk_theme);
    sync_cosmic_mode(dark_mode);
    sync_qtct_paths();
    sync_xsettingsd(&gtk_theme);
    info!("system_theme: synced system color scheme to {mode_str}");
}

fn format_cursor_env_conf(theme: &str, size: u32) -> String {
    let theme = theme.trim();
    let size = size.clamp(16, 64);
    let mut lines = vec!["# Managed by expd".to_string()];
    if !theme.is_empty() {
        lines.push(format!("XCURSOR_THEME={theme}"));
    }
    lines.push(format!("XCURSOR_SIZE={size}"));
    lines.join("\n") + "\n"
}

fn sync_cursor_gsettings(theme: &str, size: u32) {
    if !has_bin("gsettings") {
        return;
    }

    if theme.is_empty() {
        let _ = Command::new("gsettings")
            .args(["reset", "org.gnome.desktop.interface", "cursor-theme"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    } else if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "cursor-theme"])
        .stderr(Stdio::null())
        .output()
        && out.status.success()
    {
        let cur = String::from_utf8_lossy(&out.stdout)
            .trim()
            .trim_matches(|c| c == '\'' || c == '"')
            .to_string();
        if cur != theme {
            let _ = Command::new("gsettings")
                .args(["set", "org.gnome.desktop.interface", "cursor-theme", theme])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }

    let size_str = size.to_string();
    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "cursor-size"])
        .stderr(Stdio::null())
        .output()
        && out.status.success()
    {
        let cur = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if cur != size_str {
            let _ = Command::new("gsettings")
                .args([
                    "set",
                    "org.gnome.desktop.interface",
                    "cursor-size",
                    &size_str,
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

fn sync_cursor_files(home: &Path, cfg: &Path, theme: &str, size: u32) {
    let theme = theme.trim();
    if !is_valid_cursor_theme_name(theme) {
        warn!("system_theme: rejecting invalid cursor theme name");
        return;
    }
    let size = size.clamp(16, 64);
    let size_str = size.to_string();

    let mut gtk_updates: Vec<(&str, String)> = vec![("gtk-cursor-theme-size", size_str)];
    if !theme.is_empty() {
        gtk_updates.insert(0, ("gtk-cursor-theme-name", theme.to_string()));
    }
    for gtk_dir in ["gtk-3.0", "gtk-4.0"] {
        let ini_path = cfg.join(gtk_dir).join("settings.ini");
        update_ini_section(&ini_path, "Settings", &gtk_updates, true);
        if theme.is_empty() {
            remove_ini_key(&ini_path, "Settings", "gtk-cursor-theme-name", false);
        }
    }

    let default_index = home.join(".icons/default/index.theme");
    if !theme.is_empty() {
        update_ini_section(
            &default_index,
            "Icon Theme",
            &[("Inherits", theme.to_string())],
            true,
        );
    } else {
        remove_ini_key(&default_index, "Icon Theme", "Inherits", true);
    }

    let env_path = cfg.join("environment.d/90-cursor.conf");
    let env_content = format_cursor_env_conf(theme, size);
    let existing = std::fs::read_to_string(&env_path).ok();
    if existing.as_deref() != Some(env_content.as_str()) {
        let _ = atomic_write(&env_path, &env_content);
    }
}

/// Propagate cursor theme and size across gsettings, GTK 3/4 settings.ini,
/// `~/.icons/default/index.theme`, and `~/.config/environment.d/90-cursor.conf`.
/// When `theme` is empty ("System default"), custom theme keys are removed/reset.
/// Does not modify `~/.Xresources`.
pub fn sync_cursor_theme(theme: &str, size: u32) {
    let theme = theme.trim();
    if !is_valid_cursor_theme_name(theme) {
        warn!("system_theme: refusing to sync invalid cursor theme name");
        return;
    }
    let size = size.clamp(16, 64);
    sync_cursor_gsettings(theme, size);
    sync_cursor_files(&home_dir(), &config_dir(), theme, size);
    info!(
        "system_theme: synced cursor (theme={}, size={size})",
        if theme.is_empty() {
            "<system default>"
        } else {
            theme
        }
    );
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeEntry {
    pub id: String,
    pub name: String,
    pub comment: String,
}

/// Standard Freedesktop icon & cursor search directories (ported from `host/ShellBridge.cpp`).
pub fn icon_theme_search_dirs() -> Vec<PathBuf> {
    let home = home_dir();
    vec![
        home.join(".local/share/icons"),
        home.join(".local/share/flatpak/exports/share/icons"),
        home.join(".icons"),
        PathBuf::from("/usr/local/share/icons"),
        PathBuf::from("/usr/share/icons"),
        PathBuf::from("/var/lib/flatpak/exports/share/icons"),
    ]
}

fn parse_icon_theme_header(index_path: &Path) -> Option<(String, String, bool)> {
    let content = std::fs::read_to_string(index_path).ok()?;
    let mut in_header = false;
    let mut display_name = String::new();
    let mut comment = String::new();
    let mut has_directories = false;

    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            if in_header {
                break;
            }
            in_header = line == "[Icon Theme]";
            continue;
        }
        if !in_header {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name=")
            && display_name.is_empty()
        {
            display_name = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Comment=")
            && comment.is_empty()
        {
            comment = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Directories=")
            && !v.trim().is_empty()
        {
            has_directories = true;
        }
    }
    Some((display_name, comment, has_directories))
}

/// Scan installed Freedesktop icon themes (skips cursor-only themes and `default`).
pub fn available_icon_themes() -> Vec<ThemeEntry> {
    let mut seen = std::collections::HashSet::<String>::new();
    let mut out = Vec::new();
    for base in icon_theme_search_dirs() {
        let Ok(rd) = std::fs::read_dir(&base) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(id) = entry.file_name().to_str().map(String::from) else {
                continue;
            };
            if id == "default" || seen.contains(&id) {
                continue;
            }
            let Some((name, comment, has_dirs)) = parse_icon_theme_header(&path.join("index.theme"))
            else {
                continue;
            };
            if !has_dirs {
                continue;
            }
            seen.insert(id.clone());
            out.push(ThemeEntry {
                name: if name.is_empty() { id.clone() } else { name },
                id,
                comment,
            });
        }
    }
    out.sort_by(|a, b| match (a.id == "hicolor", b.id == "hicolor") {
        (true, false) => std::cmp::Ordering::Greater,
        (false, true) => std::cmp::Ordering::Less,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });
    out
}

/// Scan installed Xcursor themes across user and system icon directories.
pub fn available_cursor_themes() -> Vec<ThemeEntry> {
    let mut seen = std::collections::HashSet::<String>::new();
    let mut out = Vec::new();
    for base in icon_theme_search_dirs() {
        let Ok(rd) = std::fs::read_dir(&base) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_dir() || !path.join("cursors").is_dir() {
                continue;
            }
            let Some(id) = entry.file_name().to_str().map(String::from) else {
                continue;
            };
            if id == "default" || seen.contains(&id) {
                continue;
            }
            let (name, comment) = parse_icon_theme_header(&path.join("index.theme"))
                .map(|(n, c, _)| (n, c))
                .unwrap_or_default();
            seen.insert(id.clone());
            out.push(ThemeEntry {
                name: if name.is_empty() { id.clone() } else { name },
                id,
                comment,
            });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_env_conf_handles_named_and_default_theme() {
        let named = format_cursor_env_conf("Bibata-Modern-Classic", 32);
        assert!(named.contains("XCURSOR_THEME=Bibata-Modern-Classic\n"));
        assert!(named.contains("XCURSOR_SIZE=32\n"));

        let default = format_cursor_env_conf("", 24);
        assert!(!default.contains("XCURSOR_THEME="));
        assert!(default.contains("XCURSOR_SIZE=24\n"));

        let clamped = format_cursor_env_conf("Adwaita", 128);
        assert!(clamped.contains("XCURSOR_SIZE=64\n"));
    }

    #[test]
    fn cursor_theme_name_sanitization_rejects_injection() {
        assert!(is_valid_cursor_theme_name(""));
        assert!(is_valid_cursor_theme_name("Bibata-Modern-Classic"));
        assert!(is_valid_cursor_theme_name("macOS"));
        assert!(!is_valid_cursor_theme_name("foo\nLD_PRELOAD=/evil.so"));
        assert!(!is_valid_cursor_theme_name("foo\rbar"));
        assert!(!is_valid_cursor_theme_name("foo=bar"));
        assert!(!is_valid_cursor_theme_name("foo/bar"));
        assert!(!is_valid_cursor_theme_name("foo\\bar"));
        assert!(!is_valid_cursor_theme_name(".."));
        assert!(!is_valid_cursor_theme_name("a..b"));
        assert!(!is_valid_cursor_theme_name("bad\0name"));
    }

    #[test]
    fn sync_cursor_files_writes_safely_and_resets_empty_theme() {
        let uniq = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("expd-cursor-test-{uniq}"));
        let home = base.join("home");
        let cfg = base.join("config");

        sync_cursor_files(&home, &cfg, "breeze", 32);

        let gtk3 = std::fs::read_to_string(cfg.join("gtk-3.0/settings.ini")).unwrap();
        assert!(gtk3.contains("[Settings]"));
        assert!(gtk3.contains("gtk-cursor-theme-name=breeze"));
        assert!(gtk3.contains("gtk-cursor-theme-size=32"));

        let gtk4 = std::fs::read_to_string(cfg.join("gtk-4.0/settings.ini")).unwrap();
        assert!(gtk4.contains("gtk-cursor-theme-name=breeze"));
        assert!(gtk4.contains("gtk-cursor-theme-size=32"));

        let default_idx = std::fs::read_to_string(home.join(".icons/default/index.theme")).unwrap();
        assert!(default_idx.contains("[Icon Theme]"));
        assert!(default_idx.contains("Inherits=breeze"));

        let env_conf = std::fs::read_to_string(cfg.join("environment.d/90-cursor.conf")).unwrap();
        assert!(env_conf.contains("XCURSOR_THEME=breeze"));
        assert!(env_conf.contains("XCURSOR_SIZE=32"));

        // Switching to empty theme ("System default") removes custom theme keys
        sync_cursor_files(&home, &cfg, "", 24);
        let gtk3_after = std::fs::read_to_string(cfg.join("gtk-3.0/settings.ini")).unwrap();
        assert!(!gtk3_after.contains("gtk-cursor-theme-name="));
        assert!(gtk3_after.contains("gtk-cursor-theme-size=24"));
        let gtk4_after = std::fs::read_to_string(cfg.join("gtk-4.0/settings.ini")).unwrap();
        assert!(!gtk4_after.contains("gtk-cursor-theme-name="));
        assert!(!home.join(".icons/default/index.theme").exists());
        let env_after = std::fs::read_to_string(cfg.join("environment.d/90-cursor.conf")).unwrap();
        assert!(!env_after.contains("XCURSOR_THEME="));
        assert!(env_after.contains("XCURSOR_SIZE=24"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
