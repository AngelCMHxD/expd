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

#[derive(Debug, Clone, PartialEq)]
pub struct NotificationEntry {
    pub id: u32,
    pub app_name: String,
    pub app_icon: String,
    pub image_path: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<NotificationAction>,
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
    history: Mutex<Vec<NotificationEntry>>,
    history_tx: watch::Sender<Vec<NotificationEntry>>,
    event_tx: broadcast::Sender<NotificationEvent>,
}

pub struct NotificationHandle {
    inner: Arc<NotifInner>,
    pub history_rx: watch::Receiver<Vec<NotificationEntry>>,
    pub event_rx: broadcast::Receiver<NotificationEvent>,
    conn: Mutex<Option<Connection>>,
    pub owns_bus: AtomicBool,
}

impl NotificationHandle {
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
                .filter(|n| n.app_name == app_name)
                .map(|n| n.id)
                .collect();
            h.retain(|n| n.app_name != app_name);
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
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let entry = NotificationEntry {
            id,
            app_name: app_name.to_string(),
            app_icon: icon.to_string(),
            image_path: String::new(),
            summary: summary.to_string(),
            body: body.to_string(),
            actions: vec![NotificationAction {
                id: "default".into(),
                label: "Open".into(),
            }],
            urgency: 1,
            time_label: chrono::Local::now().format("%-I:%M %p").to_string(),
            timeout_ms: 5000,
        };
        {
            let mut h = self.inner.history.lock().await;
            h.insert(0, entry.clone());
            h.truncate(80);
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
            "icon-static".into(),
            "persistence".into(),
        ]
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "Expressive Shell".into(),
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

        let image_path = hints
            .get("image-path")
            .or_else(|| hints.get("image_path"))
            .and_then(|v| match v {
                Value::Str(s) => Some(s.as_str().to_string()),
                _ => None,
            })
            .unwrap_or_default();

        let mut parsed_actions = Vec::new();
        for pair in actions.chunks_exact(2) {
            let key = pair[0].trim();
            let label = pair[1].trim();
            if !label.is_empty() && key != "default" {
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
            app_icon: app_icon.trim().to_string(),
            image_path,
            summary: summary.trim().to_string(),
            body: strip_html(body),
            actions: parsed_actions,
            urgency,
            time_label: chrono::Local::now().format("%-I:%M %p").to_string(),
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
            h.truncate(80);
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
        .trim()
        .to_string()
}

/// Spawn native `org.freedesktop.Notifications` D-Bus daemon.
/// Gracefully stays usable for local test notifications if another daemon (e.g. `qs`) owns the bus.
pub fn spawn_notifications(rt: &tokio::runtime::Handle) -> Arc<NotificationHandle> {
    let (history_tx, history_rx) = watch::channel(Vec::new());
    let (event_tx, event_rx) = broadcast::channel(64);
    let inner = Arc::new(NotifInner {
        next_id: AtomicU32::new(1),
        dnd: AtomicBool::new(false),
        history: Mutex::new(Vec::new()),
        history_tx,
        event_tx,
    });

    let handle = Arc::new(NotificationHandle {
        inner: Arc::clone(&inner),
        history_rx,
        event_rx,
        conn: Mutex::new(None),
        owns_bus: AtomicBool::new(false),
    });

    let h_clone = Arc::clone(&handle);
    rt.spawn(async move {
        let Ok(conn) = Connection::session().await else {
            return;
        };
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
                h_clone.owns_bus.store(true, Ordering::Relaxed);
                *h_clone.conn.lock().await = Some(conn);
                tracing::info!("Owned org.freedesktop.Notifications D-Bus server");
            }
            Err(err) => {
                tracing::info!(
                    "org.freedesktop.Notifications already owned (side-by-side mode?): {err}; watching for release"
                );
                // Auto-claim org.freedesktop.Notifications if the previous daemon (e.g. qs) exits
                if let Ok(dbus_proxy) = zbus::fdo::DBusProxy::new(&conn).await
                    && let Ok(mut stream) = dbus_proxy.receive_name_owner_changed().await
                {
                    use zbus::export::ordered_stream::OrderedStreamExt;
                    while let Some(sig) = stream.next().await {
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

    handle
}
