use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use zbus::zvariant::{OwnedObjectPath, Value};
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, PartialEq)]
pub struct WifiNetwork {
    pub ssid: String,
    pub strength: u8,
    pub secured: bool,
    pub active: bool,
    pub ap_path: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetworkState {
    pub has_wifi: bool,
    pub wifi_enabled: bool,
    pub wifi_connected: bool,
    pub active_ssid: String,
    pub wifi_strength: u8,
    pub ethernet_connected: bool,
    pub networks: Vec<WifiNetwork>,
    pub scanning: bool,
}

#[derive(Debug, Clone)]
pub enum NetworkCommand {
    ToggleWifi,
    RequestScan,
    Connect {
        ap_path: String,
        ssid: String,
        password: Option<String>,
    },
    DisconnectWifi,
}

pub struct NetworkHandle {
    pub state_rx: watch::Receiver<NetworkState>,
    pub cmd_tx: mpsc::UnboundedSender<NetworkCommand>,
}

impl NetworkHandle {
    pub fn toggle_wifi(&self) {
        let _ = self.cmd_tx.send(NetworkCommand::ToggleWifi);
    }
    pub fn request_scan(&self) {
        let _ = self.cmd_tx.send(NetworkCommand::RequestScan);
    }
    pub fn connect(&self, ap_path: String, ssid: String, password: Option<String>) {
        let _ = self.cmd_tx.send(NetworkCommand::Connect {
            ap_path,
            ssid,
            password,
        });
    }
    pub fn disconnect_wifi(&self) {
        let _ = self.cmd_tx.send(NetworkCommand::DisconnectWifi);
    }
}

/// Native `zbus` `org.freedesktop.NetworkManager` client (eliminates all `nmcli` forks).
pub fn spawn_network(rt: &tokio::runtime::Handle) -> NetworkHandle {
    let (state_tx, state_rx) = watch::channel(NetworkState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<NetworkCommand>();

    rt.spawn(async move {
        let Ok(conn) = Connection::system().await else {
            return;
        };

        let mut last = NetworkState::default();
        let mut tick = tokio::time::interval(Duration::from_secs(4));

        loop {
            tokio::select! {
                _ = tick.tick() => {
                    if let Ok(next) = query_network(&conn, last.scanning).await
                        && next != last
                    {
                        last = next.clone();
                        let _ = state_tx.send(next);
                    }
                }
                Some(cmd) = cmd_rx.recv() => {
                    match cmd {
                        NetworkCommand::ToggleWifi => {
                            let _ = toggle_wifi(&conn, !last.wifi_enabled).await;
                        }
                        NetworkCommand::RequestScan => {
                            last.scanning = true;
                            let _ = state_tx.send(last.clone());
                            let _ = request_scan(&conn).await;
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            last.scanning = false;
                        }
                        NetworkCommand::Connect { ap_path, ssid, password } => {
                            let _ = connect_wifi(&conn, &ap_path, &ssid, password.as_deref()).await;
                        }
                        NetworkCommand::DisconnectWifi => {
                            let _ = disconnect_wifi(&conn).await;
                        }
                    }
                    if let Ok(next) = query_network(&conn, last.scanning).await {
                        last = next.clone();
                        let _ = state_tx.send(next);
                    }
                }
            }
        }
    });

    NetworkHandle { state_rx, cmd_tx }
}

async fn find_wifi_device(conn: &Connection) -> zbus::Result<Option<OwnedObjectPath>> {
    let nm = Proxy::new(
        conn,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager",
        "org.freedesktop.NetworkManager",
    )
    .await?;
    let devices: Vec<OwnedObjectPath> = nm.call("GetDevices", &()).await?;
    for dev_path in devices {
        let dev = Proxy::new(
            conn,
            "org.freedesktop.NetworkManager",
            dev_path.as_str(),
            "org.freedesktop.NetworkManager.Device",
        )
        .await?;
        let dev_type: u32 = dev.get_property("DeviceType").await.unwrap_or(0);
        if dev_type == 2 {
            // NM_DEVICE_TYPE_WIFI == 2
            return Ok(Some(dev_path));
        }
    }
    Ok(None)
}

async fn toggle_wifi(conn: &Connection, enabled: bool) -> zbus::Result<()> {
    let nm = Proxy::new(
        conn,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager",
        "org.freedesktop.NetworkManager",
    )
    .await?;
    nm.set_property("WirelessEnabled", enabled).await?;
    Ok(())
}

async fn request_scan(conn: &Connection) -> zbus::Result<()> {
    if let Some(dev_path) = find_wifi_device(conn).await? {
        let wifi = Proxy::new(
            conn,
            "org.freedesktop.NetworkManager",
            dev_path.as_str(),
            "org.freedesktop.NetworkManager.Device.Wireless",
        )
        .await?;
        let opts: HashMap<&str, Value<'_>> = HashMap::new();
        let _: () = wifi.call("RequestScan", &(opts,)).await?;
    }
    Ok(())
}

async fn disconnect_wifi(conn: &Connection) -> zbus::Result<()> {
    if let Some(dev_path) = find_wifi_device(conn).await? {
        let dev = Proxy::new(
            conn,
            "org.freedesktop.NetworkManager",
            dev_path.as_str(),
            "org.freedesktop.NetworkManager.Device",
        )
        .await?;
        let _: () = dev.call("Disconnect", &()).await?;
    }
    Ok(())
}

async fn connect_wifi(
    conn: &Connection,
    ap_path: &str,
    ssid: &str,
    password: Option<&str>,
) -> zbus::Result<()> {
    let Some(dev_path) = find_wifi_device(conn).await? else {
        return Ok(());
    };
    let nm = Proxy::new(
        conn,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager",
        "org.freedesktop.NetworkManager",
    )
    .await?;

    let mut settings: HashMap<&str, HashMap<&str, Value<'_>>> = HashMap::new();
    let mut conn_sec: HashMap<&str, Value<'_>> = HashMap::new();
    conn_sec.insert("id", Value::from(ssid));
    conn_sec.insert("type", Value::from("802-11-wireless"));
    settings.insert("connection", conn_sec);

    let mut wifi_sec: HashMap<&str, Value<'_>> = HashMap::new();
    wifi_sec.insert("ssid", Value::from(ssid.as_bytes().to_vec()));
    settings.insert("802-11-wireless", wifi_sec);

    if let Some(pw) = password
        && !pw.is_empty()
    {
        let mut sec: HashMap<&str, Value<'_>> = HashMap::new();
        sec.insert("key-mgmt", Value::from("wpa-psk"));
        sec.insert("psk", Value::from(pw));
        settings.insert("802-11-wireless-security", sec);
    }

    let ap_obj = zbus::zvariant::ObjectPath::try_from(ap_path)?;
    let _res: (OwnedObjectPath, OwnedObjectPath) = nm
        .call(
            "AddAndActivateConnection",
            &(settings, dev_path.as_ref(), ap_obj),
        )
        .await?;
    Ok(())
}

async fn query_network(conn: &Connection, scanning: bool) -> zbus::Result<NetworkState> {
    let nm = Proxy::new(
        conn,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager",
        "org.freedesktop.NetworkManager",
    )
    .await?;

    let wifi_enabled: bool = nm.get_property("WirelessEnabled").await.unwrap_or(false);
    let devices: Vec<OwnedObjectPath> = nm.call("GetDevices", &()).await.unwrap_or_default();

    let mut has_wifi = false;
    let mut wifi_connected = false;
    let mut ethernet_connected = false;
    let mut active_ssid = String::new();
    let mut wifi_strength = 0u8;
    let mut networks_by_ssid: HashMap<String, WifiNetwork> = HashMap::new();

    for dev_path in devices {
        let Ok(dev) = Proxy::new(
            conn,
            "org.freedesktop.NetworkManager",
            dev_path.as_str(),
            "org.freedesktop.NetworkManager.Device",
        )
        .await
        else {
            continue;
        };
        let dev_type: u32 = dev.get_property("DeviceType").await.unwrap_or(0);
        let state: u32 = dev.get_property("State").await.unwrap_or(0);

        if dev_type == 1 && state == 100 {
            ethernet_connected = true;
        } else if dev_type == 2 {
            has_wifi = true;
            if state == 100 {
                wifi_connected = true;
            }
            let Ok(wifi) = Proxy::new(
                conn,
                "org.freedesktop.NetworkManager",
                dev_path.as_str(),
                "org.freedesktop.NetworkManager.Device.Wireless",
            )
            .await
            else {
                continue;
            };
            let active_ap: Option<OwnedObjectPath> =
                wifi.get_property("ActiveAccessPoint").await.ok();
            let active_ap_str = active_ap
                .as_ref()
                .map(|p| p.as_str().to_string())
                .unwrap_or_default();

            let aps: Vec<OwnedObjectPath> =
                wifi.call("GetAccessPoints", &()).await.unwrap_or_default();
            for ap_path in aps {
                let Ok(ap) = Proxy::new(
                    conn,
                    "org.freedesktop.NetworkManager",
                    ap_path.as_str(),
                    "org.freedesktop.NetworkManager.AccessPoint",
                )
                .await
                else {
                    continue;
                };
                let ssid_bytes: Vec<u8> = ap.get_property("Ssid").await.unwrap_or_default();
                let ssid = String::from_utf8_lossy(&ssid_bytes).trim().to_string();
                if ssid.is_empty() {
                    continue;
                }
                let strength: u8 = ap.get_property("Strength").await.unwrap_or(0);
                let flags: u32 = ap.get_property("Flags").await.unwrap_or(0);
                let wpa: u32 = ap.get_property("WpaFlags").await.unwrap_or(0);
                let rsn: u32 = ap.get_property("RsnFlags").await.unwrap_or(0);
                let secured = (flags & 1) != 0 || wpa != 0 || rsn != 0;
                let is_active = ap_path.as_str() == active_ap_str && wifi_connected;

                if is_active {
                    active_ssid = ssid.clone();
                    wifi_strength = strength;
                }

                networks_by_ssid
                    .entry(ssid.clone())
                    .and_modify(|existing| {
                        if is_active || strength > existing.strength {
                            existing.strength = existing.strength.max(strength);
                            existing.active |= is_active;
                            if is_active {
                                existing.ap_path = ap_path.as_str().to_string();
                            }
                        }
                    })
                    .or_insert(WifiNetwork {
                        ssid,
                        strength,
                        secured,
                        active: is_active,
                        ap_path: ap_path.as_str().to_string(),
                    });
            }
        }
    }

    let mut networks: Vec<WifiNetwork> = networks_by_ssid.into_values().collect();
    networks.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| b.strength.cmp(&a.strength))
            .then_with(|| a.ssid.cmp(&b.ssid))
    });
    networks.truncate(20);

    Ok(NetworkState {
        has_wifi,
        wifi_enabled,
        wifi_connected,
        active_ssid,
        wifi_strength,
        ethernet_connected,
        networks,
        scanning,
    })
}
