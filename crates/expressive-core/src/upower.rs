use std::time::Duration;
use tokio::sync::watch;
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, PartialEq)]
pub struct BatteryState {
    pub has_battery: bool,
    pub percent: u32,
    pub charging: bool,
    pub full: bool,
}

impl Default for BatteryState {
    fn default() -> Self {
        Self {
            has_battery: false,
            percent: 100,
            charging: false,
            full: false,
        }
    }
}

/// Native `zbus` `org.freedesktop.UPower` DisplayDevice battery monitor.
pub fn spawn_upower(rt: &tokio::runtime::Handle) -> watch::Receiver<BatteryState> {
    let (tx, rx) = watch::channel(BatteryState::default());

    rt.spawn(async move {
        let Ok(conn) = Connection::system().await else {
            return;
        };
        let Ok(proxy) = Proxy::new(
            &conn,
            "org.freedesktop.UPower",
            "/org/freedesktop/UPower/devices/DisplayDevice",
            "org.freedesktop.UPower.Device",
        )
        .await
        else {
            return;
        };

        let mut last = BatteryState::default();
        let mut tick = tokio::time::interval(Duration::from_secs(4));

        loop {
            tick.tick().await;
            let dev_type: u32 = proxy.get_property("Type").await.unwrap_or(0);
            let is_present: bool = proxy.get_property("IsPresent").await.unwrap_or(false);
            let pct: f64 = proxy.get_property("Percentage").await.unwrap_or(100.0);
            let state: u32 = proxy.get_property("State").await.unwrap_or(0);
            // UPower DeviceType::Battery == 2; State::Charging == 1, FullyCharged == 4
            let next = BatteryState {
                has_battery: dev_type == 2 && is_present,
                percent: pct.round().clamp(0.0, 100.0) as u32,
                charging: state == 1 || state == 4,
                full: state == 4,
            };
            if next != last {
                last = next.clone();
                let _ = tx.send(next);
            }
        }
    });

    rx
}
