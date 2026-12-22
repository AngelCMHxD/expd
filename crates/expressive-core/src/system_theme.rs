use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tracing::info;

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
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, content.as_bytes())?;
    std::fs::rename(&tmp, path)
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
