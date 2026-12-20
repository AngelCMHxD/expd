use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::runtime::Handle;
use tracing::{info, warn};

const MAX_ENTRIES: usize = 60;
const MAX_TEXT_BYTES: usize = 512 * 1024;
const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardEntry {
    pub id: String,
    pub is_image: bool,
    pub mime: String,
    pub preview: String,
    pub image_path: String,
    #[serde(default)]
    pub text: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardEntryView {
    pub id: String,
    pub is_image: bool,
    pub mime: String,
    pub preview: String,
    pub image_path: String,
    pub timestamp: u64,
}

impl From<&ClipboardEntry> for ClipboardEntryView {
    fn from(e: &ClipboardEntry) -> Self {
        Self {
            id: e.id.clone(),
            is_image: e.is_image,
            mime: e.mime.clone(),
            preview: e.preview.clone(),
            image_path: e.image_path.clone(),
            timestamp: e.timestamp,
        }
    }
}

fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expressive-shell")
}

fn index_path() -> PathBuf {
    cache_dir().join("clipboard.json")
}

fn images_dir() -> PathBuf {
    cache_dir().join("clipboard-images")
}

fn load_entries() -> Vec<ClipboardEntry> {
    let Ok(raw) = std::fs::read_to_string(index_path()) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<ClipboardEntry>>(&raw).unwrap_or_default()
}

fn save_entries(entries: &[ClipboardEntry]) {
    let dir = cache_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_string(entries) {
        let _ = std::fs::write(index_path(), json);
    }
}

fn hash_bytes(bytes: &[u8]) -> String {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn now_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn format_bytes(n: usize) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    }
}

fn has_bin(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|p| p.join(name).is_file()))
        .unwrap_or(false)
}

struct ClipboardInner {
    entries: Mutex<Vec<ClipboardEntry>>,
    watchers: Mutex<Vec<Child>>,
    on_change: Arc<dyn Fn(Vec<ClipboardEntryView>) + Send + Sync>,
    runtime: Handle,
}

impl ClipboardInner {
    fn view_snapshot(&self) -> Vec<ClipboardEntryView> {
        self.entries
            .lock()
            .map(|g| g.iter().map(ClipboardEntryView::from).collect())
            .unwrap_or_default()
    }

    fn emit(&self) {
        (self.on_change)(self.view_snapshot());
    }

    fn upsert(&self, entry: ClipboardEntry) {
        let mut changed = false;
        if let Ok(mut g) = self.entries.lock() {
            if let Some(pos) = g.iter().position(|e| e.id == entry.id) {
                if pos == 0 {
                    return;
                }
                let mut existing = g.remove(pos);
                existing.timestamp = entry.timestamp;
                g.insert(0, existing);
                changed = true;
            } else {
                g.insert(0, entry);
                while g.len() > MAX_ENTRIES {
                    if let Some(old) = g.pop()
                        && !old.image_path.is_empty()
                    {
                        let _ = std::fs::remove_file(old.image_path.trim_start_matches("file://"));
                    }
                }
                changed = true;
            }
            if changed {
                save_entries(&g);
            }
        }
        if changed {
            self.emit();
        }
    }
}

async fn capture_current_clipboard(inner: Arc<ClipboardInner>) {
    let types_out = match Command::new("wl-paste")
        .arg("--list-types")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
    {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => return,
    };

    let types: Vec<&str> = types_out.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
    if types.is_empty() {
        return;
    }

    // Never persist passwords hinted by password managers (KeePassXC, Bitwarden, etc.).
    if types.iter().any(|t| *t == "x-kde-passwordManagerHint") {
        return;
    }

    let img_mime = types.iter().copied().find(|t| {
        matches!(
            *t,
            "image/png" | "image/jpeg" | "image/webp" | "image/gif" | "image/bmp"
        )
    });
    let has_text = types.iter().any(|t| *t == "text/plain;charset=utf-8" || *t == "text/plain" || *t == "UTF8_STRING");

    if let Some(mime) = img_mime
        && !has_text
    {
        let Ok(out) = Command::new("wl-paste")
            .args(["--type", mime])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .await
        else {
            return;
        };
        if !out.status.success() || out.stdout.is_empty() || out.stdout.len() > MAX_IMAGE_BYTES {
            return;
        }
        let id = hash_bytes(&out.stdout);
        let ext = match mime {
            "image/jpeg" => "jpg",
            "image/webp" => "webp",
            "image/gif" => "gif",
            "image/bmp" => "bmp",
            _ => "png",
        };
        let dir = images_dir();
        let _ = std::fs::create_dir_all(&dir);
        let fp = dir.join(format!("{id}.{ext}"));
        if !fp.exists() && std::fs::write(&fp, &out.stdout).is_err() {
            return;
        }
        let entry = ClipboardEntry {
            id,
            is_image: true,
            mime: mime.to_string(),
            preview: format!("Image · {} · {}", ext.to_uppercase(), format_bytes(out.stdout.len())),
            image_path: format!("file://{}", fp.display()),
            text: String::new(),
            timestamp: now_epoch(),
        };
        inner.upsert(entry);
        return;
    }

    if has_text {
        let Ok(out) = Command::new("wl-paste")
            .args(["--type", "text", "--no-newline"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .await
        else {
            return;
        };
        if !out.status.success() || out.stdout.is_empty() || out.stdout.len() > MAX_TEXT_BYTES {
            return;
        }
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if text.trim().is_empty() {
            return;
        }
        let id = hash_bytes(text.as_bytes());
        let preview: String = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(180)
            .collect();
        let entry = ClipboardEntry {
            id,
            is_image: false,
            mime: "text/plain".to_string(),
            preview,
            image_path: String::new(),
            text,
            timestamp: now_epoch(),
        };
        inner.upsert(entry);
    }
}

fn spawn_watch_loop(inner: Arc<ClipboardInner>, watch_type: &'static str) {
    let inner_c = Arc::clone(&inner);
    inner.runtime.spawn(async move {
        let mut child = match Command::new("wl-paste")
            .args(["--type", watch_type, "--watch", "echo", "__ES_CLIP__"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(err) => {
                warn!("clipboard: failed to start wl-paste watcher ({watch_type}): {err}");
                return;
            }
        };

        let Some(stdout) = child.stdout.take() else {
            let _ = child.start_kill();
            return;
        };

        if let Ok(mut g) = inner_c.watchers.lock() {
            g.push(child);
        } else {
            let _ = child.start_kill();
            return;
        }

        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if line.trim() == "__ES_CLIP__" {
                capture_current_clipboard(Arc::clone(&inner_c)).await;
            }
        }
    });
}

pub struct ClipboardHandle {
    inner: Arc<ClipboardInner>,
}

impl Drop for ClipboardHandle {
    fn drop(&mut self) {
        if let Ok(mut g) = self.inner.watchers.lock() {
            for mut c in g.drain(..) {
                let _ = c.start_kill();
            }
        }
    }
}

impl ClipboardHandle {
    pub fn spawn(
        runtime: &Handle,
        on_change: impl Fn(Vec<ClipboardEntryView>) + Send + Sync + 'static,
    ) -> Arc<Self> {
        let initial = load_entries();
        let inner = Arc::new(ClipboardInner {
            entries: Mutex::new(initial),
            watchers: Mutex::new(Vec::new()),
            on_change: Arc::new(on_change),
            runtime: runtime.clone(),
        });

        if has_bin("wl-paste") {
            spawn_watch_loop(Arc::clone(&inner), "text");
            spawn_watch_loop(Arc::clone(&inner), "image");
            info!("clipboard: started invisible wl-paste watchers (no cliphist/autostart needed)");
        } else {
            warn!("clipboard: wl-paste not found; install wl-clipboard for clipboard history");
        }

        Arc::new(Self { inner })
    }

    pub fn emit_list(&self) {
        self.inner.emit();
    }

    pub fn pick(&self, id: &str) {
        let found = self
            .inner
            .entries
            .lock()
            .ok()
            .and_then(|g| g.iter().find(|e| e.id == id).cloned());
        let Some(entry) = found else {
            return;
        };

        self.inner.runtime.spawn(async move {
            let mut cmd = Command::new("wl-copy");
            if entry.is_image {
                cmd.args(["--type", &entry.mime]);
            }
            cmd.stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let Ok(mut child) = cmd.spawn() else {
                return;
            };
            if let Some(mut sin) = child.stdin.take() {
                if entry.is_image {
                    let p = entry.image_path.trim_start_matches("file://");
                    if let Ok(bytes) = tokio::fs::read(p).await {
                        let _ = sin.write_all(&bytes).await;
                    }
                } else {
                    let _ = sin.write_all(entry.text.as_bytes()).await;
                }
                let _ = sin.shutdown().await;
            }
            let _ = child.wait().await;
        });
    }

    pub fn delete(&self, id: &str) {
        let mut changed = false;
        if let Ok(mut g) = self.inner.entries.lock()
            && let Some(pos) = g.iter().position(|e| e.id == id)
        {
            let old = g.remove(pos);
            if !old.image_path.is_empty() {
                let _ = std::fs::remove_file(old.image_path.trim_start_matches("file://"));
            }
            save_entries(&g);
            changed = true;
        }
        if changed {
            self.inner.emit();
        }
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.inner.entries.lock() {
            for old in g.drain(..) {
                if !old.image_path.is_empty() {
                    let _ = std::fs::remove_file(old.image_path.trim_start_matches("file://"));
                }
            }
            save_entries(&g);
        }
        self.inner.emit();
    }
}
