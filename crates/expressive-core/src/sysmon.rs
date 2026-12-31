//! Always-on system monitor sampler (CPU, GPU, memory, swap, disk, network, load, uptime).
//!
//! Sampling starts with the shell so the rolling 60-sample history is always ready when the UI
//! opens the System page. Samples are only *shipped* to the UI while it is viewing them
//! (`SysMonHandle::set_viewing(true)`); the rest of the time they just update a tiny ring buffer.

use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

const MAX_SAMPLES: usize = 60;
const MAX_TOP_PROCESSES: usize = 25;
const FIRST_SAMPLE_DELAY: Duration = Duration::from_millis(350);
const SAMPLE_INTERVAL: Duration = Duration::from_millis(1500);
const PROC_WARMUP_INTERVAL: Duration = Duration::from_millis(350);

type Emit = Arc<dyn Fn(Value) + Send + Sync + 'static>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: i32,
    pub start_time: u64,
    pub name: String,
    pub cpu_percent: f64,
    pub mem_mib: f64,
    pub can_kill: bool,
}

pub struct SysMonHandle {
    viewing: AtomicBool,
    widgets_viewing: AtomicBool,
    filter: Mutex<String>,
    latest: Mutex<Option<Value>>,
    emit: Emit,
    wake: Arc<Notify>,
}

impl SysMonHandle {
    /// Tell the sampler whether the UI is currently showing the monitor. When it starts
    /// viewing, the latest snapshot (with full history) is pushed immediately and the
    /// sampler wakes up to collect live per-process stats right away.
    pub fn set_viewing(&self, on: bool) {
        let was = self.viewing.swap(on, Ordering::Relaxed);
        if on {
            if let Some(v) = self.latest.lock().unwrap().clone() {
                (self.emit)(v);
            }
            if !was {
                self.wake.notify_one();
            }
        }
    }

    /// Trigger an immediate refresh tick (e.g. right after ending/killing a process).
    pub fn refresh_now(&self) {
        if self.viewing.load(Ordering::Relaxed) {
            self.wake.notify_one();
        }
    }

    /// Update the backend process filter (applied before the top-25 cap so idle/frozen
    /// background processes can always be found and terminated).
    pub fn set_filter(&self, filter: String) {
        let trimmed = filter.trim().to_string();
        let mut guard = self.filter.lock().unwrap();
        if *guard != trimmed {
            *guard = trimmed;
            drop(guard);
            if self.viewing.load(Ordering::Relaxed) {
                self.wake.notify_one();
            }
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
    let wake = Arc::new(Notify::new());
    let handle = Arc::new(SysMonHandle {
        viewing: AtomicBool::new(false),
        widgets_viewing: AtomicBool::new(false),
        filter: Mutex::new(String::new()),
        latest: Mutex::new(None),
        emit: Arc::new(emit),
        wake: Arc::clone(&wake),
    });
    let h = Arc::clone(&handle);
    rt.spawn(async move {
        let info = tokio::task::spawn_blocking(read_static_info)
            .await
            .unwrap_or_else(|_| json!({}));
        let mut sampler = Some(Sampler::new());
        let mut next_history_at = Instant::now() + FIRST_SAMPLE_DELAY;
        let mut delay = FIRST_SAMPLE_DELAY;
        loop {
            let timed_out = tokio::select! {
                _ = tokio::time::sleep(delay) => true,
                _ = wake.notified() => false,
            };
            let include_processes = h.viewing.load(Ordering::Relaxed);
            let proc_filter = h.filter.lock().unwrap().clone();
            let now = Instant::now();
            let is_regular_tick = timed_out && now >= next_history_at;
            if is_regular_tick {
                next_history_at = now + SAMPLE_INTERVAL;
            }
            let Some(mut s) = sampler.take() else {
                break;
            };
            let need_proc_warmup = include_processes && !s.has_proc_baseline();
            let Ok((s_back, mut payload)) = tokio::task::spawn_blocking(move || {
                let p = s.sample(include_processes, &proc_filter, is_regular_tick);
                (s, p)
            })
            .await
            else {
                break;
            };
            sampler = Some(s_back);
            if need_proc_warmup {
                delay = PROC_WARMUP_INTERVAL.min(next_history_at.saturating_duration_since(Instant::now()));
            } else {
                delay = next_history_at.saturating_duration_since(Instant::now()).max(Duration::from_millis(50));
            }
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

// ───────────────────────────── GPU sampling ─────────────────────────────

#[derive(Debug, Default, Clone, Copy)]
struct GpuSample {
    busy_pct: Option<i64>,
    temp_c: Option<i64>,
    vram_used_mib: Option<f64>,
    vram_total_mib: Option<f64>,
}

const NVML_SUCCESS: libc::c_int = 0;
const NVML_TEMPERATURE_GPU: libc::c_uint = 0;

#[repr(C)]
struct NvmlUtilization {
    gpu: libc::c_uint,
    memory: libc::c_uint,
}

#[repr(C)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

struct NvmlClient {
    lib: *mut libc::c_void,
    shutdown: unsafe extern "C" fn() -> libc::c_int,
    get_count: unsafe extern "C" fn(*mut libc::c_uint) -> libc::c_int,
    get_handle: unsafe extern "C" fn(libc::c_uint, *mut *mut libc::c_void) -> libc::c_int,
    get_util: unsafe extern "C" fn(*mut libc::c_void, *mut NvmlUtilization) -> libc::c_int,
    get_temp: unsafe extern "C" fn(*mut libc::c_void, libc::c_uint, *mut libc::c_uint) -> libc::c_int,
    get_mem: unsafe extern "C" fn(*mut libc::c_void, *mut NvmlMemory) -> libc::c_int,
}

// Safety: `NvmlClient` is only owned by `Sampler` and accessed via `&mut self` (never shared concurrently).
unsafe impl Send for NvmlClient {}

impl Drop for NvmlClient {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
            if !self.lib.is_null() {
                libc::dlclose(self.lib);
            }
        }
    }
}

impl NvmlClient {
    fn load() -> Option<Self> {
        unsafe {
            let lib = libc::dlopen(c"libnvidia-ml.so.1".as_ptr(), libc::RTLD_LAZY);
            if lib.is_null() {
                return None;
            }
            macro_rules! load_sym {
                ($name:expr, $ty:ty) => {{
                    let ptr = libc::dlsym(lib, $name.as_ptr());
                    if ptr.is_null() {
                        libc::dlclose(lib);
                        return None;
                    }
                    std::mem::transmute::<*mut libc::c_void, $ty>(ptr)
                }};
            }
            let init: unsafe extern "C" fn() -> libc::c_int =
                load_sym!(c"nvmlInit_v2", unsafe extern "C" fn() -> libc::c_int);
            let shutdown = load_sym!(c"nvmlShutdown", unsafe extern "C" fn() -> libc::c_int);
            let get_count = load_sym!(
                c"nvmlDeviceGetCount_v2",
                unsafe extern "C" fn(*mut libc::c_uint) -> libc::c_int
            );
            let get_handle = load_sym!(
                c"nvmlDeviceGetHandleByIndex_v2",
                unsafe extern "C" fn(libc::c_uint, *mut *mut libc::c_void) -> libc::c_int
            );
            let get_util = load_sym!(
                c"nvmlDeviceGetUtilizationRates",
                unsafe extern "C" fn(*mut libc::c_void, *mut NvmlUtilization) -> libc::c_int
            );
            let get_temp = load_sym!(
                c"nvmlDeviceGetTemperature",
                unsafe extern "C" fn(*mut libc::c_void, libc::c_uint, *mut libc::c_uint) -> libc::c_int
            );
            let get_mem = load_sym!(
                c"nvmlDeviceGetMemoryInfo",
                unsafe extern "C" fn(*mut libc::c_void, *mut NvmlMemory) -> libc::c_int
            );

            if init() != NVML_SUCCESS {
                libc::dlclose(lib);
                return None;
            }

            Some(Self {
                lib,
                shutdown,
                get_count,
                get_handle,
                get_util,
                get_temp,
                get_mem,
            })
        }
    }

    fn sample(&self) -> Option<GpuSample> {
        unsafe {
            let mut count: libc::c_uint = 0;
            if (self.get_count)(&mut count) != NVML_SUCCESS || count == 0 {
                return None;
            }
            for idx in 0..count {
                let mut dev: *mut libc::c_void = std::ptr::null_mut();
                if (self.get_handle)(idx, &mut dev) != NVML_SUCCESS || dev.is_null() {
                    continue;
                }
                let mut out = GpuSample::default();
                let mut util = NvmlUtilization { gpu: 0, memory: 0 };
                if (self.get_util)(dev, &mut util) == NVML_SUCCESS {
                    out.busy_pct = Some((util.gpu as i64).clamp(0, 100));
                }
                let mut temp: libc::c_uint = 0;
                if (self.get_temp)(dev, NVML_TEMPERATURE_GPU, &mut temp) == NVML_SUCCESS {
                    out.temp_c = Some(temp as i64);
                }
                let mut mem = NvmlMemory {
                    total: 0,
                    free: 0,
                    used: 0,
                };
                if (self.get_mem)(dev, &mut mem) == NVML_SUCCESS && mem.total > 0 {
                    out.vram_used_mib = Some(mem.used as f64 / 1_048_576.0);
                    out.vram_total_mib = Some(mem.total as f64 / 1_048_576.0);
                }
                if out.busy_pct.is_some() || out.temp_c.is_some() || out.vram_total_mib.is_some() {
                    return Some(out);
                }
            }
        }
        None
    }
}

fn parse_nvidia_smi_csv(stdout: &str) -> Option<GpuSample> {
    let line = stdout.lines().map(str::trim).find(|l| !l.is_empty())?;
    let cols: Vec<&str> = line.split(',').map(str::trim).collect();
    if cols.is_empty() {
        return None;
    }
    let parse_f64 = |idx: usize| -> Option<f64> {
        let s = cols.get(idx)?.trim();
        if s.is_empty() || s.eq_ignore_ascii_case("N/A") || s.eq_ignore_ascii_case("[Not Supported]")
        {
            return None;
        }
        s.parse::<f64>().ok()
    };
    let busy_pct = parse_f64(0).map(|v| v.round().clamp(0.0, 100.0) as i64);
    let temp_c = parse_f64(1).map(|v| v.round() as i64);
    let vram_used_mib = parse_f64(2).filter(|&v| v >= 0.0);
    let vram_total_mib = parse_f64(3).filter(|&v| v > 0.0);
    if busy_pct.is_none() && temp_c.is_none() && vram_total_mib.is_none() {
        return None;
    }
    Some(GpuSample {
        busy_pct,
        temp_c,
        vram_used_mib,
        vram_total_mib,
    })
}

fn read_nvidia_smi_gpu() -> Option<GpuSample> {
    let out = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=utilization.gpu,temperature.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_nvidia_smi_csv(&String::from_utf8_lossy(&out.stdout))
}

fn vram_stats_gib(used_mib: Option<f64>, total_mib: Option<f64>) -> (bool, f64, f64, f64, f64, f64) {
    let round1 = |v: f64| (v * 10.0).round() / 10.0;
    match (used_mib, total_mib) {
        (Some(used), Some(total)) if total > 0.0 => {
            let pct = ((used / total) * 100.0).round().clamp(0.0, 100.0);
            (
                true,
                round1(used),
                round1(total),
                round1(used / 1024.0),
                round1(total / 1024.0),
                pct,
            )
        }
        _ => (false, 0.0, 0.0, 0.0, 0.0, 0.0),
    }
}

fn read_drm_gpu() -> GpuSample {
    let mut out = GpuSample::default();
    let Ok(entries) = std::fs::read_dir("/sys/class/drm") else {
        return out;
    };
    let mut dev_dirs: Vec<_> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let s = name.to_str()?;
            if s.starts_with("card") && !s.contains('-') {
                Some(e.path().join("device"))
            } else {
                None
            }
        })
        .collect();
    dev_dirs.sort();

    for dev in dev_dirs {
        if out.busy_pct.is_none()
            && let Ok(raw) = std::fs::read_to_string(dev.join("gpu_busy_percent"))
            && let Ok(pct) = raw.trim().parse::<i64>()
        {
            out.busy_pct = Some(pct.clamp(0, 100));
        }
        if out.vram_total_mib.is_none()
            && let (Ok(used_raw), Ok(total_raw)) = (
                std::fs::read_to_string(dev.join("mem_info_vram_used")),
                std::fs::read_to_string(dev.join("mem_info_vram_total")),
            )
            && let (Ok(used_b), Ok(total_b)) = (
                used_raw.trim().parse::<u64>(),
                total_raw.trim().parse::<u64>(),
            )
            && total_b > 0
        {
            out.vram_used_mib = Some(used_b as f64 / 1_048_576.0);
            out.vram_total_mib = Some(total_b as f64 / 1_048_576.0);
        }
    }
    out
}

fn check_nvidia_smi_exists() -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| dir.join("nvidia-smi").is_file())
        })
        .unwrap_or(false)
}

// ───────────────────────────── live sampling ─────────────────────────────

struct Sampler {
    prev_cpu: Option<(u64, u64)>,
    prev_net: Option<(u64, u64, Instant)>,
    prev_proc_total_cpu: Option<u64>,
    prev_proc_ticks: HashMap<(i32, u64), u64>,
    nvml: Option<NvmlClient>,
    nvml_probed: bool,
    has_nvidia_smi: Option<bool>,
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
            prev_proc_total_cpu: None,
            prev_proc_ticks: HashMap::new(),
            nvml: None,
            nvml_probed: false,
            has_nvidia_smi: None,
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

    fn has_proc_baseline(&self) -> bool {
        self.prev_proc_total_cpu.is_some()
    }

    fn sample_gpu(&mut self, temps: &[(String, i64)]) -> GpuSample {
        if !self.nvml_probed {
            self.nvml_probed = true;
            self.nvml = NvmlClient::load();
        }
        let mut gpu = if let Some(nvml) = &self.nvml {
            nvml.sample().unwrap_or_default()
        } else {
            let smi_ok = *self.has_nvidia_smi.get_or_insert_with(check_nvidia_smi_exists);
            if smi_ok {
                read_nvidia_smi_gpu().unwrap_or_default()
            } else {
                GpuSample::default()
            }
        };

        // Fill any missing metrics from DRM (AMD/Intel) and hwmon sensors.
        if gpu.busy_pct.is_none() || gpu.vram_total_mib.is_none() {
            let drm = read_drm_gpu();
            if gpu.busy_pct.is_none() {
                gpu.busy_pct = drm.busy_pct;
            }
            if gpu.vram_total_mib.is_none() {
                gpu.vram_used_mib = drm.vram_used_mib;
                gpu.vram_total_mib = drm.vram_total_mib;
            }
        }
        if gpu.temp_c.is_none() {
            gpu.temp_c = ["amdgpu", "nouveau", "i915", "xe"]
                .iter()
                .find_map(|k| temps.iter().find(|(n, _)| n == k).map(|(_, t)| *t));
        }
        gpu
    }

    fn sample(&mut self, include_processes: bool, proc_filter: &str, push_history: bool) -> Value {
        let cur_cpu = read_cpu_stat();
        if let Some((total, idle)) = cur_cpu {
            if let Some((pt, pi)) = self.prev_cpu
                && total > pt
            {
                let dt = (total - pt) as f64;
                let di = idle.saturating_sub(pi) as f64;
                self.cpu_pct = (((dt - di) / dt) * 100.0).round().clamp(0.0, 100.0);
            }
            self.prev_cpu = Some((total, idle));
        }

        let processes = if include_processes {
            self.sample_top_processes(cur_cpu.map(|(t, _)| t), proc_filter)
        } else {
            if !self.prev_proc_ticks.is_empty() || self.prev_proc_total_cpu.is_some() {
                self.prev_proc_ticks.clear();
                self.prev_proc_total_cpu = None;
            }
            Vec::new()
        };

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
        let gpu = self.sample_gpu(&temps);
        let gpu_pct = gpu.busy_pct;
        let gpu_temp = gpu.temp_c;
        let (has_gpu_vram, vram_used_mib, vram_total_mib, vram_used_gib, vram_total_gib, vram_pct) =
            vram_stats_gib(gpu.vram_used_mib, gpu.vram_total_mib);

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

        if push_history {
            push(&mut self.cpu_hist, self.cpu_pct);
            push(&mut self.temp_hist, cpu_temp.unwrap_or(0) as f64);
            push(&mut self.gpu_hist, gpu_pct.unwrap_or(0) as f64);
            push(&mut self.gpu_temp_hist, gpu_temp.unwrap_or(0) as f64);
            push(&mut self.mem_hist, mem_pct);
            push(&mut self.rx_hist, self.rx_kbps);
            push(&mut self.tx_hist, self.tx_kbps);
        }

        json!({
            "cpuPercent": self.cpu_pct,
            "hasCpuTemp": cpu_temp.is_some(),
            "cpuTempC": cpu_temp.unwrap_or(0),
            "hasGpu": gpu_pct.is_some(),
            "gpuPercent": gpu_pct.unwrap_or(0),
            "hasGpuTemp": gpu_temp.is_some(),
            "gpuTempC": gpu_temp.unwrap_or(0),
            "hasGpuVram": has_gpu_vram,
            "gpuVramUsedMiB": vram_used_mib,
            "gpuVramTotalMiB": vram_total_mib,
            "gpuVramUsedGiB": vram_used_gib,
            "gpuVramTotalGiB": vram_total_gib,
            "gpuVramPercent": vram_pct,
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
            "processes": processes,
        })
    }

    fn sample_top_processes(
        &mut self,
        cur_total_cpu: Option<u64>,
        proc_filter: &str,
    ) -> Vec<ProcessInfo> {
        let total_delta = match (self.prev_proc_total_cpu, cur_total_cpu) {
            (Some(prev), Some(cur)) if cur > prev => Some((cur - prev) as f64),
            _ => None,
        };
        self.prev_proc_total_cpu = cur_total_cpu;

        let filter_lo = proc_filter.trim().to_ascii_lowercase();
        let my_uid = unsafe { libc::geteuid() };
        let self_pid = std::process::id() as i32;
        let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as u64;

        let Ok(entries) = std::fs::read_dir("/proc") else {
            return Vec::new();
        };

        let mut next_ticks: HashMap<(i32, u64), u64> = HashMap::new();
        let mut all: Vec<ProcessInfo> = Vec::new();

        for entry in entries.flatten() {
            let fname = entry.file_name();
            let Some(pid_str) = fname.to_str() else {
                continue;
            };
            let Ok(pid) = pid_str.parse::<i32>() else {
                continue;
            };
            if pid <= 0 {
                continue;
            }
            let proc_dir = entry.path();
            let Ok(meta) = std::fs::metadata(&proc_dir) else {
                continue;
            };
            let Ok(stat_raw) = std::fs::read_to_string(proc_dir.join("stat")) else {
                continue;
            };
            let Some(parsed) = parse_proc_stat(&stat_raw) else {
                continue;
            };
            // Skip pure kernel threads (0 resident pages and no userspace cmdline).
            if parsed.rss_pages == 0 {
                let cmd_empty = std::fs::read(proc_dir.join("cmdline"))
                    .map(|b| b.is_empty())
                    .unwrap_or(true);
                if cmd_empty {
                    continue;
                }
            }

            let key = (pid, parsed.start_time);
            let ticks = parsed.utime.saturating_add(parsed.stime);
            let cpu_percent = match (total_delta, self.prev_proc_ticks.get(&key)) {
                (Some(dt), Some(&prev)) if dt > 0.0 && ticks >= prev => {
                    let pct = ((ticks - prev) as f64 / dt) * 100.0;
                    ((pct * 10.0).round() / 10.0).clamp(0.0, 100.0)
                }
                _ => 0.0,
            };
            next_ticks.insert(key, ticks);

            let display_name = resolve_process_display_name(&proc_dir, &parsed.comm);
            if !filter_lo.is_empty() {
                let name_lo = display_name.to_ascii_lowercase();
                let comm_lo = parsed.comm.to_ascii_lowercase();
                if !name_lo.contains(&filter_lo)
                    && !comm_lo.contains(&filter_lo)
                    && !pid_str.contains(&filter_lo)
                {
                    continue;
                }
            }

            let mem_bytes = parsed.rss_pages.saturating_mul(page_size);
            let mem_mib = ((mem_bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
            let can_kill = pid > 1
                && pid != self_pid
                && meta.uid() == my_uid
                && !is_protected_process(&parsed.comm)
                && !is_protected_process(&display_name);

            all.push(ProcessInfo {
                pid,
                start_time: parsed.start_time,
                name: display_name,
                cpu_percent,
                mem_mib,
                can_kill,
            });
        }

        self.prev_proc_ticks = next_ticks;
        select_top_processes(all, MAX_TOP_PROCESSES)
    }
}

struct ParsedProcStat {
    comm: String,
    utime: u64,
    stime: u64,
    start_time: u64,
    rss_pages: u64,
}

fn parse_proc_stat(raw: &str) -> Option<ParsedProcStat> {
    let lparen = raw.find('(')?;
    let rparen = raw.rfind(')')?;
    if rparen <= lparen {
        return None;
    }
    let comm = raw[lparen + 1..rparen].to_string();
    let rest = raw.get(rparen + 1..)?.trim();
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // After ')': [0]=state (field 3), [11]=utime (field 14), [12]=stime (field 15),
    // [19]=starttime (field 22), [21]=rss (field 24)
    if fields.len() <= 21 {
        return None;
    }
    let utime = fields[11].parse::<u64>().ok()?;
    let stime = fields[12].parse::<u64>().ok()?;
    let start_time = fields[19].parse::<u64>().ok()?;
    let rss_pages = fields[21].parse::<i64>().ok()?.max(0) as u64;
    Some(ParsedProcStat {
        comm,
        utime,
        stime,
        start_time,
        rss_pages,
    })
}

fn resolve_process_display_name(proc_dir: &Path, comm: &str) -> String {
    let trimmed = comm.trim();
    if trimmed.len() < 15 && !trimmed.is_empty() {
        return trimmed.to_string();
    }
    if let Ok(raw) = std::fs::read(proc_dir.join("cmdline"))
        && let Some(arg0) = raw.split(|&b| b == 0).next()
        && let Ok(s) = std::str::from_utf8(arg0)
    {
        let clean = s.trim();
        if !clean.is_empty() {
            let base = Path::new(clean)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(clean);
            if !base.is_empty() && !matches!(base, "sh" | "bash" | "zsh" | "fish" | "env") {
                return base.to_string();
            }
        }
    }
    trimmed.to_string()
}

pub fn is_protected_process(name: &str) -> bool {
    let lo = name.trim().to_ascii_lowercase();
    if lo.starts_with("xdg-desktop-por")
        || lo.starts_with("polkit")
        || lo.starts_with("gnome-keyring-d")
        || lo.starts_with("xwayland-satell")
    {
        return true;
    }
    matches!(
        lo.as_str(),
        "expd"
            | "umbriel"
            | "labwc"
            | "sway"
            | "hyprland"
            | "niri"
            | "river"
            | "wayfire"
            | "kwin_wayland"
            | "xwayland"
            | "awww-daemon"
            | "swww-daemon"
            | "systemd"
            | "init"
            | "dbus-daemon"
            | "dbus-broker"
            | "pipewire"
            | "pipewire-pulse"
            | "wireplumber"
    )
}

/// Keeps the union of top CPU and top RAM processes (capped at `limit`) so both
/// CPU and RAM sort views in the UI always show the actual top consumers.
fn select_top_processes(all: Vec<ProcessInfo>, limit: usize) -> Vec<ProcessInfo> {
    if all.len() <= limit {
        let mut out = all;
        out.sort_by(|a, b| {
            b.cpu_percent
                .total_cmp(&a.cpu_percent)
                .then_with(|| b.mem_mib.total_cmp(&a.mem_mib))
                .then_with(|| a.pid.cmp(&b.pid))
        });
        return out;
    }

    let half = (limit + 1) / 2;
    let mut by_cpu: Vec<usize> = (0..all.len()).collect();
    by_cpu.sort_by(|&a, &b| {
        all[b]
            .cpu_percent
            .total_cmp(&all[a].cpu_percent)
            .then_with(|| all[b].mem_mib.total_cmp(&all[a].mem_mib))
    });

    let mut by_mem: Vec<usize> = (0..all.len()).collect();
    by_mem.sort_by(|&a, &b| {
        all[b]
            .mem_mib
            .total_cmp(&all[a].mem_mib)
            .then_with(|| all[b].cpu_percent.total_cmp(&all[a].cpu_percent))
    });

    let mut picked: HashSet<usize> = HashSet::new();
    for &idx in by_cpu.iter().take(half) {
        picked.insert(idx);
    }
    for &idx in by_mem.iter().take(half) {
        if picked.len() >= limit {
            break;
        }
        picked.insert(idx);
    }
    for &idx in &by_cpu {
        if picked.len() >= limit {
            break;
        }
        picked.insert(idx);
    }

    let mut out: Vec<ProcessInfo> = picked.into_iter().map(|i| all[i].clone()).collect();
    out.sort_by(|a, b| {
        b.cpu_percent
            .total_cmp(&a.cpu_percent)
            .then_with(|| b.mem_mib.total_cmp(&a.mem_mib))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    out
}

struct PidFd(libc::c_int);

impl Drop for PidFd {
    fn drop(&mut self) {
        if self.0 >= 0 {
            unsafe {
                libc::close(self.0);
            }
        }
    }
}

/// Safely sends SIGTERM (`force = false`) or SIGKILL (`force = true`) to a user-owned process
/// using `pidfd_open` + `/proc/<pid>/stat` `starttime` verification + `pidfd_send_signal` to
/// eliminate PID-reuse TOCTOU races.
pub fn kill_process(pid: i32, expected_start_time: u64, force: bool) -> Result<(), String> {
    let self_pid = std::process::id() as i32;
    if pid <= 1 || pid == self_pid {
        return Err("Refusing to terminate protected system/shell process".into());
    }

    let raw_fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::c_int, 0 as libc::c_uint) };
    if raw_fd < 0 {
        let err = std::io::Error::last_os_error();
        return Err(format!("Process {pid} no longer exists ({err})"));
    }
    let pidfd = PidFd(raw_fd as libc::c_int);

    let proc_dir = Path::new("/proc").join(pid.to_string());
    let stat_raw = std::fs::read_to_string(proc_dir.join("stat"))
        .map_err(|_| format!("Process {pid} no longer exists"))?;
    let parsed = parse_proc_stat(&stat_raw)
        .ok_or_else(|| format!("Failed to inspect process {pid}"))?;
    if parsed.start_time != expected_start_time {
        return Err(format!("Refusing to signal PID {pid}: process identity changed"));
    }

    let meta = std::fs::metadata(&proc_dir)
        .map_err(|_| format!("Process {pid} no longer exists"))?;
    let my_uid = unsafe { libc::geteuid() };
    if meta.uid() != my_uid {
        return Err(format!("Permission denied: process {pid} belongs to another user"));
    }

    let display = resolve_process_display_name(&proc_dir, &parsed.comm);
    if is_protected_process(&parsed.comm) || is_protected_process(&display) {
        return Err(format!(
            "Refusing to terminate protected process '{}'",
            parsed.comm
        ));
    }

    let sig = if force { libc::SIGKILL } else { libc::SIGTERM };
    let rc = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            pidfd.0,
            sig,
            std::ptr::null::<libc::siginfo_t>(),
            0 as libc::c_uint,
        )
    };
    if rc != 0 {
        let err = std::io::Error::last_os_error();
        return Err(format!("Failed to signal process {pid}: {err}"));
    }
    Ok(())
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
        let v_bg = s.sample(false, "", true);
        assert!(v_bg["memTotalGiB"].as_f64().unwrap() > 0.0);
        assert!(v_bg["diskTotalGB"].as_f64().unwrap() > 0.0);
        assert!(v_bg["cpuPercent"].as_f64().unwrap() <= 100.0);
        assert_eq!(v_bg["cpuHistory"].as_array().unwrap().len(), 1);
        assert!(v_bg["processes"].as_array().unwrap().is_empty());

        let v_fg = s.sample(true, "", false);
        assert_eq!(v_fg["cpuHistory"].as_array().unwrap().len(), 1);
        assert!(!v_fg["processes"].as_array().unwrap().is_empty());
        assert!(v_fg["processes"].as_array().unwrap().len() <= MAX_TOP_PROCESSES);
        assert!(v_fg["processes"][0]["startTime"].as_u64().unwrap() > 0);
    }

    #[test]
    fn parse_proc_stat_handles_spaces_and_parens_in_comm() {
        let sample = "4242 (Web Content (1)) S 1 4242 4242 0 -1 4194304 100 0 0 0 120 35 0 0 20 0 4 0 999 500000 1024 18446744073709551615";
        let parsed = parse_proc_stat(sample).expect("valid stat");
        assert_eq!(parsed.comm, "Web Content (1)");
        assert_eq!(parsed.utime, 120);
        assert_eq!(parsed.stime, 35);
        assert_eq!(parsed.start_time, 999);
        assert_eq!(parsed.rss_pages, 1024);

        let sample2 = "7 (foo (bar)) R 1 7 7 0 -1 0 0 0 0 0 1 2 0 0 20 0 1 0 123456 0 42 0";
        let parsed2 = parse_proc_stat(sample2).expect("valid nested parens stat");
        assert_eq!(parsed2.comm, "foo (bar)");
        assert_eq!(parsed2.start_time, 123456);
    }

    #[test]
    fn kill_process_rejects_protected_and_self_pids() {
        assert!(is_protected_process("expd"));
        assert!(is_protected_process("umbriel"));
        assert!(is_protected_process("systemd"));
        assert!(is_protected_process("xdg-desktop-por"));
        assert!(is_protected_process("polkit-gnome-au"));
        assert!(is_protected_process("gnome-keyring-d"));
        assert!(is_protected_process("awww-daemon"));
        assert!(is_protected_process("swww-daemon"));
        assert!(is_protected_process("kwin_wayland"));
        assert!(is_protected_process("niri"));
        assert!(is_protected_process("wayfire"));
        assert!(is_protected_process("xwayland-satell"));
        assert!(!is_protected_process("firefox"));
        assert!(kill_process(1, 0, false).is_err());
        assert!(kill_process(0, 0, true).is_err());
        assert!(kill_process(std::process::id() as i32, 0, true).is_err());
    }

    #[test]
    fn parse_nvidia_smi_csv_handles_valid_and_na_values() {
        let g = parse_nvidia_smi_csv("60, 54, 1024, 4096\n").expect("valid csv");
        assert_eq!(g.busy_pct, Some(60));
        assert_eq!(g.temp_c, Some(54));
        assert_eq!(g.vram_used_mib, Some(1024.0));
        assert_eq!(g.vram_total_mib, Some(4096.0));

        let partial = parse_nvidia_smi_csv("N/A, 48, [Not Supported], 4096\n").expect("partial csv");
        assert_eq!(partial.busy_pct, None);
        assert_eq!(partial.temp_c, Some(48));
        assert_eq!(partial.vram_used_mib, None);
        assert_eq!(partial.vram_total_mib, Some(4096.0));

        assert!(parse_nvidia_smi_csv("N/A, N/A, N/A, N/A").is_none());
        assert!(parse_nvidia_smi_csv("").is_none());
    }

    #[test]
    fn vram_stats_gib_computes_expected_values() {
        let (has, used_m, total_m, used_g, total_g, pct) = vram_stats_gib(Some(1536.0), Some(4096.0));
        assert!(has);
        assert_eq!(used_m, 1536.0);
        assert_eq!(total_m, 4096.0);
        assert_eq!(used_g, 1.5);
        assert_eq!(total_g, 4.0);
        assert_eq!(pct, 38.0);

        let (has_none, _, _, _, _, _) = vram_stats_gib(Some(512.0), None);
        assert!(!has_none);
    }
}
