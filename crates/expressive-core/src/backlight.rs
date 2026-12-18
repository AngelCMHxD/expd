use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, PartialEq)]
pub struct BacklightState {
    pub available: bool,
    pub device: String,
    /// Normalized `[0.0, 1.0]`.
    pub brightness: f64,
    pub max_brightness: u32,
}

impl Default for BacklightState {
    fn default() -> Self {
        Self {
            available: false,
            device: String::new(),
            brightness: 1.0,
            max_brightness: 100,
        }
    }
}

pub struct BacklightHandle {
    pub state_rx: watch::Receiver<BacklightState>,
    cmd_tx: mpsc::UnboundedSender<f64>,
}

impl BacklightHandle {
    pub fn set_brightness(&self, frac: f64) {
        let _ = self.cmd_tx.send(frac.clamp(0.01, 1.0));
    }
}

fn find_backlight_dir() -> Option<(String, PathBuf)> {
    let entries = std::fs::read_dir("/sys/class/backlight").ok()?;
    let mut dirs: Vec<(String, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
        .collect();
    dirs.sort_by(|a, b| a.0.cmp(&b.0));
    dirs.into_iter().next()
}

fn read_u32(path: &Path) -> Option<u32> {
    std::fs::read_to_string(path)
        .ok()?
        .trim()
        .parse::<u32>()
        .ok()
}

fn read_state(device: &str, dir: &Path) -> BacklightState {
    let max = read_u32(&dir.join("max_brightness")).unwrap_or(100).max(1);
    let cur = read_u32(&dir.join("brightness")).unwrap_or(max);
    BacklightState {
        available: true,
        device: device.to_string(),
        brightness: (cur as f64 / max as f64).clamp(0.0, 1.0),
        max_brightness: max,
    }
}

/// Native sysfs backlight watcher + `org.freedesktop.login1.Session.SetBrightness` writer.
/// Replaces `udevadm monitor` (6 MB RSS) and `brightnessctl` CLI forks completely.
pub fn spawn_backlight(rt: &tokio::runtime::Handle) -> BacklightHandle {
    let initial = find_backlight_dir()
        .map(|(dev, dir)| read_state(&dev, &dir))
        .unwrap_or_default();
    let (state_tx, state_rx) = watch::channel(initial.clone());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<f64>();

    rt.spawn(async move {
        let Some((device, dir)) = find_backlight_dir() else {
            return;
        };

        let sys_conn = Connection::system().await.ok();
        let mut last = initial;
        let mut tick = tokio::time::interval(Duration::from_millis(250));

        loop {
            tokio::select! {
                _ = tick.tick() => {
                    let cur = read_state(&device, &dir);
                    if (cur.brightness - last.brightness).abs() > 0.002 {
                        last = cur.clone();
                        let _ = state_tx.send(cur);
                    }
                }
                Some(frac) = cmd_rx.recv() => {
                    // Coalesce rapid slider drags to the latest target value
                    let mut target = frac;
                    while let Ok(newer) = cmd_rx.try_recv() {
                        target = newer;
                    }
                    let raw_val = ((target * last.max_brightness as f64).round() as u32)
                        .clamp(1, last.max_brightness);
                    if let Some(ref conn) = sys_conn {
                        let _ = set_via_logind(conn, &device, raw_val).await;
                    } else {
                        let _ = std::fs::write(dir.join("brightness"), raw_val.to_string());
                    }
                    let cur = read_state(&device, &dir);
                    last = cur.clone();
                    let _ = state_tx.send(cur);
                }
            }
        }
    });

    BacklightHandle { state_rx, cmd_tx }
}

async fn set_via_logind(conn: &Connection, device: &str, value: u32) -> zbus::Result<()> {
    let proxy = Proxy::new(
        conn,
        "org.freedesktop.login1",
        "/org/freedesktop/login1/session/auto",
        "org.freedesktop.login1.Session",
    )
    .await?;
    let _: () = proxy
        .call("SetBrightness", &("backlight", device, value))
        .await?;
    Ok(())
}
