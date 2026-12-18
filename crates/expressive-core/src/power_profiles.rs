use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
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
pub fn spawn_power_profiles(rt: &tokio::runtime::Handle) -> PowerProfileHandle {
    let (state_tx, state_rx) = watch::channel(PowerProfileState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<String>();

    rt.spawn(async move {
        let Ok(conn) = Connection::system().await else {
            return;
        };
        let Ok(proxy) = Proxy::new(
            &conn,
            "org.freedesktop.UPower.PowerProfiles",
            "/org/freedesktop/UPower/PowerProfiles",
            "org.freedesktop.UPower.PowerProfiles",
        )
        .await
        else {
            return;
        };

        let mut last = PowerProfileState::default();
        let mut tick = tokio::time::interval(Duration::from_secs(5));

        loop {
            tokio::select! {
                _ = tick.tick() => {
                    if let Ok(next) = read_ppd(&proxy).await
                        && next != last
                    {
                        last = next.clone();
                        let _ = state_tx.send(next);
                    }
                }
                Some(target) = cmd_rx.recv() => {
                    let _ = proxy.set_property("ActiveProfile", target.as_str()).await;
                    if let Ok(next) = read_ppd(&proxy).await {
                        last = next.clone();
                        let _ = state_tx.send(next);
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
