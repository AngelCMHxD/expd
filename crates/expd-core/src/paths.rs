//! Single source of truth for all XDG config, cache, data, state, and runtime paths in `expd`.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| home_dir().join(".config"))
        .join("expd")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn config_v2_backup_path() -> PathBuf {
    config_dir().join("config.v2.bak")
}

pub fn colors_path() -> PathBuf {
    config_dir().join("colors.json")
}

pub fn plugins_dir() -> PathBuf {
    config_dir().join("plugins")
}

pub fn templates_dir() -> PathBuf {
    config_dir().join("templates")
}

pub fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| home_dir().join(".cache"))
        .join("expd")
}

pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| home_dir().join(".local/share"))
        .join("expd")
}

pub fn state_dir() -> PathBuf {
    dirs::state_dir()
        .unwrap_or_else(|| home_dir().join(".local/state"))
        .join("expd")
}

pub fn log_file_path() -> PathBuf {
    state_dir().join("expd.log")
}

pub fn crash_log_path() -> PathBuf {
    state_dir().join("last-crash.log")
}

pub fn clipboard_state_path() -> PathBuf {
    state_dir().join("clipboard.json")
}

pub fn clipboard_images_dir() -> PathBuf {
    state_dir().join("clipboard-images")
}

pub fn emoji_prefs_path() -> PathBuf {
    state_dir().join("emoji-prefs.json")
}

pub fn recent_emojis_path() -> PathBuf {
    state_dir().join("recent-emojis.json")
}

pub fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn ipc_socket_path() -> PathBuf {
    runtime_dir().join("expd.sock")
}

pub fn instance_lock_path() -> PathBuf {
    runtime_dir().join("expd.lock")
}

pub fn lock_state_path() -> PathBuf {
    runtime_dir().join("expd-lock-state")
}

pub fn art_dir() -> PathBuf {
    runtime_dir().join("expd-art")
}

/// One-time copy of `~/.config/expd/config.toml` -> `config.v2.bak` on first v3 launch
/// so users can roll back cleanly to `v2.1.0` at any time.
pub fn ensure_v2_config_backup() {
    let src = config_path();
    let dst = config_v2_backup_path();
    if src.is_file() && !dst.exists() {
        if let Err(err) = std::fs::copy(&src, &dst) {
            tracing::warn!("paths: failed to write {}: {err}", dst.display());
        } else {
            tracing::info!("paths: backed up v2 config to {}", dst.display());
        }
    }
}

/// One-time migration of durable user state from `~/.cache/expd/<file>` to `$XDG_STATE_HOME/expd/<file>`.
/// Never overwrites an already-existing state file.
pub fn migrate_cache_to_state(filename: &str) -> PathBuf {
    let new_path = state_dir().join(filename);
    if new_path.exists() {
        return new_path;
    }
    let old_path = cache_dir().join(filename);
    if old_path.exists() {
        if let Some(parent) = new_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::rename(&old_path, &new_path).is_err()
            && std::fs::copy(&old_path, &new_path).is_ok()
        {
            let _ = std::fs::remove_file(&old_path);
        }
    }
    new_path
}

/// Prune `$XDG_RUNTIME_DIR/expd-art/` so cached album art / thumbnails never grow unbounded.
pub fn prune_art_dir(max_files: usize, max_age: Duration) {
    prune_dir_impl(&art_dir(), max_files, max_age);
}

fn prune_dir_impl(dir: &Path, max_files: usize, max_age: Duration) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    let mut entries: Vec<(PathBuf, SystemTime)> = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        if now.duration_since(mtime).unwrap_or_default() > max_age {
            let _ = std::fs::remove_file(&path);
        } else {
            entries.push((path, mtime));
        }
    }
    if entries.len() > max_files {
        // Sort newest-first and drop oldest beyond `max_files`.
        entries.sort_by(|a, b| b.1.cmp(&a.1));
        for (path, _) in entries.into_iter().skip(max_files) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_dir_caps_count_and_age() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..5 {
            std::fs::write(tmp.path().join(format!("art-{i}.png")), b"img").unwrap();
        }
        prune_dir_impl(tmp.path(), 2, Duration::from_secs(3600));
        let remaining = std::fs::read_dir(tmp.path()).unwrap().count();
        assert_eq!(remaining, 2);
    }
}
