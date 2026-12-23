//! Always-on system monitor sampler (CPU, GPU, memory, swap, disk, network, load, uptime).
//!
//! Sampling starts with the shell so the rolling 60-sample history is always ready when the UI
//! opens the System page. Samples are only *shipped* to the UI while it is viewing them
//! (`SysMonHandle::set_viewing(true)`); the rest of the time they just update a tiny ring buffer.

use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_SAMPLES: usize = 60;
const FIRST_SAMPLE_DELAY: Duration = Duration::from_millis(350);
const SAMPLE_INTERVAL: Duration = Duration::from_millis(1500);

type Emit = Arc<dyn Fn(Value) + Send + Sync + 'static>;

pub struct SysMonHandle {
    viewing: AtomicBool,
    widgets_viewing: AtomicBool,
    latest: Mutex<Option<Value>>,
    emit: Emit,
}

impl SysMonHandle {
    /// Tell the sampler whether the UI is currently showing the monitor. When it starts
    /// viewing, the latest snapshot (with full history) is pushed immediately.
    pub fn set_viewing(&self, on: bool) {
        self.viewing.store(on, Ordering::Relaxed);
        if on && let Some(v) = self.latest.lock().unwrap().clone() {
            (self.emit)(v);
        }
    }

    /// Independent viewing flag for desktop widgets so closing Quick Settings never
    /// pauses live updates on visible System Monitor / Storage & RAM widgets.
    pub fn set_widgets_viewing(&self, on: bool) {
        self.widgets_viewing.store(on, Ordering::Relaxed);
        if on && let Some(v) = self.latest.lock().unwrap().clone() {
            (self.emit)(v);
        }
    }
}

pub fn spawn_sysmon(
    rt: &tokio::runtime::Handle,
    emit: impl Fn(Value) + Send + Sync + 'static,
) -> Arc<SysMonHandle> {
    let handle = Arc::new(SysMonHandle {
        viewing: AtomicBool::new(false),
        widgets_viewing: AtomicBool::new(false),
        latest: Mutex::new(None),
        emit: Arc::new(emit),
    });
    let h = Arc::clone(&handle);
    rt.spawn(async move {
        let info = tokio::task::spawn_blocking(read_static_info)
            .await
            .unwrap_or_else(|_| json!({}));
        let mut sampler = Sampler::new();
        let mut delay = FIRST_SAMPLE_DELAY;
        loop {
            tokio::time::sleep(delay).await;
            delay = SAMPLE_INTERVAL;
            let mut payload = sampler.sample();
            if let (Some(obj), Some(extra)) = (payload.as_object_mut(), info.as_object()) {
                for (k, v) in extra {
                    obj.insert(k.clone(), v.clone());
                }
            }
            *h.latest.lock().unwrap() = Some(payload.clone());
            if h.viewing.load(Ordering::Relaxed) || h.widgets_viewing.load(Ordering::Relaxed) {
                (h.emit)(payload);
            }
        }
    });
    handle
}

// ───────────────────────────── static info ─────────────────────────────

fn read_static_info() -> Value {
    let mut cpu = String::from("CPU");
    if let Ok(raw) = std::fs::read_to_string("/proc/cpuinfo") {
        for l in raw.lines() {
            if l.starts_with("model name")
                && let Some((_, v)) = l.split_once(':')
            {
                cpu = v.trim().to_string();
                break;
            }
        }
    }

    let mut os = String::from("Linux");
    if let Ok(raw) = std::fs::read_to_string("/etc/os-release") {
        let mut pretty = None;
        let mut name = None;
        for l in raw.lines() {
            if let Some((k, v)) = l.split_once('=') {
                let v = v.trim().trim_matches('"').to_string();
                match k {
                    "PRETTY_NAME" => pretty = Some(v),
                    "NAME" => name = Some(v),
                    _ => {}
                }
            }
        }
        if let Some(p) = pretty.or(name) {
            os = p;
        }
    }

    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| format!("Linux {}", s.trim()))
        .unwrap_or_default();

    let compositor = std::env::var("XDG_CURRENT_DESKTOP")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Wayland".to_string());

    json!({
        "cpuModel": cpu,
        "gpuModel": read_gpu_model(),
        "osName": os,
        "kernelVersion": kernel,
        "compositorName": compositor,
    })
}

fn read_gpu_model() -> String {
    let Ok(out) = std::process::Command::new("lspci")
        .stderr(std::process::Stdio::null())
        .output()
    else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    for l in text.lines() {
        if l.contains("VGA compatible controller")
            || l.contains("3D controller")
            || l.contains("Display controller")
        {
            let desc = l.splitn(3, ':').last().unwrap_or("").trim();
            if let (Some(a), Some(b)) = (desc.find('['), desc.rfind(']'))
                && b > a
            {
                let inner = &desc[a + 1..b];
                return if desc.contains("AMD") && !inner.contains("AMD") {
                    format!("AMD {inner}")
                } else {
                    inner.to_string()
                };
            }
            return desc.split('(').next().unwrap_or("").trim().to_string();
        }
    }
    String::new()
}

// ───────────────────────────── live sampling ─────────────────────────────

struct Sampler {
    prev_cpu: Option<(u64, u64)>,
    prev_net: Option<(u64, u64, Instant)>,
    cpu_pct: f64,
    rx_kbps: f64,
    tx_kbps: f64,
    cpu_hist: VecDeque<f64>,
    temp_hist: VecDeque<f64>,
    gpu_hist: VecDeque<f64>,
    gpu_temp_hist: VecDeque<f64>,
    mem_hist: VecDeque<f64>,
    rx_hist: VecDeque<f64>,
    tx_hist: VecDeque<f64>,
}

fn push(h: &mut VecDeque<f64>, v: f64) {
    h.push_back(v);
    while h.len() > MAX_SAMPLES {
        h.pop_front();
    }
}

fn hist_json(h: &VecDeque<f64>) -> Value {
    Value::Array(h.iter().map(|v| json!(v)).collect())
}

impl Sampler {
    fn new() -> Self {
        let mut s = Self {
            prev_cpu: None,
            prev_net: None,
            cpu_pct: 0.0,
            rx_kbps: 0.0,
            tx_kbps: 0.0,
            cpu_hist: VecDeque::new(),
            temp_hist: VecDeque::new(),
            gpu_hist: VecDeque::new(),
            gpu_temp_hist: VecDeque::new(),
            mem_hist: VecDeque::new(),
            rx_hist: VecDeque::new(),
            tx_hist: VecDeque::new(),
        };
        // Baseline so the very first emitted sample already has a CPU / network delta.
        s.prev_cpu = read_cpu_stat();
        s.prev_net = read_net_bytes().map(|(rx, tx)| (rx, tx, Instant::now()));
        s
    }

    fn sample(&mut self) -> Value {
        if let Some((total, idle)) = read_cpu_stat() {
            if let Some((pt, pi)) = self.prev_cpu
                && total > pt
            {
                let dt = (total - pt) as f64;
                let di = idle.saturating_sub(pi) as f64;
                self.cpu_pct = (((dt - di) / dt) * 100.0).round().clamp(0.0, 100.0);
            }
            self.prev_cpu = Some((total, idle));
        }

        if let Some((rx, tx)) = read_net_bytes() {
            let now = Instant::now();
            if let Some((prx, ptx, pt)) = self.prev_net {
                let secs = now.duration_since(pt).as_secs_f64();
                if secs > 0.0 {
                    self.rx_kbps = (rx.saturating_sub(prx) as f64 / 1024.0 / secs).max(0.0);
                    self.tx_kbps = (tx.saturating_sub(ptx) as f64 / 1024.0 / secs).max(0.0);
                }
            }
            self.prev_net = Some((rx, tx, now));
        }

        let temps = read_hwmon_temps();
        let cpu_temp = ["k10temp", "coretemp", "zenpower", "cpu_thermal", "acpitz"]
            .iter()
            .find_map(|k| temps.iter().find(|(n, _)| n == k).map(|(_, t)| *t));
        let gpu_temp = temps.iter().find(|(n, _)| n == "amdgpu").map(|(_, t)| *t);
        let gpu_pct = read_gpu_busy();

        let mem = read_meminfo();
        let mem_total = mem.0 as f64;
        let mem_used = mem.0.saturating_sub(mem.1) as f64;
        let swap_used = mem.2.saturating_sub(mem.3) as f64;
        let mem_pct = if mem_total > 0.0 {
            ((mem_used / mem_total) * 100.0).round()
        } else {
            0.0
        };
        let gib = |kb: f64| (kb / 1_048_576.0 * 10.0).round() / 10.0;

        let (disk_used, disk_total, disk_pct) = read_disk_root();

        push(&mut self.cpu_hist, self.cpu_pct);
        push(&mut self.temp_hist, cpu_temp.unwrap_or(0) as f64);
        push(&mut self.gpu_hist, gpu_pct.unwrap_or(0) as f64);
        push(&mut self.gpu_temp_hist, gpu_temp.unwrap_or(0) as f64);
        push(&mut self.mem_hist, mem_pct);
        push(&mut self.rx_hist, self.rx_kbps);
        push(&mut self.tx_hist, self.tx_kbps);

        json!({
            "cpuPercent": self.cpu_pct,
            "hasCpuTemp": cpu_temp.is_some(),
            "cpuTempC": cpu_temp.unwrap_or(0),
            "hasGpu": gpu_pct.is_some(),
            "gpuPercent": gpu_pct.unwrap_or(0),
            "hasGpuTemp": gpu_temp.is_some(),
            "gpuTempC": gpu_temp.unwrap_or(0),
            "memUsedGiB": gib(mem_used),
            "memTotalGiB": gib(mem_total),
            "memPercent": mem_pct,
            "swapUsedGiB": gib(swap_used),
            "swapTotalGiB": gib(mem.2 as f64),
            "diskUsedGB": disk_used,
            "diskTotalGB": disk_total,
            "diskPercent": disk_pct,
            "loadAvg": read_loadavg(),
            "uptimeText": read_uptime_text(),
            "netRxKBps": self.rx_kbps,
            "netTxKBps": self.tx_kbps,
            "maxSamples": MAX_SAMPLES,
            "cpuHistory": hist_json(&self.cpu_hist),
            "tempHistory": hist_json(&self.temp_hist),
            "gpuHistory": hist_json(&self.gpu_hist),
            "gpuTempHistory": hist_json(&self.gpu_temp_hist),
            "memHistory": hist_json(&self.mem_hist),
            "rxHistory": hist_json(&self.rx_hist),
            "txHistory": hist_json(&self.tx_hist),
        })
    }
}

/// Returns `(total_jiffies, idle_jiffies)` from the aggregate `cpu` line of `/proc/stat`.
fn read_cpu_stat() -> Option<(u64, u64)> {
    let raw = std::fs::read_to_string("/proc/stat").ok()?;
    let line = raw.lines().next()?;
    let vals: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    if vals.len() < 4 {
        return None;
    }
    let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
    Some((vals.iter().sum(), idle))
}

fn read_net_bytes() -> Option<(u64, u64)> {
    let raw = std::fs::read_to_string("/proc/net/dev").ok()?;
    let (mut rx, mut tx) = (0u64, 0u64);
    for l in raw.lines().skip(2) {
        let Some((iface, data)) = l.split_once(':') else {
            continue;
        };
        if iface.trim() == "lo" {
            continue;
        }
        let cols: Vec<&str> = data.split_whitespace().collect();
        if cols.len() > 8 {
            rx += cols[0].parse::<u64>().unwrap_or(0);
            tx += cols[8].parse::<u64>().unwrap_or(0);
        }
    }
    Some((rx, tx))
}

/// `(hwmon name, temp1_input in °C)` for every hwmon device exposing a temperature.
fn read_hwmon_temps() -> Vec<(String, i64)> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/sys/class/hwmon") else {
        return out;
    };
    for e in dir.flatten() {
        let p = e.path();
        let Ok(name) = std::fs::read_to_string(p.join("name")) else {
            continue;
        };
        let Ok(t) = std::fs::read_to_string(p.join("temp1_input")) else {
            continue;
        };
        if let Ok(milli) = t.trim().parse::<i64>() {
            out.push((name.trim().to_string(), milli / 1000));
        }
    }
    out
}

fn read_gpu_busy() -> Option<i64> {
    let mut paths: Vec<_> = std::fs::read_dir("/sys/class/drm")
        .ok()?
        .flatten()
        .map(|e| e.path().join("device/gpu_busy_percent"))
        .collect();
    paths.sort();
    paths.iter().find_map(|p| {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
    })
}

/// `(MemTotal, MemAvailable, SwapTotal, SwapFree)` in kB.
fn read_meminfo() -> (u64, u64, u64, u64) {
    let (mut total, mut avail, mut free, mut st, mut sf) = (0u64, None, 0u64, 0u64, 0u64);
    if let Ok(raw) = std::fs::read_to_string("/proc/meminfo") {
        for l in raw.lines() {
            let Some((k, v)) = l.split_once(':') else {
                continue;
            };
            let n = v
                .split_whitespace()
                .next()
                .and_then(|x| x.parse::<u64>().ok())
                .unwrap_or(0);
            match k {
                "MemTotal" => total = n,
                "MemAvailable" => avail = Some(n),
                "MemFree" => free = n,
                "SwapTotal" => st = n,
                "SwapFree" => sf = n,
                _ => {}
            }
        }
    }
    (total, avail.unwrap_or(free), st, sf)
}

fn read_loadavg() -> String {
    std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| {
            let p: Vec<&str> = s.split_whitespace().take(3).collect();
            (p.len() == 3).then(|| format!("{} / {} / {}", p[0], p[1], p[2]))
        })
        .unwrap_or_else(|| "0.00 / 0.00 / 0.00".to_string())
}

fn read_uptime_text() -> String {
    let Some(sec) = std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
    else {
        return String::new();
    };
    let sec = sec as u64;
    let (d, h, m) = (sec / 86400, (sec % 86400) / 3600, (sec % 3600) / 60);
    let plural = |n: u64| if n == 1 { "" } else { "s" };
    let mut parts = Vec::new();
    if d > 0 {
        parts.push(format!("{d} day{}", plural(d)));
    }
    if h > 0 {
        parts.push(format!("{h} hour{}", plural(h)));
    }
    if m > 0 || parts.is_empty() {
        parts.push(format!("{m} minute{}", plural(m)));
    }
    format!("Up {}", parts.join(" "))
}

/// `(used GB, total GB, percent)` for `/` (decimal GB, like `df -H`).
fn read_disk_root() -> (f64, f64, f64) {
    let path = std::ffi::CString::new("/").unwrap();
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut st) } != 0 {
        return (0.0, 0.0, 0.0);
    }
    let frsize = st.f_frsize as f64;
    let total = st.f_blocks as f64 * frsize;
    let used = (st.f_blocks as f64 - st.f_bfree as f64) * frsize;
    let pct = if total > 0.0 {
        (used / total * 100.0).round()
    } else {
        0.0
    };
    let gb = |b: f64| (b / 1e9 * 10.0).round() / 10.0;
    (gb(used), gb(total), pct)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampler_produces_plausible_values() {
        let mut s = Sampler::new();
        std::thread::sleep(Duration::from_millis(200));
        let v = s.sample();
        assert!(v["memTotalGiB"].as_f64().unwrap() > 0.0);
        assert!(v["diskTotalGB"].as_f64().unwrap() > 0.0);
        assert!(v["cpuPercent"].as_f64().unwrap() <= 100.0);
        assert_eq!(v["cpuHistory"].as_array().unwrap().len(), 1);
        println!("{v:#}");
    }
}
