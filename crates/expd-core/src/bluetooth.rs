use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, PartialEq)]
pub struct BtDevice {
    pub path: String,
    pub address: String,
    pub name: String,
    pub icon: String,
    pub connected: bool,
    pub paired: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BluetoothState {
    pub available: bool,
    pub powered: bool,
    pub discovering: bool,
    pub connected_name: String,
    pub devices: Vec<BtDevice>,
}

#[derive(Debug, Clone)]
pub enum BluetoothCommand {
    TogglePower,
    SetDiscovery(bool),
    Connect(String),
    Disconnect(String),
}

pub struct BluetoothHandle {
    pub state_rx: watch::Receiver<BluetoothState>,
    pub cmd_tx: mpsc::UnboundedSender<BluetoothCommand>,
}

impl BluetoothHandle {
    pub fn toggle_power(&self) {
        let _ = self.cmd_tx.send(BluetoothCommand::TogglePower);
    }
    pub fn set_discovery(&self, on: bool) {
        let _ = self.cmd_tx.send(BluetoothCommand::SetDiscovery(on));
    }
    pub fn connect(&self, path: String) {
        let _ = self.cmd_tx.send(BluetoothCommand::Connect(path));
    }
    pub fn disconnect(&self, path: String) {
        let _ = self.cmd_tx.send(BluetoothCommand::Disconnect(path));
    }
}

type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

/// Native `zbus` `org.bluez` ObjectManager client (eliminates all `bluetoothctl` forks).
pub fn spawn_bluetooth(rt: &tokio::runtime::Handle) -> BluetoothHandle {
    let (state_tx, state_rx) = watch::channel(BluetoothState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<BluetoothCommand>();

    rt.spawn(async move {
        let Ok(conn) = Connection::system().await else {
            return;
        };

        let mut last = BluetoothState::default();
        let mut adapter_path = String::new();
        let mut tick = tokio::time::interval(Duration::from_secs(4));

        loop {
            tokio::select! {
                _ = tick.tick() => {
                    if let Ok((ap, next)) = query_bluez(&conn).await {
                        adapter_path = ap;
                        if next != last {
                            last = next.clone();
                            let _ = state_tx.send(next);
                        }
                    }
                }
                Some(cmd) = cmd_rx.recv() => {
                    match cmd {
                        BluetoothCommand::TogglePower => {
                            if !adapter_path.is_empty()
                                && let Ok(p) = Proxy::new(
                                    &conn,
                                    "org.bluez",
                                    adapter_path.as_str(),
                                    "org.bluez.Adapter1",
                                )
                                .await
                            {
                                let _ = p.set_property("Powered", !last.powered).await;
                            }
                        }
                        BluetoothCommand::SetDiscovery(on) => {
                            if !adapter_path.is_empty()
                                && let Ok(p) = Proxy::new(
                                    &conn,
                                    "org.bluez",
                                    adapter_path.as_str(),
                                    "org.bluez.Adapter1",
                                )
                                .await
                            {
                                let method = if on { "StartDiscovery" } else { "StopDiscovery" };
                                let _: zbus::Result<()> = p.call(method, &()).await;
                            }
                        }
                        BluetoothCommand::Connect(dev_path) => {
                            if let Ok(p) = Proxy::new(
                                &conn,
                                "org.bluez",
                                dev_path.as_str(),
                                "org.bluez.Device1",
                            )
                            .await
                            {
                                let _: zbus::Result<()> = p.call("Connect", &()).await;
                            }
                        }
                        BluetoothCommand::Disconnect(dev_path) => {
                            if let Ok(p) = Proxy::new(
                                &conn,
                                "org.bluez",
                                dev_path.as_str(),
                                "org.bluez.Device1",
                            )
                            .await
                            {
                                let _: zbus::Result<()> = p.call("Disconnect", &()).await;
                            }
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    if let Ok((ap, next)) = query_bluez(&conn).await {
                        adapter_path = ap;
                        last = next.clone();
                        let _ = state_tx.send(next);
                    }
                }
            }
        }
    });

    BluetoothHandle { state_rx, cmd_tx }
}

async fn query_bluez(conn: &Connection) -> zbus::Result<(String, BluetoothState)> {
    let om = Proxy::new(
        conn,
        "org.bluez",
        "/",
        "org.freedesktop.DBus.ObjectManager",
    )
    .await?;
    let objects: ManagedObjects = om.call("GetManagedObjects", &()).await?;

    let mut adapter_path = String::new();
    let mut powered = false;
    let mut discovering = false;
    let mut devices = Vec::new();

    for (path, ifaces) in &objects {
        if let Some(ad) = ifaces.get("org.bluez.Adapter1") {
            if adapter_path.is_empty() {
                adapter_path = path.as_str().to_string();
                powered = get_bool(ad, "Powered");
                discovering = get_bool(ad, "Discovering");
            }
        }
        if let Some(dev) = ifaces.get("org.bluez.Device1") {
            let name = get_str(dev, "Alias")
                .or_else(|| get_str(dev, "Name"))
                .unwrap_or_default();
            let address = get_str(dev, "Address").unwrap_or_default();
            if name.is_empty() && address.is_empty() {
                continue;
            }
            let connected = get_bool(dev, "Connected");
            let paired = get_bool(dev, "Paired");
            if !paired && !connected && name.is_empty() {
                continue;
            }
            devices.push(BtDevice {
                path: path.as_str().to_string(),
                address,
                name: if name.is_empty() {
                    "Unknown Device".into()
                } else {
                    name
                },
                icon: get_str(dev, "Icon").unwrap_or_else(|| "bluetooth".into()),
                connected,
                paired,
            });
        }
    }

    devices.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| b.paired.cmp(&a.paired))
            .then_with(|| a.name.cmp(&b.name))
    });

    let connected_name = devices
        .iter()
        .find(|d| d.connected)
        .map(|d| d.name.clone())
        .unwrap_or_default();

    Ok((
        adapter_path.clone(),
        BluetoothState {
            available: !adapter_path.is_empty(),
            powered,
            discovering,
            connected_name,
            devices,
        },
    ))
}

fn get_bool(map: &HashMap<String, OwnedValue>, key: &str) -> bool {
    map.get(key)
        .map(|v| matches!(&**v, Value::Bool(true)))
        .unwrap_or(false)
}

fn get_str(map: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    map.get(key).and_then(|v| match &**v {
        Value::Str(s) => Some(s.as_str().to_string()),
        _ => None,
    })
}
