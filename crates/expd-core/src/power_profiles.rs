use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, mpsc, watch};
use zbus::export::ordered_stream::OrderedStreamExt;
use zbus::proxy::{Builder as ProxyBuilder, CacheProperties};
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, PartialEq)]
pub struct PowerProfileState {
    pub available: bool,
    pub active: String,
    pub profiles: Vec<String>,
}

impl Default for PowerProfileState {
    fn default() -> Self {
        Self {
            available: false,
            active: "balanced".into(),
            profiles: vec!["power-saver".into(), "balanced".into(), "performance".into()],
        }
    }
}

pub struct PowerProfileHandle {
    pub state_rx: watch::Receiver<PowerProfileState>,
    cmd_tx: mpsc::UnboundedSender<String>,
}

impl PowerProfileHandle {
    pub fn set_profile(&self, profile: impl Into<String>) {
        let _ = self.cmd_tx.send(profile.into());
    }

    pub fn cycle(&self) {
        let cur = self.state_rx.borrow().clone();
        if cur.profiles.is_empty() {
            return;
        }
        let idx = cur
            .profiles
            .iter()
            .position(|p| p == &cur.active)
            .unwrap_or(0);
        let next = &cur.profiles[(idx + 1) % cur.profiles.len()];
        self.set_profile(next.clone());
    }
}

/// Native `zbus` `org.freedesktop.UPower.PowerProfiles` client (replaces `powerprofilesctl`).
///
/// Uses `CacheProperties::No` so reads immediately after `set_property("ActiveProfile", ...)`
/// never return a stale zbus-cached value, and subscribes to `PropertiesChanged` so external
/// changes reflect in real time.
pub fn spawn_power_profiles(rt: &tokio::runtime::Handle) -> PowerProfileHandle {
    let (state_tx, state_rx) = watch::channel(PowerProfileState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<String>();

    rt.spawn(async move {
        let Ok(conn) = Connection::system().await else {
            return;
        };
        let Ok(builder) = ProxyBuilder::<Proxy<'_>>::new(&conn)
            .destination("org.freedesktop.UPower.PowerProfiles")
            .and_then(|b| b.path("/org/freedesktop/UPower/PowerProfiles"))
            .and_then(|b| b.interface("org.freedesktop.UPower.PowerProfiles"))
        else {
            return;
        };
        let Ok(proxy) = builder
            .cache_properties(CacheProperties::No)
            .build()
            .await
        else {
            return;
        };

        let notify = Arc::new(Notify::new());
        {
            let conn_s = conn.clone();
            let n = Arc::clone(&notify);
            tokio::spawn(async move {
                if let Ok(props) = Proxy::new(
                    &conn_s,
                    "org.freedesktop.UPower.PowerProfiles",
                    "/org/freedesktop/UPower/PowerProfiles",
                    "org.freedesktop.DBus.Properties",
                )
                .await
                    && let Ok(mut stream) = props.receive_signal("PropertiesChanged").await
                {
                    while stream.next().await.is_some() {
                        n.notify_one();
                    }
                }
            });
        }

        let mut last = PowerProfileState::default();
        if let Ok(initial) = read_ppd(&proxy).await {
            last = initial.clone();
            let _ = state_tx.send(initial);
        }

        let mut fallback_tick = tokio::time::interval(Duration::from_secs(30));
        fallback_tick.tick().await;

        loop {
            tokio::select! {
                _ = notify.notified() => {
                    if let Ok(next) = read_ppd(&proxy).await
                        && next != last
                    {
                        last = next.clone();
                        let _ = state_tx.send(next);
                    }
                }
                _ = fallback_tick.tick() => {
                    if let Ok(next) = read_ppd(&proxy).await
                        && next != last
                    {
                        last = next.clone();
                        let _ = state_tx.send(next);
                    }
                }
                Some(target) = cmd_rx.recv() => {
                    if proxy.set_property("ActiveProfile", target.as_str()).await.is_ok() {
                        if let Ok(next) = read_ppd(&proxy).await {
                            last = next.clone();
                            let _ = state_tx.send(next);
                        }
                    }
                }
            }
        }
    });

    PowerProfileHandle { state_rx, cmd_tx }
}

async fn read_ppd(proxy: &Proxy<'_>) -> zbus::Result<PowerProfileState> {
    let active: String = proxy.get_property("ActiveProfile").await?;
    let raw_profiles: Vec<HashMap<String, OwnedValue>> =
        proxy.get_property("Profiles").await.unwrap_or_default();
    let mut profiles: Vec<String> = raw_profiles
        .into_iter()
        .filter_map(|m| {
            m.get("Profile").and_then(|v| match &**v {
                Value::Str(s) => Some(s.as_str().to_string()),
                _ => None,
            })
        })
        .collect();
    if profiles.is_empty() {
        profiles = vec!["power-saver".into(), "balanced".into(), "performance".into()];
    }
    Ok(PowerProfileState {
        available: true,
        active,
        profiles,
    })
}
