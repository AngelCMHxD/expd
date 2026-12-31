use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::runtime::Handle;
use tracing::{info, warn};
use wl_clipboard_rs::copy::{MimeType as CopyMimeType, Options as CopyOptions, Source as CopySource};
use wl_clipboard_rs::paste::Seat as WatchSeat;
use wl_clipboard_rs::watch::{
    CancelHandle, ClipboardEvent, ClipboardType as WatchClipboardType, Watcher,
};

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
        .join("expd")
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

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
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

fn read_limited(mut reader: impl Read, max_bytes: usize) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    let mut limited = reader.by_ref().take((max_bytes + 1) as u64);
    limited.read_to_end(&mut buf).ok()?;
    if buf.is_empty() || buf.len() > max_bytes {
        return None;
    }
    Some(buf)
}

/// Write bytes to the Wayland clipboard via the external `wl-copy` binary so
/// the multi-threaded Qt+Tokio `expd` process never calls `fork()`.
pub fn wl_copy_bytes(mime: &str, bytes: &[u8]) -> bool {
    let Ok(mut child) = Command::new("wl-copy")
        .args(["--type", mime])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(bytes);
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

/// Clear the Wayland clipboard via the external `wl-copy --clear` binary.
pub fn wl_copy_clear() -> bool {
    Command::new("wl-copy")
        .arg("--clear")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

struct ClipboardInner {
    entries: Mutex<Vec<ClipboardEntry>>,
    cancel_handle: Mutex<Option<CancelHandle>>,
    suppress_until_ms: AtomicU64,
    enabled: AtomicBool,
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

fn spawn_native_watcher(inner: Arc<ClipboardInner>) {
    let res = std::thread::Builder::new()
        .name("clip-watch".into())
        .spawn(move || {
            let mut watcher = match Watcher::new(WatchClipboardType::Regular, WatchSeat::Unspecified)
            {
                Ok(w) => w,
                Err(err) => {
                    warn!("clipboard: native Wayland watcher unavailable: {err}");
                    return;
                }
            };
            if !inner.enabled.load(Ordering::Relaxed) {
                return;
            }
            if let Ok(mut g) = inner.cancel_handle.lock() {
                *g = Some(watcher.cancel_handle());
            }
            info!("clipboard: started native wl-clipboard-rs Wayland watcher");

            loop {
                if !inner.enabled.load(Ordering::Relaxed) {
                    break;
                }
                match watcher.next_event() {
                    Ok(Some(ClipboardEvent::Changed {
                        mime_types,
                        mut offer,
                        ..
                    })) => {
                        if mime_types.is_empty() {
                            continue;
                        }
                        if now_epoch_ms() < inner.suppress_until_ms.load(Ordering::Relaxed) {
                            continue;
                        }
                        // Never persist passwords hinted by password managers (KeePassXC, Bitwarden, etc.).
                        if mime_types
                            .iter()
                            .any(|t| t == "x-kde-passwordManagerHint")
                        {
                            continue;
                        }

                        let img_mime = mime_types.iter().find(|t| {
                            matches!(
                                t.as_str(),
                                "image/png"
                                    | "image/jpeg"
                                    | "image/webp"
                                    | "image/gif"
                                    | "image/bmp"
                            )
                        });
                        let text_mime = mime_types.iter().find(|t| {
                            matches!(
                                t.as_str(),
                                "text/plain;charset=utf-8" | "text/plain" | "UTF8_STRING"
                            )
                        });

                        if let Some(mime) = img_mime
                            && text_mime.is_none()
                        {
                            if let Ok(reader) = offer.receive(mime)
                                && let Some(bytes) = read_limited(reader, MAX_IMAGE_BYTES)
                            {
                                let id = hash_bytes(&bytes);
                                let ext = match mime.as_str() {
                                    "image/jpeg" => "jpg",
                                    "image/webp" => "webp",
                                    "image/gif" => "gif",
                                    "image/bmp" => "bmp",
                                    _ => "png",
                                };
                                let dir = images_dir();
                                let _ = std::fs::create_dir_all(&dir);
                                let fp = dir.join(format!("{id}.{ext}"));
                                if fp.exists() || std::fs::write(&fp, &bytes).is_ok() {
                                    inner.upsert(ClipboardEntry {
                                        id,
                                        is_image: true,
                                        mime: mime.clone(),
                                        preview: format!(
                                            "Image · {} · {}",
                                            ext.to_uppercase(),
                                            format_bytes(bytes.len())
                                        ),
                                        image_path: format!("file://{}", fp.display()),
                                        text: String::new(),
                                        timestamp: now_epoch(),
                                    });
                                }
                            }
                        } else if let Some(mime) = text_mime
                            && let Ok(reader) = offer.receive(mime)
                            && let Some(bytes) = read_limited(reader, MAX_TEXT_BYTES)
                        {
                            let text = String::from_utf8_lossy(&bytes).to_string();
                            if !text.trim().is_empty() {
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
                                inner.upsert(ClipboardEntry {
                                    id,
                                    is_image: false,
                                    mime: "text/plain".to_string(),
                                    preview,
                                    image_path: String::new(),
                                    text,
                                    timestamp: now_epoch(),
                                });
                            }
                        }
                    }
                    Ok(Some(ClipboardEvent::Cleared { .. })) => {}
                    Ok(None) => break,
                    Err(err) => {
                        warn!("clipboard: watcher stopped: {err}");
                        break;
                    }
                }
            }
        });
    if let Err(err) = res {
        warn!("clipboard: failed to spawn watcher thread: {err}");
    }
}

pub struct ClipboardHandle {
    inner: Arc<ClipboardInner>,
}

impl Drop for ClipboardHandle {
    fn drop(&mut self) {
        if let Ok(mut g) = self.inner.cancel_handle.lock()
            && let Some(handle) = g.take()
        {
            handle.cancel();
        }
    }
}

impl ClipboardHandle {
    pub fn spawn(
        runtime: &Handle,
        initial_enabled: bool,
        on_change: impl Fn(Vec<ClipboardEntryView>) + Send + Sync + 'static,
    ) -> Arc<Self> {
        let initial = load_entries();
        let inner = Arc::new(ClipboardInner {
            entries: Mutex::new(initial),
            cancel_handle: Mutex::new(None),
            suppress_until_ms: AtomicU64::new(0),
            enabled: AtomicBool::new(initial_enabled),
            on_change: Arc::new(on_change),
            runtime: runtime.clone(),
        });

        if initial_enabled {
            spawn_native_watcher(Arc::clone(&inner));
        }
        Arc::new(Self { inner })
    }

    pub fn is_enabled(&self) -> bool {
        self.inner.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, on: bool) {
        let was = self.inner.enabled.swap(on, Ordering::Relaxed);
        if was == on {
            return;
        }
        if !on {
            if let Ok(mut g) = self.inner.cancel_handle.lock()
                && let Some(handle) = g.take()
            {
                handle.cancel();
            }
        } else {
            spawn_native_watcher(Arc::clone(&self.inner));
        }
    }

    pub fn emit_list(&self) {
        self.inner.emit();
    }

    /// Ignore clipboard watcher updates for `duration` (used for ephemeral
    /// clipboard writes such as emoji paste + restore so history stays clean).
    pub fn suppress_watch_for(&self, duration: Duration) {
        let deadline = now_epoch_ms().saturating_add(duration.as_millis() as u64);
        self.inner
            .suppress_until_ms
            .fetch_max(deadline, Ordering::Relaxed);
    }

    /// Return the most recent recorded clipboard entry from memory without
    /// performing synchronous Wayland IPC.
    pub fn latest_entry(&self) -> Option<ClipboardEntry> {
        self.inner
            .entries
            .lock()
            .ok()
            .and_then(|g| g.first().cloned())
    }

    pub fn copy_text(&self, text: &str) {
        let bytes = text.as_bytes().to_vec();
        self.inner.runtime.spawn_blocking(move || {
            if wl_copy_bytes("text/plain;charset=utf-8", &bytes) {
                return;
            }
            let mut opts = CopyOptions::new();
            opts.foreground(false);
            if let Err(err) = opts.copy(CopySource::Bytes(bytes.into()), CopyMimeType::Text) {
                warn!("clipboard: copy_text failed: {err}");
            }
        });
    }
}

/// Copy a local file path to the Wayland clipboard as `text/uri-list` (`file://...`)
/// so apps like Discord, browsers, and file managers can paste the file directly.
pub fn copy_file_uri(path: &str) -> bool {
    let uri_payload = format!("file://{path}\n");
    if wl_copy_bytes("text/uri-list", uri_payload.as_bytes()) {
        return true;
    }
    let mut opts = CopyOptions::new();
    opts.foreground(false);
    opts.copy(
        CopySource::Bytes(uri_payload.into_bytes().into()),
        CopyMimeType::Specific("text/uri-list".to_string()),
    )
    .is_ok()
}

impl ClipboardHandle {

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

        self.inner.runtime.spawn_blocking(move || {
            if entry.is_image {
                let p = entry.image_path.trim_start_matches("file://");
                let Ok(bytes) = std::fs::read(p) else {
                    return;
                };
                if wl_copy_bytes(&entry.mime, &bytes) {
                    return;
                }
                let mut opts = CopyOptions::new();
                opts.foreground(false);
                if let Err(err) = opts.copy(
                    CopySource::Bytes(bytes.into()),
                    CopyMimeType::Specific(entry.mime),
                ) {
                    warn!("clipboard: copy image failed: {err}");
                }
            } else {
                if wl_copy_bytes("text/plain;charset=utf-8", entry.text.as_bytes()) {
                    return;
                }
                let mut opts = CopyOptions::new();
                opts.foreground(false);
                if let Err(err) = opts.copy(
                    CopySource::Bytes(entry.text.into_bytes().into()),
                    CopyMimeType::Text,
                ) {
                    warn!("clipboard: copy text failed: {err}");
                }
            }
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
