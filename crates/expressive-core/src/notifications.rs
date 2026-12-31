use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use tokio::sync::{Mutex, broadcast, watch};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::Value;
use zbus::{Connection, interface};

#[derive(Debug, Clone, PartialEq)]
pub struct NotificationAction {
    pub id: String,
    pub label: String,
}

/// Decoded RGBA8 pixel buffer from a Freedesktop `image-data` / `icon_data` hint.
#[derive(Debug, Clone, PartialEq)]
pub struct NotificationImage {
    pub width: i32,
    pub height: i32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotificationEntry {
    pub id: u32,
    pub app_name: String,
    pub desktop_entry: String,
    pub app_icon: String,
    pub image_path: String,
    pub image_data: Option<Arc<NotificationImage>>,
    pub attachment_path: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<NotificationAction>,
    pub has_default_action: bool,
    pub urgency: u8,
    pub time_label: String,
    pub timeout_ms: i32,
}

#[derive(Debug, Clone)]
pub enum NotificationEvent {
    Added(NotificationEntry),
    Closed(u32),
}

struct NotifInner {
    next_id: AtomicU32,
    dnd: AtomicBool,
    enabled: AtomicBool,
    history: Mutex<Vec<NotificationEntry>>,
    history_tx: watch::Sender<Vec<NotificationEntry>>,
    event_tx: broadcast::Sender<NotificationEvent>,
}

pub struct NotificationHandle {
    inner: Arc<NotifInner>,
    pub history_rx: watch::Receiver<Vec<NotificationEntry>>,
    pub event_rx: broadcast::Receiver<NotificationEvent>,
    conn: Mutex<Option<Connection>>,
    watcher_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    rt: tokio::runtime::Handle,
    pub owns_bus: AtomicBool,
}

impl NotificationHandle {
    pub fn is_enabled(&self) -> bool {
        self.inner.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(self: &Arc<Self>, on: bool) {
        let was = self.inner.enabled.swap(on, Ordering::Relaxed);
        if was == on {
            return;
        }
        let h_clone = Arc::clone(self);
        if !on {
            self.owns_bus.store(false, Ordering::Relaxed);
            self.rt.spawn(async move {
                if let Some(task) = h_clone.watcher_task.lock().await.take() {
                    task.abort();
                }
                let _ = h_clone.conn.lock().await.take();
                tracing::info!("Released org.freedesktop.Notifications (notifications feature disabled)");
            });
        } else {
            self.spawn_dbus_owner();
        }
    }

    fn spawn_dbus_owner(self: &Arc<Self>) {
        let h_clone = Arc::clone(self);
        let task = self.rt.spawn(async move {
            let Ok(conn) = Connection::session().await else {
                return;
            };
            if !h_clone.inner.enabled.load(Ordering::Relaxed) {
                return;
            }
            let server = NotifDbusServer {
                inner: Arc::clone(&h_clone.inner),
            };
            if conn
                .object_server()
                .at("/org/freedesktop/Notifications", server)
                .await
                .is_err()
            {
                return;
            }
            match conn.request_name("org.freedesktop.Notifications").await {
                Ok(_) => {
                    if !h_clone.inner.enabled.load(Ordering::Relaxed) {
                        drop(conn);
                        return;
                    }
                    h_clone.owns_bus.store(true, Ordering::Relaxed);
                    *h_clone.conn.lock().await = Some(conn);
                    tracing::info!("Owned org.freedesktop.Notifications D-Bus server");
                }
                Err(err) => {
                    tracing::info!(
                        "org.freedesktop.Notifications already owned (side-by-side mode?): {err}; watching for release"
                    );
                    if let Ok(dbus_proxy) = zbus::fdo::DBusProxy::new(&conn).await
                        && let Ok(mut stream) = dbus_proxy.receive_name_owner_changed().await
                    {
                        use zbus::export::ordered_stream::OrderedStreamExt;
                        while let Some(sig) = stream.next().await {
                            if !h_clone.inner.enabled.load(Ordering::Relaxed) {
                                break;
                            }
                            if let Ok(args) = sig.args()
                                && args.name.as_str() == "org.freedesktop.Notifications"
                                && args.new_owner.as_ref().is_none_or(|o| o.is_empty())
                                && conn.request_name("org.freedesktop.Notifications").await.is_ok()
                            {
                                h_clone.owns_bus.store(true, Ordering::Relaxed);
                                *h_clone.conn.lock().await = Some(conn);
                                tracing::info!("Claimed org.freedesktop.Notifications after previous owner exited");
                                break;
                            }
                        }
                    }
                }
            }
        });
        let h_store = Arc::clone(self);
        self.rt.spawn(async move {
            if let Some(prev) = h_store.watcher_task.lock().await.replace(task) {
                prev.abort();
            }
        });
    }
    pub fn subscribe_events(&self) -> broadcast::Receiver<NotificationEvent> {
        self.inner.event_tx.subscribe()
    }

    pub fn dnd(&self) -> bool {
        self.inner.dnd.load(Ordering::Relaxed)
    }

    pub fn set_dnd(&self, enabled: bool) {
        self.inner.dnd.store(enabled, Ordering::Relaxed);
    }

    pub async fn dismiss(&self, id: u32) {
        {
            let mut h = self.inner.history.lock().await;
            h.retain(|n| n.id != id);
            let _ = self.inner.history_tx.send(h.clone());
        }
        let _ = self.inner.event_tx.send(NotificationEvent::Closed(id));
        if let Some(conn) = self.conn.lock().await.as_ref()
            && let Ok(iface_ref) = conn
                .object_server()
                .interface::<_, NotifDbusServer>("/org/freedesktop/Notifications")
                .await
        {
            let _ = NotifDbusServer::notification_closed(iface_ref.signal_emitter(), id, 2).await;
        }
    }

    pub async fn dismiss_app(&self, app_name: &str) {
        let ids: Vec<u32> = {
            let mut h = self.inner.history.lock().await;
            let removed: Vec<u32> = h
                .iter()
                .filter(|n| n.app_name.eq_ignore_ascii_case(app_name))
                .map(|n| n.id)
                .collect();
            h.retain(|n| !n.app_name.eq_ignore_ascii_case(app_name));
            let _ = self.inner.history_tx.send(h.clone());
            removed
        };
        for id in ids {
            let _ = self.inner.event_tx.send(NotificationEvent::Closed(id));
        }
    }

    pub async fn clear_all(&self) {
        let ids: Vec<u32> = {
            let mut h = self.inner.history.lock().await;
            let removed: Vec<u32> = h.iter().map(|n| n.id).collect();
            h.clear();
            let _ = self.inner.history_tx.send(Vec::new());
            removed
        };
        for id in ids {
            let _ = self.inner.event_tx.send(NotificationEvent::Closed(id));
        }
    }

    pub async fn invoke_action(&self, id: u32, action_key: &str) {
        if let Some(conn) = self.conn.lock().await.as_ref()
            && let Ok(iface_ref) = conn
                .object_server()
                .interface::<_, NotifDbusServer>("/org/freedesktop/Notifications")
                .await
        {
            let _ =
                NotifDbusServer::action_invoked(iface_ref.signal_emitter(), id, action_key).await;
        }
    }

    pub async fn push_local(&self, app_name: &str, icon: &str, summary: &str, body: &str) -> u32 {
        if !self.inner.enabled.load(Ordering::Relaxed) {
            return 0;
        }
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let entry = NotificationEntry {
            id,
            app_name: app_name.to_string(),
            desktop_entry: String::new(),
            app_icon: icon.to_string(),
            image_path: String::new(),
            image_data: None,
            attachment_path: String::new(),
            summary: summary.to_string(),
            body: body.to_string(),
            actions: vec![NotificationAction {
                id: "open".into(),
                label: "Open".into(),
            }],
            has_default_action: false,
            urgency: 1,
            time_label: chrono::Local::now().format("%H:%M").to_string(),
            timeout_ms: 5000,
        };
        {
            let mut h = self.inner.history.lock().await;
            h.insert(0, entry.clone());
            h.truncate(50);
            let _ = self.inner.history_tx.send(h.clone());
        }
        if !self.dnd() {
            let _ = self.inner.event_tx.send(NotificationEvent::Added(entry));
        }
        id
    }
}

struct NotifDbusServer {
    inner: Arc<NotifInner>,
}

#[interface(name = "org.freedesktop.Notifications")]
impl NotifDbusServer {
    fn get_capabilities(&self) -> Vec<String> {
        vec![
            "actions".into(),
            "body".into(),
            "body-markup".into(),
            "body-images".into(),
            "icon-static".into(),
            "persistence".into(),
        ]
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "expd".into(),
            "AngelCMHxD".into(),
            "2.0.0".into(),
            "1.2".into(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        hints: HashMap<String, Value<'_>>,
        expire_timeout: i32,
    ) -> u32 {
        if !self.inner.enabled.load(Ordering::Relaxed) {
            return 0;
        }
        let id = if replaces_id > 0 {
            replaces_id
        } else {
            self.inner.next_id.fetch_add(1, Ordering::Relaxed)
        };

        let urgency = hints
            .get("urgency")
            .and_then(|v| match v {
                Value::U8(u) => Some(*u),
                Value::I32(i) => Some((*i).clamp(0, 2) as u8),
                _ => None,
            })
            .unwrap_or(1);

        let desktop_entry = hints
            .get("desktop-entry")
            .and_then(|v| match v {
                Value::Str(s) => Some(s.as_str().trim().to_string()),
                _ => None,
            })
            .unwrap_or_default();

        let image_path = hints
            .get("image-path")
            .or_else(|| hints.get("image_path"))
            .and_then(|v| match v {
                Value::Str(s) => Some(s.as_str().trim().to_string()),
                _ => None,
            })
            .unwrap_or_default();

        let image_data = hints
            .get("image-data")
            .or_else(|| hints.get("image_data"))
            .or_else(|| hints.get("icon_data"))
            .and_then(parse_image_data)
            .map(Arc::new);

        let (attachment_path, clean_body) = extract_body_image_and_strip_html(body);

        let mut parsed_actions = Vec::new();
        let mut has_default_action = false;
        for pair in actions.chunks_exact(2) {
            let key = pair[0].trim();
            let label = pair[1].trim();
            if key == "default" {
                has_default_action = true;
            } else if !label.is_empty() {
                parsed_actions.push(NotificationAction {
                    id: key.to_string(),
                    label: label.to_string(),
                });
            }
        }

        let entry = NotificationEntry {
            id,
            app_name: if app_name.trim().is_empty() {
                "Notification".into()
            } else {
                app_name.trim().to_string()
            },
            desktop_entry,
            app_icon: app_icon.trim().to_string(),
            image_path,
            image_data,
            attachment_path,
            summary: summary.trim().to_string(),
            body: clean_body,
            actions: parsed_actions,
            has_default_action,
            urgency,
            time_label: chrono::Local::now().format("%H:%M").to_string(),
            timeout_ms: if expire_timeout > 0 {
                expire_timeout
            } else if urgency == 2 {
                10_000
            } else {
                5_000
            },
        };

        {
            let mut h = self.inner.history.lock().await;
            h.retain(|n| n.id != id);
            h.insert(0, entry.clone());
            h.truncate(50);
            let _ = self.inner.history_tx.send(h.clone());
        }

        if !self.inner.dnd.load(Ordering::Relaxed) || urgency == 2 {
            let _ = self.inner.event_tx.send(NotificationEvent::Added(entry));
        }

        id
    }

    async fn close_notification(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        id: u32,
    ) {
        {
            let mut h = self.inner.history.lock().await;
            h.retain(|n| n.id != id);
            let _ = self.inner.history_tx.send(h.clone());
        }
        let _ = self.inner.event_tx.send(NotificationEvent::Closed(id));
        let _ = Self::notification_closed(&emitter, id, 3).await;
    }

    #[zbus(signal)]
    async fn notification_closed(
        emitter: &SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(
        emitter: &SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
}

fn parse_image_data(val: &Value<'_>) -> Option<NotificationImage> {
    let s = match val {
        Value::Structure(s) => s,
        _ => return None,
    };
    let fields = s.fields();
    if fields.len() < 7 {
        return None;
    }
    let as_i32 = |v: &Value<'_>| match v {
        Value::I32(i) => Some(*i),
        Value::U32(u) => Some(*u as i32),
        _ => None,
    };
    let width = as_i32(&fields[0])?;
    let height = as_i32(&fields[1])?;
    let rowstride = as_i32(&fields[2])?;
    let has_alpha = match &fields[3] {
        Value::Bool(b) => *b,
        _ => return None,
    };
    let bits_per_sample = as_i32(&fields[4])?;
    let channels = as_i32(&fields[5])?;
    if width <= 0
        || height <= 0
        || width > 4096
        || height > 4096
        || rowstride <= 0
        || bits_per_sample != 8
        || (channels != 3 && channels != 4)
    {
        return None;
    }
    let bytes: Vec<u8> = match &fields[6] {
        Value::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr.iter() {
                if let Value::U8(b) = item {
                    out.push(*b);
                } else {
                    return None;
                }
            }
            out
        }
        _ => return None,
    };

    let w = width as usize;
    let h = height as usize;
    let stride = rowstride as usize;
    let ch = channels as usize;
    if bytes.len() < (h.saturating_sub(1)) * stride + w * ch {
        return None;
    }

    // Downscale huge images (e.g. 1080p screenshots) to max 320px longest side
    // so notification history stays light while remaining sharp for 292px BigPicture previews.
    const MAX_DIM: usize = 320;
    let (dst_w, dst_h) = if w > MAX_DIM || h > MAX_DIM {
        if w >= h {
            (MAX_DIM, ((h * MAX_DIM) / w).max(1))
        } else {
            (((w * MAX_DIM) / h).max(1), MAX_DIM)
        }
    } else {
        (w, h)
    };

    let mut rgba = vec![0u8; dst_w * dst_h * 4];
    if dst_w == w && dst_h == h {
        for y in 0..h {
            let src_row = &bytes[y * stride..];
            let dst_row = &mut rgba[y * w * 4..(y + 1) * w * 4];
            for x in 0..w {
                let si = x * ch;
                let di = x * 4;
                dst_row[di] = src_row[si];
                dst_row[di + 1] = src_row[si + 1];
                dst_row[di + 2] = src_row[si + 2];
                dst_row[di + 3] = if has_alpha && ch == 4 {
                    src_row[si + 3]
                } else {
                    255
                };
            }
        }
    } else {
        // Fast box-filtered downsample for crisp thumbnails/previews
        for dy in 0..dst_h {
            let y0 = (dy * h) / dst_h;
            let y1 = (((dy + 1) * h) / dst_h).max(y0 + 1).min(h);
            for dx in 0..dst_w {
                let x0 = (dx * w) / dst_w;
                let x1 = (((dx + 1) * w) / dst_w).max(x0 + 1).min(w);
                let mut r_sum = 0u64;
                let mut g_sum = 0u64;
                let mut b_sum = 0u64;
                let mut a_sum = 0u64;
                let mut count = 0u64;
                for sy in y0..y1 {
                    let src_row = &bytes[sy * stride..];
                    for sx in x0..x1 {
                        let si = sx * ch;
                        r_sum += src_row[si] as u64;
                        g_sum += src_row[si + 1] as u64;
                        b_sum += src_row[si + 2] as u64;
                        a_sum += if has_alpha && ch == 4 {
                            src_row[si + 3] as u64
                        } else {
                            255
                        };
                        count += 1;
                    }
                }
                let di = (dy * dst_w + dx) * 4;
                let c = count.max(1);
                rgba[di] = (r_sum / c) as u8;
                rgba[di + 1] = (g_sum / c) as u8;
                rgba[di + 2] = (b_sum / c) as u8;
                rgba[di + 3] = (a_sum / c) as u8;
            }
        }
    }

    Some(NotificationImage {
        width: dst_w as i32,
        height: dst_h as i32,
        rgba,
    })
}

fn extract_body_image_and_strip_html(input: &str) -> (String, String) {
    let mut attachment = String::new();
    let lower = input.to_ascii_lowercase();
    if let Some(img_pos) = lower.find("<img")
        && let Some(rel_end) = lower[img_pos..].find('>')
    {
        let tag = &input[img_pos..img_pos + rel_end + 1];
        let tag_low = &lower[img_pos..img_pos + rel_end + 1];
        if let Some(src_pos) = tag_low.find("src=") {
            let after = &tag[src_pos + 4..];
            let quote = after.chars().next();
            if let Some(q @ ('"' | '\'')) = quote
                && let Some(end_q) = after[1..].find(q)
            {
                attachment = after[1..1 + end_q].trim().to_string();
            }
        }
    }
    (attachment, strip_html(input))
}

fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .trim()
        .to_string()
}

/// Spawn native `org.freedesktop.Notifications` D-Bus daemon.
/// Gracefully stays usable for local test notifications if another daemon (e.g. `qs`) owns the bus.
pub fn spawn_notifications(rt: &tokio::runtime::Handle, initial_enabled: bool) -> Arc<NotificationHandle> {
    let (history_tx, history_rx) = watch::channel(Vec::new());
    let (event_tx, event_rx) = broadcast::channel(64);
    let inner = Arc::new(NotifInner {
        next_id: AtomicU32::new(1),
        dnd: AtomicBool::new(false),
        enabled: AtomicBool::new(initial_enabled),
        history: Mutex::new(Vec::new()),
        history_tx,
        event_tx,
    });

    let handle = Arc::new(NotificationHandle {
        inner: Arc::clone(&inner),
        history_rx,
        event_rx,
        conn: Mutex::new(None),
        watcher_task: Mutex::new(None),
        rt: rt.clone(),
        owns_bus: AtomicBool::new(false),
    });

    if initial_enabled {
        handle.spawn_dbus_owner();
    }

    handle
}
