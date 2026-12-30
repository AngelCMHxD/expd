use crate::config::NightLightStop;
use chrono::Timelike;
use serde::Serialize;
use std::ffi::CString;
use std::io::Write;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tracing::{info, warn};
use wayland_client::protocol::{wl_output::WlOutput, wl_registry};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::gamma_control::v1::client::{
    zwlr_gamma_control_manager_v1::ZwlrGammaControlManagerV1,
    zwlr_gamma_control_v1::{self, ZwlrGammaControlV1},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NightLightStatus {
    pub enabled: bool,
    pub current_kelvin: u32,
    pub current_intensity: f64,
    pub direction: i32,
    pub schedule: Vec<NightLightStop>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NightLightEval {
    pub intensity: f64,
    pub kelvin: u32,
    pub direction: i32,
}

pub fn parse_time_minutes(time_str: &str) -> u32 {
    let mut parts = time_str.trim().split(':');
    let h = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
        .min(23);
    let m = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
        .min(59);
    h * 60 + m
}

pub fn format_time_str(time_str: &str) -> String {
    let mins = parse_time_minutes(time_str);
    format!("{:02}:{:02}", mins / 60, mins % 60)
}

pub fn quantize_kelvin(kelvin: f64, step: u32) -> u32 {
    if kelvin >= 6450.0 {
        return 6500;
    }
    let s = step.max(1) as f64;
    let rounded = (kelvin / s).round() * s;
    (rounded as u32).clamp(2200, 6500)
}

pub fn kelvin_for_intensity(intensity: f64) -> u32 {
    let val = intensity.clamp(0.0, 100.0);
    quantize_kelvin(6500.0 - (val / 100.0) * 4300.0, 50)
}

pub fn normalize_schedule(schedule: &[NightLightStop]) -> Vec<NightLightStop> {
    let mut items: Vec<NightLightStop> = schedule
        .iter()
        .map(|s| NightLightStop {
            time: format_time_str(&s.time),
            intensity: s.intensity.min(100),
        })
        .collect();
    items.sort_by_key(|s| parse_time_minutes(&s.time));
    items.dedup_by(|a, b| a.time == b.time);
    if items.is_empty() {
        items.push(NightLightStop {
            time: "20:00".to_string(),
            intensity: 40,
        });
    }
    items
}

pub fn evaluate_schedule(schedule: &[NightLightStop], now_minutes: f64) -> NightLightEval {
    let stops = normalize_schedule(schedule);
    if stops.len() == 1 {
        let intensity = stops[0].intensity as f64;
        return NightLightEval {
            intensity,
            kelvin: kelvin_for_intensity(intensity),
            direction: 0,
        };
    }

    let mins: Vec<f64> = stops
        .iter()
        .map(|s| parse_time_minutes(&s.time) as f64)
        .collect();
    let n = stops.len();

    let mut prev_idx = n - 1;
    let mut next_idx = 0;
    let mut prev_m = mins[n - 1] - 1440.0;
    let mut next_m = mins[0];

    for i in 0..n {
        if mins[i] <= now_minutes {
            prev_idx = i;
            prev_m = mins[i];
            if i + 1 < n {
                next_idx = i + 1;
                next_m = mins[i + 1];
            } else {
                next_idx = 0;
                next_m = mins[0] + 1440.0;
            }
        }
    }

    let span = (next_m - prev_m).max(1.0);
    let t = ((now_minutes - prev_m) / span).clamp(0.0, 1.0);
    let p_int = stops[prev_idx].intensity as f64;
    let n_int = stops[next_idx].intensity as f64;
    let intensity = (p_int + (n_int - p_int) * t).clamp(0.0, 100.0);
    let direction = if n_int > p_int {
        1
    } else if n_int < p_int {
        -1
    } else {
        0
    };

    NightLightEval {
        intensity,
        kelvin: kelvin_for_intensity(intensity),
        direction,
    }
}

fn current_local_minutes() -> f64 {
    let now = chrono::Local::now();
    now.hour() as f64 * 60.0 + now.minute() as f64 + now.second() as f64 / 60.0
}

#[derive(Clone)]
struct NightLightDesired {
    enabled: bool,
    schedule: Vec<NightLightStop>,
    override_temp_k: Option<u32>,
}

#[derive(Clone, Copy)]
struct NightLightState {
    enabled: bool,
    temp_k: u32,
}

const NEUTRAL_TEMP_K: f64 = 6500.0;
const FADE_DURATION_MS: f64 = 420.0;
const FADE_TICK_MS: i32 = 16;

struct OutputGamma {
    global_name: u32,
    output: WlOutput,
    control: Option<ZwlrGammaControlV1>,
    ramp_size: usize,
}

struct WlState {
    manager: Option<ZwlrGammaControlManagerV1>,
    outputs: Vec<OutputGamma>,
    target: NightLightState,
    current_temp: f64,
    start_temp: f64,
    fade_start: Option<std::time::Instant>,
}

impl WlState {
    fn target_temp(&self) -> f64 {
        if self.target.enabled {
            self.target.temp_k.clamp(2000, 6500) as f64
        } else {
            NEUTRAL_TEMP_K
        }
    }

    fn is_fading(&self) -> bool {
        (self.current_temp - self.target_temp()).abs() > 1.0
    }

    fn begin_fade(&mut self, next: NightLightState, qh: &QueueHandle<Self>) {
        self.target = next;
        let goal = self.target_temp();
        if (self.current_temp - goal).abs() <= 1.0 {
            self.current_temp = goal;
            self.fade_start = None;
            if !self.target.enabled {
                self.release_controls();
            } else {
                self.ensure_controls(qh);
                self.apply_all_ramps();
            }
            return;
        }
        self.start_temp = self.current_temp;
        self.fade_start = Some(std::time::Instant::now());
        // Acquire gamma controls immediately at current temp so turning ON never flashes.
        self.ensure_controls(qh);
        self.apply_all_ramps();
    }

    fn step_fade(&mut self) {
        let Some(t0) = self.fade_start else {
            return;
        };
        let elapsed = t0.elapsed().as_secs_f64() * 1000.0;
        let p = (elapsed / FADE_DURATION_MS).clamp(0.0, 1.0);
        // Cubic ease-out
        let eased = 1.0 - (1.0 - p).powi(3);
        let goal = self.target_temp();
        self.current_temp = self.start_temp + (goal - self.start_temp) * eased;
        self.apply_all_ramps();

        if p >= 1.0 {
            self.current_temp = goal;
            self.fade_start = None;
            if !self.target.enabled {
                self.release_controls();
            }
        }
    }

    fn release_controls(&mut self) {
        for o in &mut self.outputs {
            if let Some(ctrl) = o.control.take() {
                ctrl.destroy();
            }
            o.ramp_size = 0;
        }
    }

    fn ensure_controls(&mut self, qh: &QueueHandle<Self>) {
        let Some(mgr) = self.manager.as_ref() else {
            return;
        };
        for idx in 0..self.outputs.len() {
            if self.outputs[idx].control.is_none() {
                let output = self.outputs[idx].output.clone();
                let ctrl = mgr.get_gamma_control(&output, qh, idx);
                self.outputs[idx].control = Some(ctrl);
            }
        }
    }

    fn ensure_control_for(&mut self, idx: usize, qh: &QueueHandle<Self>) {
        if !self.target.enabled && !self.is_fading() {
            return;
        }
        let Some(mgr) = self.manager.as_ref() else {
            return;
        };
        if self.outputs[idx].control.is_none() {
            let output = self.outputs[idx].output.clone();
            let ctrl = mgr.get_gamma_control(&output, qh, idx);
            self.outputs[idx].control = Some(ctrl);
        } else if self.outputs[idx].ramp_size > 0 {
            self.apply_ramp_to(idx);
        }
    }

    fn apply_all_ramps(&mut self) {
        for i in 0..self.outputs.len() {
            self.apply_ramp_to(i);
        }
    }

    fn apply_ramp_to(&mut self, idx: usize) {
        let Some(entry) = self.outputs.get(idx) else {
            return;
        };
        let Some(ctrl) = entry.control.as_ref() else {
            return;
        };
        let size = entry.ramp_size;
        if size == 0 {
            return;
        }
        let (r_mul, g_mul, b_mul) = kelvin_to_rgb_mul(self.current_temp.round() as u32);
        if let Some(fd) = create_gamma_memfd(size, r_mul, g_mul, b_mul) {
            ctrl.set_gamma(fd.as_fd());
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for WlState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => {
                if interface == "zwlr_gamma_control_manager_v1" {
                    let mgr =
                        registry.bind::<ZwlrGammaControlManagerV1, _, _>(name, version.min(1), qh, ());
                    state.manager = Some(mgr);
                    if state.target.enabled || state.is_fading() {
                        state.ensure_controls(qh);
                        state.apply_all_ramps();
                    }
                } else if interface == "wl_output" {
                    let output = registry.bind::<WlOutput, _, _>(name, version.min(4), qh, ());
                    let idx = state.outputs.len();
                    state.outputs.push(OutputGamma {
                        global_name: name,
                        output,
                        control: None,
                        ramp_size: 0,
                    });
                    if state.target.enabled && state.manager.is_some() {
                        state.ensure_control_for(idx, qh);
                    }
                }
            }
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(pos) = state.outputs.iter().position(|o| o.global_name == name) {
                    if let Some(ctrl) = state.outputs[pos].control.take() {
                        ctrl.destroy();
                    }
                    state.outputs[pos].output.release();
                    state.outputs.remove(pos);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlOutput, ()> for WlState {
    fn event(_: &mut Self, _: &WlOutput, _: <WlOutput as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrGammaControlManagerV1, ()> for WlState {
    fn event(_: &mut Self, _: &ZwlrGammaControlManagerV1, _: <ZwlrGammaControlManagerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrGammaControlV1, usize> for WlState {
    fn event(
        state: &mut Self,
        ctrl: &ZwlrGammaControlV1,
        event: zwlr_gamma_control_v1::Event,
        idx: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_gamma_control_v1::Event::GammaSize { size } => {
                if let Some(entry) = state.outputs.get_mut(*idx) {
                    entry.ramp_size = size as usize;
                }
                state.apply_ramp_to(*idx);
            }
            zwlr_gamma_control_v1::Event::Failed => {
                if let Some(entry) = state.outputs.get_mut(*idx) {
                    entry.control = None;
                    entry.ramp_size = 0;
                }
                ctrl.destroy();
            }
            _ => {}
        }
    }
}

/// Tanner Helland's blackbody approximation: color temperature (K) → normalized RGB multipliers.
fn kelvin_to_rgb_mul(temp_k: u32) -> (f64, f64, f64) {
    let t = (temp_k.clamp(1000, 10000) as f64) / 100.0;
    let r = if t <= 66.0 {
        255.0
    } else {
        (329.698727446 * (t - 60.0).powf(-0.1332047592)).clamp(0.0, 255.0)
    };
    let g = if t <= 66.0 {
        (99.4708025861 * t.ln() - 161.1195681661).clamp(0.0, 255.0)
    } else {
        (288.1221695283 * (t - 60.0).powf(-0.0755148492)).clamp(0.0, 255.0)
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        (138.5177312231 * (t - 10.0).ln() - 305.0447927307).clamp(0.0, 255.0)
    };
    (r / 255.0, g / 255.0, b / 255.0)
}

fn create_gamma_memfd(size: usize, r_mul: f64, g_mul: f64, b_mul: f64) -> Option<OwnedFd> {
    let name = CString::new("expd-gamma").ok()?;
    let raw_fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
    if raw_fd < 0 {
        return None;
    }
    let mut file = unsafe { std::fs::File::from_raw_fd(raw_fd) };
    let mut bytes = Vec::with_capacity(size * 3 * 2);
    let max_idx = (size.saturating_sub(1)).max(1) as f64;
    for ch_mul in [r_mul, g_mul, b_mul] {
        for i in 0..size {
            let v = ((i as f64 / max_idx) * ch_mul * u16::MAX as f64)
                .round()
                .clamp(0.0, u16::MAX as f64) as u16;
            bytes.extend_from_slice(&v.to_ne_bytes());
        }
    }
    file.write_all(&bytes).ok()?;
    unsafe { libc::lseek(file.as_raw_fd(), 0, libc::SEEK_SET) };
    Some(file.into())
}

pub type StatusFn = Arc<dyn Fn(&NightLightStatus) + Send + Sync>;

pub struct NightLightHandle {
    desired: Arc<Mutex<NightLightDesired>>,
    stop: Arc<AtomicBool>,
    wake_fd: i32,
    on_status: StatusFn,
}

impl Drop for NightLightHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.wake();
        unsafe { libc::close(self.wake_fd) };
    }
}

impl NightLightHandle {
    pub fn spawn(
        initial_enabled: bool,
        initial_schedule: Vec<NightLightStop>,
        on_status: impl Fn(&NightLightStatus) + Send + Sync + 'static,
    ) -> Arc<Self> {
        let mut fds = [0i32; 2];
        let pipe_ok = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } == 0;
        let (wake_rd, wake_wr) = if pipe_ok { (fds[0], fds[1]) } else { (-1, -1) };

        let schedule = normalize_schedule(&initial_schedule);
        let desired = Arc::new(Mutex::new(NightLightDesired {
            enabled: initial_enabled,
            schedule,
            override_temp_k: None,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let on_status: StatusFn = Arc::new(on_status);

        let desired_t = Arc::clone(&desired);
        let stop_t = Arc::clone(&stop);
        let status_t = Arc::clone(&on_status);

        let _ = std::thread::Builder::new()
            .name("nightlight".into())
            .spawn(move || {
                run_loop(wake_rd, desired_t, stop_t, status_t);
                if wake_rd >= 0 {
                    unsafe { libc::close(wake_rd) };
                }
            });

        let handle = Arc::new(Self {
            desired,
            stop,
            wake_fd: wake_wr,
            on_status,
        });
        handle.emit_status();
        handle
    }

    fn wake(&self) {
        if self.wake_fd >= 0 {
            let b = [1u8];
            unsafe { libc::write(self.wake_fd, b.as_ptr().cast(), 1) };
        }
    }

    pub fn snapshot_status(&self) -> NightLightStatus {
        let d = self
            .desired
            .lock()
            .map(|g| g.clone())
            .unwrap_or(NightLightDesired {
                enabled: false,
                schedule: Vec::new(),
                override_temp_k: None,
            });
        let eval = evaluate_schedule(&d.schedule, current_local_minutes());
        if let Some(k) = d.override_temp_k {
            let clamped = k.clamp(2200, 6500);
            let intensity = ((6500.0 - clamped as f64) / 4300.0 * 100.0).clamp(0.0, 100.0);
            NightLightStatus {
                enabled: d.enabled,
                current_kelvin: if d.enabled { clamped } else { 6500 },
                current_intensity: if d.enabled { intensity } else { 0.0 },
                direction: 0,
                schedule: d.schedule,
            }
        } else {
            NightLightStatus {
                enabled: d.enabled,
                current_kelvin: if d.enabled { eval.kelvin } else { 6500 },
                current_intensity: if d.enabled { eval.intensity } else { 0.0 },
                direction: if d.enabled { eval.direction } else { 0 },
                schedule: d.schedule,
            }
        }
    }

    fn emit_status(&self) {
        let st = self.snapshot_status();
        (self.on_status)(&st);
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Ok(mut g) = self.desired.lock() {
            g.enabled = enabled;
            g.override_temp_k = None;
        }
        self.emit_status();
        self.wake();
    }

    pub fn set_schedule(&self, schedule: Vec<NightLightStop>) {
        if let Ok(mut g) = self.desired.lock() {
            g.schedule = normalize_schedule(&schedule);
            g.override_temp_k = None;
        }
        self.emit_status();
        self.wake();
    }

    pub fn apply(&self, enabled: bool, temp_k: u32) {
        if let Ok(mut g) = self.desired.lock() {
            g.enabled = enabled;
            g.override_temp_k = Some(temp_k.clamp(2200, 6500));
        }
        self.emit_status();
        self.wake();
    }
}

fn eval_desired_state(d: &NightLightDesired) -> NightLightState {
    if !d.enabled {
        return NightLightState {
            enabled: false,
            temp_k: 6500,
        };
    }
    if let Some(k) = d.override_temp_k {
        return NightLightState {
            enabled: true,
            temp_k: k.clamp(2200, 6500),
        };
    }
    let eval = evaluate_schedule(&d.schedule, current_local_minutes());
    NightLightState {
        enabled: eval.kelvin < 6500,
        temp_k: eval.kelvin,
    }
}

fn run_loop(
    wake_rd: i32,
    desired: Arc<Mutex<NightLightDesired>>,
    stop: Arc<AtomicBool>,
    on_status: StatusFn,
) {
    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(err) => {
            warn!("nightlight: Wayland connect failed: {err}");
            return;
        }
    };
    let mut eq = conn.new_event_queue::<WlState>();
    let qh = eq.handle();
    let display = conn.display();
    let _registry = display.get_registry(&qh, ());

    let initial_d = desired
        .lock()
        .map(|g| g.clone())
        .unwrap_or(NightLightDesired {
            enabled: false,
            schedule: Vec::new(),
            override_temp_k: None,
        });
    let initial = eval_desired_state(&initial_d);
    let init_temp = if initial.enabled {
        initial.temp_k.clamp(2000, 6500) as f64
    } else {
        NEUTRAL_TEMP_K
    };
    let mut state = WlState {
        manager: None,
        outputs: Vec::new(),
        target: initial,
        current_temp: init_temp,
        start_temp: init_temp,
        fade_start: None,
    };

    if let Err(err) = eq.roundtrip(&mut state) {
        warn!("nightlight: initial roundtrip failed: {err}");
        return;
    }
    if state.manager.is_none() {
        warn!("nightlight: compositor does not expose zwlr_gamma_control_manager_v1");
        return;
    }
    info!("nightlight: native wlr-gamma-control ready ({} output(s))", state.outputs.len());

    let mut last_eval_at = std::time::Instant::now();

    loop {
        let _ = eq.flush();
        let wl_fd = conn.as_fd().as_raw_fd();
        let mut pfds = [
            libc::pollfd {
                fd: wl_fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: wake_rd,
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let is_enabled = desired.lock().map(|g| g.enabled).unwrap_or(false);
        let timeout_ms = if state.fade_start.is_some() {
            FADE_TICK_MS
        } else if is_enabled {
            30_000
        } else {
            -1
        };
        let rc = unsafe { libc::poll(pfds.as_mut_ptr(), 2, timeout_ms) };
        if rc < 0 {
            continue;
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if (pfds[1].revents & libc::POLLIN) != 0 {
            let mut buf = [0u8; 64];
            unsafe { libc::read(wake_rd, buf.as_mut_ptr().cast(), buf.len()) };
            if let Ok(g) = desired.lock() {
                let next_st = eval_desired_state(&g);
                state.begin_fade(next_st, &qh);
            }
            last_eval_at = std::time::Instant::now();
            let _ = eq.flush();
        } else if is_enabled && last_eval_at.elapsed() >= std::time::Duration::from_secs(30) {
            last_eval_at = std::time::Instant::now();
            if let Ok(g) = desired.lock() {
                let next_st = eval_desired_state(&g);
                if next_st.enabled != state.target.enabled || next_st.temp_k != state.target.temp_k {
                    state.begin_fade(next_st, &qh);
                    let _ = eq.flush();
                }
                let eval = evaluate_schedule(&g.schedule, current_local_minutes());
                on_status(&NightLightStatus {
                    enabled: g.enabled,
                    current_kelvin: if g.enabled { eval.kelvin } else { 6500 },
                    current_intensity: if g.enabled { eval.intensity } else { 0.0 },
                    direction: if g.enabled { eval.direction } else { 0 },
                    schedule: g.schedule.clone(),
                });
            }
        }
        if state.fade_start.is_some() {
            state.step_fade();
            let _ = eq.flush();
        }
        if (pfds[0].revents & libc::POLLIN) != 0 {
            if let Some(guard) = eq.prepare_read() {
                let _ = guard.read();
            }
            let _ = eq.dispatch_pending(&mut state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyclic_schedule_interpolates_across_midnight() {
        let sched = vec![
            NightLightStop { time: "07:00".into(), intensity: 0 },
            NightLightStop { time: "20:00".into(), intensity: 40 },
            NightLightStop { time: "23:00".into(), intensity: 80 },
        ];
        let e1 = evaluate_schedule(&sched, 21.5 * 60.0);
        assert_eq!(e1.direction, 1);
        assert!((e1.intensity - 60.0).abs() < 0.5);

        let e2 = evaluate_schedule(&sched, 3.0 * 60.0);
        assert_eq!(e2.direction, -1);
        assert!((e2.intensity - 40.0).abs() < 0.5);
    }

    #[test]
    fn kelvin_warm_reduces_blue_more_than_red() {
        let (r, g, b) = kelvin_to_rgb_mul(3500);
        assert!(r > g && g > b, "expected r>g>b at 3500K, got ({r}, {g}, {b})");
        let (r2, g2, b2) = kelvin_to_rgb_mul(6500);
        assert!(r2 > 0.95 && g2 > 0.95 && b2 > 0.95);
    }
}
