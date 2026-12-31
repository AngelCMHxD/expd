use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, PartialEq)]
pub struct WifiNetwork {
    pub ssid: String,
    pub strength: u8,
    pub secured: bool,
    pub active: bool,
    pub known: bool,
    pub ap_path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EthernetDevice {
    pub device: String,
    pub path: String,
    pub connection: String,
    pub state: String,
    pub connected: bool,
    pub bus: String,
    pub ip: String,
    pub speed: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetworkState {
    pub has_wifi: bool,
    pub wifi_enabled: bool,
    pub wifi_connected: bool,
    pub active_ssid: String,
    pub wifi_strength: u8,
    pub ethernet_connected: bool,
    pub ethernet_devices: Vec<EthernetDevice>,
    pub networks: Vec<WifiNetwork>,
    pub scanning: bool,
    pub hotspot_active: bool,
    pub hotspot_ssid: String,
    pub hotspot_password: String,
    pub connecting_ssid: String,
    pub status_msg: String,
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
    StartHotspot {
        ssid: Option<String>,
        password: Option<String>,
    },
    StopHotspot,
    ToggleEthernet {
        device: String,
        connected: bool,
    },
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
    pub fn start_hotspot(&self, ssid: Option<String>, password: Option<String>) {
        let _ = self.cmd_tx.send(NetworkCommand::StartHotspot { ssid, password });
    }
    pub fn stop_hotspot(&self) {
        let _ = self.cmd_tx.send(NetworkCommand::StopHotspot);
    }
    pub fn toggle_ethernet(&self, device: String, connected: bool) {
        let _ = self.cmd_tx.send(NetworkCommand::ToggleEthernet { device, connected });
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
        let mut connecting_since: Option<std::time::Instant> = None;
        let mut tick = tokio::time::interval(Duration::from_secs(4));

        loop {
            tokio::select! {
                _ = tick.tick() => {
                    if let Ok(mut next) = query_network(&conn, last.scanning).await {
                        if !last.connecting_ssid.is_empty() {
                            let timed_out = connecting_since
                                .is_some_and(|t| t.elapsed() > Duration::from_secs(20));
                            let connected_to_target = next.wifi_connected
                                && next.active_ssid == last.connecting_ssid;
                            if connected_to_target || timed_out {
                                last.connecting_ssid.clear();
                                connecting_since = None;
                            } else {
                                next.connecting_ssid = last.connecting_ssid.clone();
                            }
                        }
                        next.status_msg = last.status_msg.clone();
                        if next.hotspot_active && next.hotspot_password.is_empty() && !last.hotspot_password.is_empty() {
                            next.hotspot_password = last.hotspot_password.clone();
                        }
                        if next != last {
                            last = next.clone();
                            let _ = state_tx.send(next);
                        }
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
                            last.connecting_ssid = ssid.clone();
                            connecting_since = Some(std::time::Instant::now());
                            last.status_msg.clear();
                            let _ = state_tx.send(last.clone());
                            if let Err(err) = connect_wifi(&conn, &ap_path, &ssid, password.as_deref()).await {
                                last.status_msg = format!("Failed to connect to {ssid}: {err}");
                                last.connecting_ssid.clear();
                                connecting_since = None;
                            }
                        }
                        NetworkCommand::DisconnectWifi => {
                            last.status_msg.clear();
                            last.connecting_ssid.clear();
                            connecting_since = None;
                            let _ = disconnect_wifi(&conn).await;
                        }
                        NetworkCommand::StartHotspot { ssid, password } => {
                            last.status_msg.clear();
                            match start_hotspot(&conn, ssid.as_deref(), password.as_deref()).await {
                                Ok((hs_ssid, hs_pw)) => {
                                    last.hotspot_active = true;
                                    last.hotspot_ssid = hs_ssid;
                                    last.hotspot_password = hs_pw;
                                }
                                Err(err) => {
                                    last.status_msg = format!("Hotspot failed: {err}");
                                }
                            }
                        }
                        NetworkCommand::StopHotspot => {
                            last.status_msg.clear();
                            let _ = stop_hotspot(&conn).await;
                            last.hotspot_active = false;
                            last.hotspot_ssid.clear();
                            last.hotspot_password.clear();
                        }
                        NetworkCommand::ToggleEthernet { device, connected } => {
                            last.status_msg.clear();
                            if let Err(err) = toggle_ethernet(&conn, &device, connected).await {
                                last.status_msg = format!("Ethernet {device} failed: {err}");
                            }
                        }
                    }
                    if let Ok(mut next) = query_network(&conn, last.scanning).await {
                        if !last.connecting_ssid.is_empty()
                            && next.wifi_connected
                            && next.active_ssid == last.connecting_ssid
                        {
                            last.connecting_ssid.clear();
                            connecting_since = None;
                        }
                        next.connecting_ssid = last.connecting_ssid.clone();
                        next.status_msg = last.status_msg.clone();
                        if next.hotspot_active && next.hotspot_password.is_empty() && !last.hotspot_password.is_empty() {
                            next.hotspot_password = last.hotspot_password.clone();
                        }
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

fn nm_device_state_label(state: u32) -> &'static str {
    match state {
        10 => "unmanaged",
        20 => "unavailable",
        30 => "disconnected",
        40..=90 => "connecting",
        100 => "connected",
        110 => "disconnecting",
        120 => "failed",
        _ => "unknown",
    }
}

fn detect_net_bus(interface: &str) -> String {
    let sys_dev = format!("/sys/class/net/{interface}/device");
    if let Ok(canon) = std::fs::canonicalize(&sys_dev) {
        if canon.to_string_lossy().to_ascii_lowercase().contains("usb") {
            return "USB".to_string();
        }
    }
    "PCI".to_string()
}

fn read_sys_speed(interface: &str) -> u32 {
    let path = format!("/sys/class/net/{interface}/speed");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .filter(|&v| v > 0)
        .map(|v| v as u32)
        .unwrap_or(0)
}

async fn toggle_ethernet(conn: &Connection, interface: &str, currently_connected: bool) -> zbus::Result<()> {
    let nm = Proxy::new(
        conn,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager",
        "org.freedesktop.NetworkManager",
    )
    .await?;
    let devices: Vec<OwnedObjectPath> = nm.call("GetDevices", &()).await?;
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
        let iface: String = dev.get_property("Interface").await.unwrap_or_default();
        if iface != interface {
            continue;
        }
        if currently_connected {
            let _: () = dev.call("Disconnect", &()).await?;
        } else {
            let avail: Vec<OwnedObjectPath> = dev
                .get_property("AvailableConnections")
                .await
                .unwrap_or_default();
            let root = ObjectPath::try_from("/").unwrap();
            let conn_ref = avail
                .first()
                .map(|p| ObjectPath::from(p.as_ref()))
                .unwrap_or_else(|| root.clone());
            let dev_ref = ObjectPath::from(dev_path.as_ref());
            let _: OwnedObjectPath = nm
                .call("ActivateConnection", &(conn_ref, dev_ref, root))
                .await?;
        }
        break;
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

async fn saved_wifi_connections(conn: &Connection) -> HashMap<String, OwnedObjectPath> {
    let mut map = HashMap::new();
    let Ok(settings) = Proxy::new(
        conn,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager/Settings",
        "org.freedesktop.NetworkManager.Settings",
    )
    .await
    else {
        return map;
    };
    let Ok(conns) = settings
        .call::<_, _, Vec<OwnedObjectPath>>("ListConnections", &())
        .await
    else {
        return map;
    };
    for c_path in conns {
        let Ok(c_proxy) = Proxy::new(
            conn,
            "org.freedesktop.NetworkManager",
            c_path.as_str(),
            "org.freedesktop.NetworkManager.Settings.Connection",
        )
        .await
        else {
            continue;
        };
        let Ok(data) = c_proxy
            .call::<_, _, HashMap<String, HashMap<String, zbus::zvariant::OwnedValue>>>(
                "GetSettings",
                &(),
            )
            .await
        else {
            continue;
        };
        let Some(wifi_sec) = data.get("802-11-wireless") else {
            continue;
        };
        // Skip AP/hotspot profiles when matching client Wi-Fi networks
        if let Some(mode_val) = wifi_sec.get("mode")
            && let Ok(mode) = String::try_from(mode_val.clone())
            && mode == "ap"
        {
            continue;
        }
        if let Some(ssid_val) = wifi_sec.get("ssid")
            && let Ok(bytes) = Vec::<u8>::try_from(ssid_val.clone())
        {
            let ssid = String::from_utf8_lossy(&bytes).trim().to_string();
            if !ssid.is_empty() {
                map.entry(ssid).or_insert(c_path);
            }
        }
    }
    map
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

    let ap_obj = zbus::zvariant::ObjectPath::try_from(ap_path)?;
    let has_new_pw = password.is_some_and(|pw| !pw.is_empty());

    // Prefer activating an existing saved profile so known networks don't re-prompt for password.
    if !has_new_pw {
        let saved = saved_wifi_connections(conn).await;
        if let Some(conn_path) = saved.get(ssid) {
            let _active: OwnedObjectPath = nm
                .call(
                    "ActivateConnection",
                    &(conn_path.as_ref(), dev_path.as_ref(), ap_obj),
                )
                .await?;
            return Ok(());
        }
    }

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

    let _res: (OwnedObjectPath, OwnedObjectPath) = nm
        .call(
            "AddAndActivateConnection",
            &(settings, dev_path.as_ref(), ap_obj),
        )
        .await?;
    Ok(())
}

async fn start_hotspot(
    conn: &Connection,
    ssid_opt: Option<&str>,
    password_opt: Option<&str>,
) -> zbus::Result<(String, String)> {
    let Some(dev_path) = find_wifi_device(conn).await? else {
        return Err(zbus::Error::Failure("No Wi-Fi device found".into()));
    };
    let nm = Proxy::new(
        conn,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager",
        "org.freedesktop.NetworkManager",
    )
    .await?;

    let ssid = ssid_opt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| "expd-hotspot".to_string());
    let pw = password_opt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_default();

    let mut settings: HashMap<&str, HashMap<&str, Value<'_>>> = HashMap::new();
    let mut conn_sec: HashMap<&str, Value<'_>> = HashMap::new();
    conn_sec.insert("id", Value::from("expd-hotspot"));
    conn_sec.insert("type", Value::from("802-11-wireless"));
    conn_sec.insert("autoconnect", Value::from(false));
    settings.insert("connection", conn_sec);

    let mut wifi_sec: HashMap<&str, Value<'_>> = HashMap::new();
    wifi_sec.insert("ssid", Value::from(ssid.as_bytes().to_vec()));
    wifi_sec.insert("mode", Value::from("ap"));
    settings.insert("802-11-wireless", wifi_sec);

    if pw.len() >= 8 {
        let mut sec: HashMap<&str, Value<'_>> = HashMap::new();
        sec.insert("key-mgmt", Value::from("wpa-psk"));
        sec.insert("psk", Value::from(pw.as_str()));
        settings.insert("802-11-wireless-security", sec);
    }

    let mut ipv4: HashMap<&str, Value<'_>> = HashMap::new();
    ipv4.insert("method", Value::from("shared"));
    settings.insert("ipv4", ipv4);

    let mut ipv6: HashMap<&str, Value<'_>> = HashMap::new();
    ipv6.insert("method", Value::from("ignore"));
    settings.insert("ipv6", ipv6);

    let root = zbus::zvariant::ObjectPath::try_from("/")?;
    // Reuse an existing "expd-hotspot" NM connection profile instead of accumulating duplicates.
    if let Some(existing_path) = find_connection_by_id(conn, "expd-hotspot").await {
        if let Ok(conn_proxy) = Proxy::new(
            conn,
            "org.freedesktop.NetworkManager",
            existing_path.as_str(),
            "org.freedesktop.NetworkManager.Settings.Connection",
        )
        .await
        {
            let _ = conn_proxy.call::<_, _, ()>("Update", &(settings,)).await;
            let _res: OwnedObjectPath = nm
                .call(
                    "ActivateConnection",
                    &(existing_path.as_ref(), dev_path.as_ref(), root),
                )
                .await?;
            return Ok((ssid, if pw.len() >= 8 { pw } else { String::new() }));
        }
    }

    let _res: (OwnedObjectPath, OwnedObjectPath) = nm
        .call("AddAndActivateConnection", &(settings, dev_path.as_ref(), root))
        .await?;

    Ok((ssid, if pw.len() >= 8 { pw } else { String::new() }))
}

async fn find_connection_by_id(conn: &Connection, target_id: &str) -> Option<OwnedObjectPath> {
    let settings_mgr = Proxy::new(
        conn,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager/Settings",
        "org.freedesktop.NetworkManager.Settings",
    )
    .await
    .ok()?;
    let paths: Vec<OwnedObjectPath> = settings_mgr.call("ListConnections", &()).await.ok()?;
    for p in paths {
        let Ok(cp) = Proxy::new(
            conn,
            "org.freedesktop.NetworkManager",
            p.as_str(),
            "org.freedesktop.NetworkManager.Settings.Connection",
        )
        .await
        else {
            continue;
        };
        let Ok(cfg) = cp
            .call::<_, _, HashMap<String, HashMap<String, zbus::zvariant::OwnedValue>>>(
                "GetSettings",
                &(),
            )
            .await
        else {
            continue;
        };
        let id = cfg
            .get("connection")
            .and_then(|c| c.get("id"))
            .and_then(|v| match &**v {
                Value::Str(s) => Some(s.as_str()),
                _ => None,
            });
        if id == Some(target_id) {
            return Some(p);
        }
    }
    None
}

async fn stop_hotspot(conn: &Connection) -> zbus::Result<()> {
    disconnect_wifi(conn).await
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
    let saved_map = saved_wifi_connections(conn).await;

    let mut has_wifi = false;
    let mut wifi_connected = false;
    let mut ethernet_connected = false;
    let mut ethernet_devices: Vec<EthernetDevice> = Vec::new();
    let mut active_ssid = String::new();
    let mut wifi_strength = 0u8;
    let mut hotspot_active = false;
    let mut hotspot_ssid = String::new();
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

        if dev_type == 1 {
            let interface: String = dev.get_property("Interface").await.unwrap_or_default();
            if !interface.is_empty() {
                let is_connected = state == 100;
                if is_connected {
                    ethernet_connected = true;
                }
                let mut connection_name = String::new();
                if let Ok(ac_path) = dev.get_property::<OwnedObjectPath>("ActiveConnection").await {
                    if ac_path.as_str() != "/" && !ac_path.as_str().is_empty() {
                        if let Ok(ac) = Proxy::new(
                            conn,
                            "org.freedesktop.NetworkManager",
                            ac_path.as_str(),
                            "org.freedesktop.NetworkManager.Connection.Active",
                        )
                        .await
                        {
                            connection_name = ac.get_property("Id").await.unwrap_or_default();
                        }
                    }
                }
                let mut ip = String::new();
                if let Ok(ip4_path) = dev.get_property::<OwnedObjectPath>("Ip4Config").await {
                    if ip4_path.as_str() != "/" && !ip4_path.as_str().is_empty() {
                        if let Ok(ip4) = Proxy::new(
                            conn,
                            "org.freedesktop.NetworkManager",
                            ip4_path.as_str(),
                            "org.freedesktop.NetworkManager.IP4Config",
                        )
                        .await
                        {
                            if let Ok(addr_data) = ip4
                                .get_property::<Vec<HashMap<String, OwnedValue>>>("AddressData")
                                .await
                            {
                                if let Some(first) = addr_data.first() {
                                    if let Some(val) = first.get("address") {
                                        if let Ok(s) = <&str>::try_from(val) {
                                            ip = s.to_string();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                let mut speed_mbps: u32 = 0;
                if let Ok(wired) = Proxy::new(
                    conn,
                    "org.freedesktop.NetworkManager",
                    dev_path.as_str(),
                    "org.freedesktop.NetworkManager.Device.Wired",
                )
                .await
                {
                    speed_mbps = wired.get_property("Speed").await.unwrap_or(0);
                }
                if speed_mbps == 0 {
                    speed_mbps = read_sys_speed(&interface);
                }
                let speed = if speed_mbps > 0 {
                    format!("{speed_mbps} Mbps")
                } else {
                    String::new()
                };
                let bus = detect_net_bus(&interface);
                ethernet_devices.push(EthernetDevice {
                    device: interface,
                    path: dev_path.as_str().to_string(),
                    connection: connection_name,
                    state: nm_device_state_label(state).to_string(),
                    connected: is_connected,
                    bus,
                    ip,
                    speed,
                });
            }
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

            // Check if the Wi-Fi device is currently in AP (hotspot) mode (NM_802_11_MODE_AP == 3)
            let mode: u32 = wifi.get_property("Mode").await.unwrap_or(0);
            if mode == 3 && state == 100 {
                hotspot_active = true;
                if !active_ap_str.is_empty()
                    && active_ap_str != "/"
                    && let Ok(ap) = Proxy::new(
                        conn,
                        "org.freedesktop.NetworkManager",
                        active_ap_str.as_str(),
                        "org.freedesktop.NetworkManager.AccessPoint",
                    )
                    .await
                    && let Ok(ssid_bytes) = ap.get_property::<Vec<u8>>("Ssid").await
                {
                    hotspot_ssid = String::from_utf8_lossy(&ssid_bytes).trim().to_string();
                }
            }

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

                let is_known = saved_map.contains_key(&ssid);
                networks_by_ssid
                    .entry(ssid.clone())
                    .and_modify(|existing| {
                        if is_active || strength > existing.strength {
                            existing.strength = existing.strength.max(strength);
                            existing.active |= is_active;
                            existing.known |= is_known;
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
                        known: is_known,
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

    ethernet_devices.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| a.device.cmp(&b.device))
    });

    Ok(NetworkState {
        has_wifi,
        wifi_enabled,
        wifi_connected,
        active_ssid,
        wifi_strength,
        ethernet_connected,
        ethernet_devices,
        networks,
        scanning,
        hotspot_active,
        hotspot_ssid,
        hotspot_password: String::new(),
        connecting_ssid: String::new(),
        status_msg: String::new(),
    })
}
