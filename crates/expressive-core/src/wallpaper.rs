use crate::config::{ShellConfig, WallpaperConfig};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

#[derive(Debug, Clone, PartialEq)]
pub struct WallpaperState {
    pub dir: String,
    pub wallpapers: Vec<String>,
    pub current: String,
    pub use_awww: bool,
    pub has_awww: bool,
    pub animate: bool,
    pub auto_rotate: bool,
    pub rotate_interval_sec: u64,
    pub rotate_order: String,
    pub color_scheme: String,
    pub transition: String,
}

impl WallpaperState {
    pub fn is_video_file(path: &str) -> bool {
        is_video_path(Path::new(path))
    }

    pub fn is_animated_file(path: &str) -> bool {
        let low = path.to_lowercase();
        low.ends_with(".gif") || low.ends_with(".webp") || is_video_path(Path::new(path))
    }

    pub fn display_name(path: &str) -> String {
        Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string())
    }
}

pub struct WallpaperHandle {
    state: Mutex<WallpaperState>,
    tx: watch::Sender<WallpaperState>,
    pub state_rx: watch::Receiver<WallpaperState>,
    rt: tokio::runtime::Handle,
    color_gen: Arc<AtomicU64>,
    enabled: Arc<AtomicBool>,
}

impl WallpaperHandle {
    pub fn spawn(cfg: &WallpaperConfig, initial_enabled: bool, rt: &tokio::runtime::Handle) -> Arc<Self> {
        let has_awww = find_in_path("awww");
        let dir = expand_tilde(&cfg.dir);
        let wallpapers = scan_wallpapers_dir(&dir);

        let mut current = if cfg.current.is_empty() {
            String::new()
        } else {
            expand_tilde(&cfg.current).to_string_lossy().to_string()
        };
        if current.is_empty() {
            // Try reading wallpaper from existing colors.json
            if let Ok(raw) = std::fs::read_to_string(ShellConfig::colors_path())
                && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
                && let Some(wp) = val.get("wallpaper").and_then(|v| v.as_str())
            {
                current = wp.to_string();
            }
        }
        if current.is_empty()
            && let Some(first) = wallpapers.first()
        {
            current = first.clone();
        }

        let initial = WallpaperState {
            dir: dir.to_string_lossy().to_string(),
            wallpapers,
            current,
            use_awww: cfg.use_awww && has_awww,
            has_awww,
            animate: cfg.animate,
            auto_rotate: cfg.auto_rotate,
            rotate_interval_sec: cfg.rotate_interval_sec.max(30),
            rotate_order: cfg.rotate_order.clone(),
            color_scheme: if cfg.color_scheme.is_empty() {
                "scheme-vibrant".to_string()
            } else {
                cfg.color_scheme.clone()
            },
            transition: if cfg.transition.is_empty() {
                "grow".to_string()
            } else {
                cfg.transition.clone()
            },
        };

        let boot_awww = if initial_enabled
            && initial.use_awww
            && !initial.current.is_empty()
            && !WallpaperState::is_video_file(&initial.current)
        {
            Some((initial.current.clone(), initial.animate))
        } else {
            None
        };

        let (tx, state_rx) = watch::channel(initial.clone());
        let handle = Arc::new(Self {
            state: Mutex::new(initial),
            tx,
            state_rx,
            rt: rt.clone(),
            color_gen: Arc::new(AtomicU64::new(0)),
            enabled: Arc::new(AtomicBool::new(initial_enabled)),
        });

        // Start awww-daemon and restore the current wallpaper on boot when awww backend is enabled.
        if let Some((p, animate)) = boot_awww {
            rt.spawn(async move {
                run_awww(&p, "none", animate).await;
            });
        }

        // Background auto-rotation task (checks every 15s, triggers when elapsed >= interval)
        let h_rot = Arc::clone(&handle);
        rt.spawn(async move {
            let mut elapsed = 0u64;
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(15)).await;
                if !h_rot.enabled.load(Ordering::Relaxed) {
                    elapsed = 0;
                    continue;
                }
                let (enabled, interval, count) = {
                    let s = h_rot.state.lock().unwrap();
                    (s.auto_rotate, s.rotate_interval_sec.max(30), s.wallpapers.len())
                };
                if !enabled || count <= 1 {
                    elapsed = 0;
                    continue;
                }
                elapsed += 15;
                if elapsed >= interval {
                    elapsed = 0;
                    let dark = ShellConfig::load_or_default().appearance.dark_mode;
                    h_rot.next_wallpaper(dark);
                }
            }
        });

        handle
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, on: bool) {
        let was = self.enabled.swap(on, Ordering::Relaxed);
        if was == on {
            return;
        }
        let (use_awww, current, animate) = {
            let s = self.state.lock().unwrap();
            (s.use_awww && s.has_awww, s.current.clone(), s.animate)
        };
        if !on {
            if use_awww {
                self.rt.spawn(async move {
                    set_awww_paused(true).await;
                });
            }
        } else if use_awww && !current.is_empty() && !WallpaperState::is_video_file(&current) {
            self.rt.spawn(async move {
                run_awww(&current, "none", animate).await;
            });
        }
    }

    pub fn snapshot(&self) -> WallpaperState {
        self.state.lock().unwrap().clone()
    }

    pub fn refresh_list(&self) {
        let dir = {
            let s = self.state.lock().unwrap();
            PathBuf::from(&s.dir)
        };
        let list = scan_wallpapers_dir(&dir);
        let mut s = self.state.lock().unwrap();
        s.wallpapers = list;
        if s.current.is_empty()
            && let Some(first) = s.wallpapers.first()
        {
            s.current = first.clone();
        }
        let _ = self.tx.send(s.clone());
    }

    pub fn refresh_awww(&self) {
        let has_awww = find_in_path("awww");
        let mut s = self.state.lock().unwrap();
        let next_use = s.use_awww && has_awww;
        if s.has_awww != has_awww || s.use_awww != next_use {
            s.has_awww = has_awww;
            s.use_awww = next_use;
            let _ = self.tx.send(s.clone());
        }
    }

    pub fn toggle_awww(&self) {
        let (use_awww, current, animate) = {
            let mut s = self.state.lock().unwrap();
            let has_awww = find_in_path("awww");
            s.has_awww = has_awww;
            if !s.has_awww {
                s.use_awww = false;
                let _ = self.tx.send(s.clone());
                return;
            }
            s.use_awww = !s.use_awww;
            let _ = self.tx.send(s.clone());
            (s.use_awww, s.current.clone(), s.animate)
        };
        if use_awww && !current.is_empty() && !WallpaperState::is_video_file(&current) {
            self.rt.spawn(async move {
                run_awww(&current, "none", animate).await;
            });
        } else if !use_awww {
            self.rt.spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(260)).await;
                let _ = Command::new("pkill").args(["-x", "awww-daemon"]).status();
            });
        }
    }

    pub fn toggle_animate(&self) {
        let (use_awww, animate) = {
            let mut s = self.state.lock().unwrap();
            s.animate = !s.animate;
            let _ = self.tx.send(s.clone());
            (s.use_awww && s.has_awww, s.animate)
        };
        if use_awww {
            self.rt.spawn(async move {
                set_awww_paused(!animate).await;
            });
        }
    }

    pub fn toggle_auto_rotate(&self) -> bool {
        let mut s = self.state.lock().unwrap();
        s.auto_rotate = !s.auto_rotate;
        let next = s.auto_rotate;
        let _ = self.tx.send(s.clone());
        next
    }

    pub fn set_dir(&self, raw_dir: &str) {
        let dir = expand_tilde(raw_dir);
        let list = scan_wallpapers_dir(&dir);
        let mut s = self.state.lock().unwrap();
        s.dir = dir.to_string_lossy().to_string();
        s.wallpapers = list;
        if s.current.is_empty()
            && let Some(first) = s.wallpapers.first()
        {
            s.current = first.clone();
        }
        let _ = self.tx.send(s.clone());
    }

    pub fn set_rotate_interval(&self, sec: u64) {
        let mut s = self.state.lock().unwrap();
        s.rotate_interval_sec = sec.clamp(30, 86_400);
        let _ = self.tx.send(s.clone());
    }

    pub fn set_rotate_order(&self, order: &str) {
        let mut s = self.state.lock().unwrap();
        s.rotate_order = order.to_string();
        let _ = self.tx.send(s.clone());
    }

    pub fn set_transition(&self, tx: &str) {
        let mut s = self.state.lock().unwrap();
        s.transition = tx.to_string();
        let _ = self.tx.send(s.clone());
    }

    pub fn set_color_scheme(&self, scheme: &str, dark_mode: bool) {
        let cur = {
            let mut s = self.state.lock().unwrap();
            s.color_scheme = scheme.to_string();
            let _ = self.tx.send(s.clone());
            s.current.clone()
        };
        if !cur.is_empty() {
            let sch = scheme.to_string();
            self.rt.spawn(async move {
                apply_native_colors(&cur, dark_mode, &sch).await;
            });
        }
    }

    pub fn apply_wallpaper(&self, path: &str, dark_mode: bool, update_colors: bool) {
        if path.is_empty() || !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let (use_awww, animate, was_video, path_owned, scheme, transition) = {
            let mut s = self.state.lock().unwrap();
            let prev_is_video = WallpaperState::is_video_file(&s.current);
            s.current = path.to_string();
            let _ = self.tx.send(s.clone());
            (
                s.use_awww && s.has_awww,
                s.animate,
                prev_is_video,
                path.to_string(),
                s.color_scheme.clone(),
                s.transition.clone(),
            )
        };

        let is_video = WallpaperState::is_video_file(&path_owned);
        if use_awww {
            if is_video {
                // Pause awww-daemon after WallpaperLayer's transition completes so it uses 0% CPU.
                self.rt.spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(650)).await;
                    set_awww_paused(true).await;
                });
            } else {
                let p = path_owned.clone();
                let tx = if was_video {
                    "none".to_string()
                } else {
                    transition
                };
                self.rt.spawn(async move {
                    run_awww(&p, &tx, animate).await;
                });
            }
        }

        if update_colors {
            // Defer palette extraction + template hooks past the wallpaper transition so neither
            // heavy image decoding nor Theme color animations stall transition frames.
            // Rapidly selecting wallpapers cancels superseded runs automatically.
            let my_gen = self.color_gen.fetch_add(1, Ordering::Relaxed) + 1;
            let color_gen = Arc::clone(&self.color_gen);
            let p = path_owned;
            self.rt.spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(650)).await;
                if color_gen.load(Ordering::Relaxed) != my_gen {
                    return;
                }
                apply_native_colors(&p, dark_mode, &scheme).await;
            });
        }
    }

    pub fn random_next(&self, dark_mode: bool) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let pick = {
            let s = self.state.lock().unwrap();
            if s.wallpapers.is_empty() {
                return;
            }
            if s.wallpapers.len() == 1 {
                s.wallpapers[0].clone()
            } else {
                let candidates: Vec<&String> = s
                    .wallpapers
                    .iter()
                    .filter(|w| w.as_str() != s.current.as_str())
                    .collect();
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as usize)
                    .unwrap_or(0);
                candidates[nanos % candidates.len()].clone()
            }
        };
        self.apply_wallpaper(&pick, dark_mode, true);
    }

    pub fn next_wallpaper(&self, dark_mode: bool) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let (order, pick_alpha) = {
            let s = self.state.lock().unwrap();
            if s.wallpapers.is_empty() {
                return;
            }
            if s.rotate_order == "alphabetical" {
                let idx = s
                    .wallpapers
                    .iter()
                    .position(|w| w == &s.current)
                    .map(|i| (i + 1) % s.wallpapers.len())
                    .unwrap_or(0);
                ("alphabetical", Some(s.wallpapers[idx].clone()))
            } else {
                ("random", None)
            }
        };
        if order == "alphabetical"
            && let Some(p) = pick_alpha
        {
            self.apply_wallpaper(&p, dark_mode, true);
        } else {
            self.random_next(dark_mode);
        }
    }
}

fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/")
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest);
    }
    PathBuf::from(raw)
}

fn find_in_path(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| dir.join(bin).is_file())
}

static VIDEO_WALLPAPERS_ENABLED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static POSTER_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

type VideoPosterExtractor = fn(&Path, &Path) -> bool;
static VIDEO_POSTER_EXTRACTOR: std::sync::RwLock<Option<VideoPosterExtractor>> =
    std::sync::RwLock::new(None);

const MAX_POSTER_CACHE_ENTRIES: usize = 200;
const MAX_POSTER_CACHE_BYTES: u64 = 64 * 1024 * 1024;

pub fn set_video_wallpapers_enabled(enabled: bool) {
    VIDEO_WALLPAPERS_ENABLED.store(enabled, std::sync::atomic::Ordering::Release);
}

pub fn video_wallpapers_enabled() -> bool {
    VIDEO_WALLPAPERS_ENABLED.load(std::sync::atomic::Ordering::Acquire)
}

pub fn set_video_poster_extractor(extractor: Option<VideoPosterExtractor>) {
    if let Ok(mut g) = VIDEO_POSTER_EXTRACTOR.write() {
        *g = extractor;
    }
}

pub fn is_video_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp4" | "m4v" | "webm" | "mov" | "mkv"
    )
}

fn prune_poster_cache(cache_dir: &Path) {
    let Ok(rd) = std::fs::read_dir(cache_dir) else {
        return;
    };
    let mut entries: Vec<(std::time::SystemTime, u64, PathBuf)> = Vec::new();
    let mut total_bytes: u64 = 0;
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let Ok(m) = e.metadata() else {
            continue;
        };
        let mtime = m.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let len = m.len();
        total_bytes = total_bytes.saturating_add(len);
        entries.push((mtime, len, p));
    }
    if entries.len() <= MAX_POSTER_CACHE_ENTRIES && total_bytes <= MAX_POSTER_CACHE_BYTES {
        return;
    }
    entries.sort_by_key(|(t, _, _)| *t);
    let mut remaining = entries.len();
    for (_, len, p) in entries {
        if remaining <= MAX_POSTER_CACHE_ENTRIES && total_bytes <= MAX_POSTER_CACHE_BYTES {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            remaining = remaining.saturating_sub(1);
            total_bytes = total_bytes.saturating_sub(len);
        }
    }
}

/// Extract and cache a representative JPEG poster frame for a video wallpaper under
/// `~/.cache/expd/video-thumbs/` using the linked `libav*` decoder registered by the host
/// (never shells out to an external `ffmpeg` CLI binary).
pub fn ensure_video_poster(path: &Path) -> Option<PathBuf> {
    if !video_wallpapers_enabled() || !is_video_path(path) || !path.is_file() {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());

    // Deterministic FNV-1a 64-bit hash for cache filename (no extra crate needed).
    let mut h: u64 = 0xcbf29ce484222325;
    for b in format!(
        "poster|{}|{}|{}",
        canonical.to_string_lossy(),
        meta.len(),
        mtime_ms
    )
    .as_bytes()
    {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }

    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expd")
        .join("video-thumbs");
    let _ = std::fs::create_dir_all(&cache_dir);
    let out_path = cache_dir.join(format!("poster-{h:016x}.jpg"));
    if std::fs::metadata(&out_path).is_ok_and(|m| m.len() > 0) {
        return Some(out_path);
    }

    let extractor = VIDEO_POSTER_EXTRACTOR.read().ok().and_then(|g| *g)?;
    let pid = std::process::id();
    let seq = POSTER_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp_path = cache_dir.join(format!("poster-{h:016x}.{pid}.{seq}.tmp.jpg"));
    let ok = extractor(path, &tmp_path)
        && std::fs::metadata(&tmp_path).is_ok_and(|m| m.len() > 0);
    if ok {
        if std::fs::rename(&tmp_path, &out_path).is_ok() {
            prune_poster_cache(&cache_dir);
            return Some(out_path);
        }
        let _ = std::fs::remove_file(&tmp_path);
    } else {
        let _ = std::fs::remove_file(&tmp_path);
    }
    None
}

fn is_supported_ext(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let low = ext.to_ascii_lowercase();
    if matches!(
        low.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "jxl"
    ) {
        return true;
    }
    video_wallpapers_enabled()
        && matches!(low.as_str(), "mp4" | "m4v" | "webm" | "mov" | "mkv")
}

fn scan_wallpapers_dir(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && is_supported_ext(&p) {
            out.push(p.to_string_lossy().to_string());
        } else if p.is_dir()
            && let Ok(sub) = std::fs::read_dir(&p)
        {
            for sub_e in sub.flatten() {
                let sp = sub_e.path();
                if sp.is_file() && is_supported_ext(&sp) {
                    out.push(sp.to_string_lossy().to_string());
                }
            }
        }
    }
    out.sort();
    out
}

async fn set_awww_paused(paused: bool) {
    let sub = if paused { "pause" } else { "unpause" };
    let _ = tokio::process::Command::new("awww")
        .arg(sub)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await;
}

fn awww_transition_type(tx: &str) -> &str {
    match tx {
        "none" | "fade" | "left" | "right" | "top" | "bottom" | "wipe" | "wave" | "grow"
        | "outer" | "any" | "random" => tx,
        "slide" => "left",
        _ => "grow",
    }
}

async fn run_awww(path: &str, transition: &str, animate: bool) {
    let is_gif = path.to_lowercase().ends_with(".gif");
    let filter = if is_gif { "Nearest" } else { "Lanczos3" };
    let tx_type = awww_transition_type(transition);

    // Ensure awww-daemon is running
    let query_ok = tokio::process::Command::new("awww")
        .arg("query")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
        .is_ok_and(|s| s.success());

    if !query_ok {
        let _ = Command::new("awww-daemon")
            .args(["--no-cache", "-q"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        for _ in 0..15 {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            if tokio::process::Command::new("awww")
                .arg("query")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .await
                .is_ok_and(|s| s.success())
            {
                break;
            }
        }
    }

    let mut cmd = tokio::process::Command::new("awww");
    cmd.args(["img", path, "--filter", filter, "--transition-type", tx_type]);
    if tx_type != "none" {
        cmd.args(["--transition-fps", "60", "--transition-duration", "0.55"]);
    }
    match cmd.output().await {
        Ok(out) if !out.status.success() => {
            let err = String::from_utf8_lossy(&out.stderr);
            tracing::warn!("awww img failed ({}): {}", out.status, err.trim());
        }
        Err(e) => {
            tracing::warn!("failed to run awww img: {}", e);
        }
        _ => {
            set_awww_paused(!animate).await;
        }
    }
}

/// Generate Material 3 Expressive + Noctalia-compatible terminal colors natively in Rust
/// and write `~/.config/expd/colors.json` atomically so our `inotify` watcher reloads live.
async fn apply_native_colors(wallpaper_path: &str, dark_mode: bool, scheme: &str) {
    let wp = wallpaper_path.to_string();
    let sch = scheme.to_string();
    let res = tokio::task::spawn_blocking(move || {
        crate::palette_gen::generate_colors_from_wallpaper(&wp, dark_mode, &sch)?;
        let cfg = ShellConfig::load_or_default();
        if cfg.features.templates && !cfg.appearance.enabled_templates.is_empty() {
            let mode = if dark_mode { "dark" } else { "light" };
            crate::templates::apply_enabled_templates_noninteractive(
                &cfg.appearance.enabled_templates,
                Some(mode),
            );
        }
        Ok::<(), anyhow::Error>(())
    })
    .await;
    match res {
        Ok(Ok(())) => {}
        Ok(Err(err)) => tracing::warn!("palette_gen failed: {err:#}"),
        Err(err) => tracing::warn!("palette_gen task panicked: {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_video_and_image_wallpaper_extensions() {
        set_video_wallpapers_enabled(false);
        assert!(is_supported_ext(Path::new("/walls/art.png")));
        assert!(!is_supported_ext(Path::new("/walls/loop.mp4")));
        assert!(!is_supported_ext(Path::new("/walls/clip.webm")));

        set_video_wallpapers_enabled(true);
        assert!(is_supported_ext(Path::new("/walls/loop.mp4")));
        assert!(is_supported_ext(Path::new("/walls/LOOP.MP4")));
        assert!(is_supported_ext(Path::new("/walls/clip.webm")));
        assert!(is_supported_ext(Path::new("/walls/scene.mov")));
        assert!(is_supported_ext(Path::new("/walls/art.png")));
        assert!(!is_supported_ext(Path::new("/walls/readme.txt")));

        assert!(is_video_path(Path::new("/walls/loop.mp4")));
        assert!(is_video_path(Path::new("/walls/clip.WEBM")));
        assert!(!is_video_path(Path::new("/walls/anim.gif")));
        assert!(!is_video_path(Path::new("/walls/still.jpg")));

        assert!(WallpaperState::is_animated_file("/walls/loop.mp4"));
        assert!(WallpaperState::is_animated_file("/walls/anim.gif"));
        assert!(!WallpaperState::is_animated_file("/walls/still.png"));
    }
}
