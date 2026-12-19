use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, watch};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{Connection, Proxy, interface};

#[derive(Debug, Clone, PartialEq)]
pub struct TrayPixmap {
    pub width: i32,
    pub height: i32,
    /// Raw RGBA8 bytes (converted from SNI network-byte-order ARGB32).
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrayItem {
    /// `<bus_name><object_path>` identifier (e.g. `:1.42/StatusNotifierItem`)
    pub key: String,
    pub service: String,
    pub object_path: String,
    pub id: String,
    pub title: String,
    pub icon_name: String,
    pub icon_theme_path: String,
    pub pixmap: Option<TrayPixmap>,
    pub menu_path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrayMenuEntry {
    pub id: i32,
    pub label: String,
    pub icon_name: String,
    pub enabled: bool,
    pub visible: bool,
    pub is_separator: bool,
    pub toggle_type: String,
    pub toggle_state: i32,
    pub children: Vec<TrayMenuEntry>,
}

struct WatcherState {
    items: HashSet<String>,
}

struct StatusNotifierWatcher {
    state: Arc<Mutex<WatcherState>>,
    notify_tx: Arc<tokio::sync::Notify>,
}

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl StatusNotifierWatcher {
    async fn register_status_notifier_item(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        service: &str,
    ) {
        let full = if service.starts_with('/') {
            let sender = header
                .sender()
                .map(|s| s.as_str().to_string())
                .unwrap_or_default();
            format!("{sender}{service}")
        } else if service.contains('/') {
            service.to_string()
        } else {
            format!("{service}/StatusNotifierItem")
        };

        let inserted = self.state.lock().await.items.insert(full.clone());
        if inserted {
            let _ = Self::status_notifier_item_registered(&emitter, &full).await;
            self.notify_tx.notify_one();
        }
    }

    async fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    async fn registered_status_notifier_items(&self) -> Vec<String> {
        self.state.lock().await.items.iter().cloned().collect()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

pub struct TrayHandle {
    pub items_rx: watch::Receiver<Vec<TrayItem>>,
    rt: tokio::runtime::Handle,
}

impl TrayHandle {
    pub fn activate(&self, service: String, object_path: String) {
        self.rt.spawn(async move {
            if let Ok(conn) = Connection::session().await
                && let Ok(proxy) = Proxy::new(
                    &conn,
                    service.as_str(),
                    object_path.as_str(),
                    "org.kde.StatusNotifierItem",
                )
                .await
            {
                let _: zbus::Result<()> = proxy.call("Activate", &(0i32, 0i32)).await;
            }
        });
    }

    pub async fn fetch_menu(service: &str, menu_path: &str) -> Vec<TrayMenuEntry> {
        let Ok(conn) = Connection::session().await else {
            return Vec::new();
        };
        let Ok(proxy) = Proxy::new(&conn, service, menu_path, "com.canonical.dbusmenu").await
        else {
            return Vec::new();
        };
        let _: zbus::Result<bool> = proxy.call("AboutToShow", &(0i32,)).await;
        let props: Vec<&str> = Vec::new();
        type RawLayout = (u32, (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>));
        let Ok((_rev, root)) = proxy
            .call::<_, _, RawLayout>("GetLayout", &(0i32, 4i32, props))
            .await
        else {
            return Vec::new();
        };
        root.2.iter().filter_map(parse_menu_node).collect()
    }

    pub fn invoke_menu_item(&self, service: String, menu_path: String, item_id: i32) {
        self.rt.spawn(async move {
            if let Ok(conn) = Connection::session().await
                && let Ok(proxy) =
                    Proxy::new(&conn, service.as_str(), menu_path.as_str(), "com.canonical.dbusmenu")
                        .await
            {
                let empty = Value::from("");
                let _: zbus::Result<()> = proxy
                    .call("Event", &(item_id, "clicked", empty, 0u32))
                    .await;
            }
        });
    }
}

fn parse_menu_node(val: &OwnedValue) -> Option<TrayMenuEntry> {
    let Value::Structure(st) = &**val else {
        return None;
    };
    let fields = st.fields();
    if fields.len() < 3 {
        return None;
    }
    let id = match &fields[0] {
        Value::I32(n) => *n,
        _ => return None,
    };
    let mut label = String::new();
    let mut icon_name = String::new();
    let mut enabled = true;
    let mut visible = true;
    let mut is_separator = false;
    let mut toggle_type = String::new();
    let mut toggle_state = -1i32;

    if let Value::Dict(dict) = &fields[1] {
        for (k, v) in dict.iter() {
            let Value::Str(key) = k else { continue };
            let inner = match v {
                Value::Value(b) => b.as_ref(),
                other => other,
            };
            match key.as_str() {
                "label" => {
                    if let Value::Str(s) = inner {
                        label = s.as_str().replace('_', "").replace('&', "");
                    }
                }
                "icon-name" => {
                    if let Value::Str(s) = inner {
                        icon_name = s.as_str().to_string();
                    }
                }
                "enabled" => {
                    if let Value::Bool(b) = inner {
                        enabled = *b;
                    }
                }
                "visible" => {
                    if let Value::Bool(b) = inner {
                        visible = *b;
                    }
                }
                "type" => {
                    if let Value::Str(s) = inner
                        && s.as_str() == "separator"
                    {
                        is_separator = true;
                    }
                }
                "toggle-type" => {
                    if let Value::Str(s) = inner {
                        toggle_type = s.as_str().to_string();
                    }
                }
                "toggle-state" => {
                    if let Value::I32(n) = inner {
                        toggle_state = *n;
                    }
                }
                _ => {}
            }
        }
    }

    if !visible {
        return None;
    }

    let mut children = Vec::new();
    if let Value::Array(arr) = &fields[2] {
        for ch in arr.iter() {
            let owned = match ch {
                Value::Value(b) => b.try_to_owned().ok(),
                other => other.try_to_owned().ok(),
            };
            if let Some(ov) = owned
                && let Some(entry) = parse_menu_node(&ov)
            {
                children.push(entry);
            }
        }
    }

    Some(TrayMenuEntry {
        id,
        label,
        icon_name,
        enabled,
        visible,
        is_separator,
        toggle_type,
        toggle_state,
        children,
    })
}

/// Spawn native `org.kde.StatusNotifierWatcher` + `StatusNotifierItem` observer.
/// Works both standalone (owns the watcher) and side-by-side (reads items from an existing watcher).
pub fn spawn_tray(rt: &tokio::runtime::Handle) -> Arc<TrayHandle> {
    let (items_tx, items_rx) = watch::channel(Vec::new());
    let handle = Arc::new(TrayHandle {
        items_rx,
        rt: rt.clone(),
    });

    rt.spawn(async move {
        let Ok(conn) = Connection::session().await else {
            return;
        };

        let state = Arc::new(Mutex::new(WatcherState {
            items: HashSet::new(),
        }));
        let notify = Arc::new(tokio::sync::Notify::new());
        let watcher = StatusNotifierWatcher {
            state: Arc::clone(&state),
            notify_tx: Arc::clone(&notify),
        };
        let _ = conn
            .object_server()
            .at("/StatusNotifierWatcher", watcher)
            .await;
        let owns_watcher = conn
            .request_name("org.kde.StatusNotifierWatcher")
            .await
            .is_ok();
        if owns_watcher {
            tracing::info!("Owned org.kde.StatusNotifierWatcher D-Bus service");
            if let Ok(iface_ref) = conn
                .object_server()
                .interface::<_, StatusNotifierWatcher>("/StatusNotifierWatcher")
                .await
            {
                let _ = StatusNotifierWatcher::status_notifier_host_registered(
                    iface_ref.signal_emitter(),
                )
                .await;
            }
        } else {
            tracing::info!("Observing existing org.kde.StatusNotifierWatcher (side-by-side)");
            // Wake immediately when external watcher registers/unregisters items
            let conn_sig = conn.clone();
            let notify_sig = Arc::clone(&notify);
            tokio::spawn(async move {
                use zbus::export::ordered_stream::OrderedStreamExt;
                if let Ok(proxy) = Proxy::new(
                    &conn_sig,
                    "org.kde.StatusNotifierWatcher",
                    "/StatusNotifierWatcher",
                    "org.kde.StatusNotifierWatcher",
                )
                .await
                    && let Ok(mut stream) = proxy.receive_all_signals().await
                {
                    while stream.next().await.is_some() {
                        notify_sig.notify_one();
                    }
                }
            });
        }

        let mut last = Vec::new();
        let mut tick = tokio::time::interval(Duration::from_secs(3));
        loop {
            let keys: Vec<String> = if owns_watcher {
                state.lock().await.items.iter().cloned().collect()
            } else {
                fetch_external_watcher_items(&conn).await
            };

            let mut resolved = Vec::new();
            let mut dead = Vec::new();
            let mut js = tokio::task::JoinSet::new();
            for key in keys {
                let c = conn.clone();
                js.spawn(async move {
                    let res = inspect_sni_item(&c, &key).await;
                    (key, res)
                });
            }
            while let Some(joined) = js.join_next().await {
                if let Ok((key, res)) = joined {
                    match res {
                        Ok(item) => resolved.push(item),
                        Err(_) => dead.push(key),
                    }
                }
            }
            if owns_watcher && !dead.is_empty() {
                let mut st = state.lock().await;
                for k in dead {
                    st.items.remove(&k);
                }
            }

            resolved.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.key.cmp(&b.key)));
            if resolved != last {
                last = resolved.clone();
                let _ = items_tx.send(resolved);
            }

            tokio::select! {
                _ = tick.tick() => {}
                _ = notify.notified() => {
                    // Brief coalesce so simultaneous startup registrations batch into 1 update
                    tokio::time::sleep(Duration::from_millis(35)).await;
                }
            }
        }
    });

    handle
}

async fn fetch_external_watcher_items(conn: &Connection) -> Vec<String> {
    let Ok(proxy) = Proxy::new(
        conn,
        "org.kde.StatusNotifierWatcher",
        "/StatusNotifierWatcher",
        "org.kde.StatusNotifierWatcher",
    )
    .await
    else {
        return Vec::new();
    };
    proxy
        .get_property::<Vec<String>>("RegisteredStatusNotifierItems")
        .await
        .unwrap_or_default()
}

fn split_sni_key(key: &str) -> (String, String) {
    if let Some(idx) = key.find('/') {
        (key[..idx].to_string(), key[idx..].to_string())
    } else {
        (key.to_string(), "/StatusNotifierItem".to_string())
    }
}

async fn inspect_sni_item(conn: &Connection, key: &str) -> zbus::Result<TrayItem> {
    let (service, object_path) = split_sni_key(key);
    let proxy = Proxy::new(
        conn,
        service.as_str(),
        object_path.as_str(),
        "org.kde.StatusNotifierItem",
    )
    .await?;

    let id: String = proxy.get_property("Id").await?;
    let title: String = proxy
        .get_property("Title")
        .await
        .unwrap_or_else(|_| id.clone());
    let icon_theme_path: String = proxy
        .get_property("IconThemePath")
        .await
        .unwrap_or_default();
    let mut icon_name: String = proxy.get_property("IconName").await.unwrap_or_default();
    if !icon_name.is_empty() && !icon_name.starts_with('/') && !icon_theme_path.is_empty() {
        for ext in ["png", "svg", "xpm"] {
            let cand = format!("{}/{}.{}", icon_theme_path.trim_end_matches('/'), icon_name, ext);
            if std::path::Path::new(&cand).exists() {
                icon_name = cand;
                break;
            }
        }
    }
    let menu_path: String = proxy
        .get_property::<OwnedObjectPath>("Menu")
        .await
        .map(|p| p.as_str().to_string())
        .unwrap_or_default();

    let pixmap = if icon_name.is_empty() {
        proxy
            .get_property::<Vec<(i32, i32, Vec<u8>)>>("IconPixmap")
            .await
            .ok()
            .and_then(|mut list| {
                list.sort_by_key(|(w, h, _)| w * h);
                list.pop().and_then(|(w, h, argb)| {
                    if w <= 0 || h <= 0 || argb.len() < (w * h * 4) as usize {
                        return None;
                    }
                    let mut rgba = Vec::with_capacity(argb.len());
                    for px in argb.chunks_exact(4) {
                        // SNI IconPixmap is network byte order ARGB -> convert to RGBA
                        rgba.push(px[1]);
                        rgba.push(px[2]);
                        rgba.push(px[3]);
                        rgba.push(px[0]);
                    }
                    Some(TrayPixmap {
                        width: w,
                        height: h,
                        rgba,
                    })
                })
            })
    } else {
        None
    };

    Ok(TrayItem {
        key: key.to_string(),
        service,
        object_path,
        id,
        title,
        icon_name,
        icon_theme_path,
        pixmap,
        menu_path,
    })
}
