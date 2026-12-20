use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, watch};
use zbus::export::ordered_stream::OrderedStreamExt;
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

async fn read_battery_state(proxy: &Proxy<'_>) -> BatteryState {
    let dev_type: u32 = proxy.get_property("Type").await.unwrap_or(0);
    let is_present: bool = proxy.get_property("IsPresent").await.unwrap_or(false);
    let pct: f64 = proxy.get_property("Percentage").await.unwrap_or(100.0);
    let state: u32 = proxy.get_property("State").await.unwrap_or(0);
    // UPower DeviceType::Battery == 2; State::Charging == 1, FullyCharged == 4
    BatteryState {
        has_battery: dev_type == 2 && is_present,
        percent: pct.round().clamp(0.0, 100.0) as u32,
        charging: state == 1 || state == 4,
        full: state == 4,
    }
}

/// Native event-driven `zbus` `org.freedesktop.UPower` DisplayDevice battery monitor.
///
/// Subscribes to `PropertiesChanged` on both `DisplayDevice` and `/org/freedesktop/UPower`
/// so charger plug/unplug events reflect immediately with near-zero idle CPU usage.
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

        let notify = Arc::new(Notify::new());

        // Watch DisplayDevice PropertiesChanged (State, Percentage, IsPresent, ...)
        {
            let conn_d = conn.clone();
            let n = Arc::clone(&notify);
            tokio::spawn(async move {
                if let Ok(props) = Proxy::new(
                    &conn_d,
                    "org.freedesktop.UPower",
                    "/org/freedesktop/UPower/devices/DisplayDevice",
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

        // Watch UPower daemon PropertiesChanged (OnBattery flips immediately on AC plug/unplug)
        {
            let conn_u = conn.clone();
            let n = Arc::clone(&notify);
            tokio::spawn(async move {
                if let Ok(props) = Proxy::new(
                    &conn_u,
                    "org.freedesktop.UPower",
                    "/org/freedesktop/UPower",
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

        // Initial read right away so the bar has accurate battery/charging state at startup.
        let mut last = read_battery_state(&proxy).await;
        let _ = tx.send(last.clone());

        // Slow safety fallback (60s) in case a D-Bus signal is ever missed.
        let mut fallback_tick = tokio::time::interval(Duration::from_secs(60));
        fallback_tick.tick().await; // consume immediate first tick

        loop {
            tokio::select! {
                _ = notify.notified() => {}
                _ = fallback_tick.tick() => {}
            }
            let next = read_battery_state(&proxy).await;
            if next != last {
                last = next.clone();
                let _ = tx.send(next);
            }
        }
    });

    rx
}
