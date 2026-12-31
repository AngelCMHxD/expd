use crate::util::{ShmMemfd, WakePipe, WakeReader, WakeSender};
use std::os::fd::{AsFd, AsRawFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tracing::{info, warn};
use wayland_client::protocol::{wl_output::WlOutput, wl_registry};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::gamma_control::v1::client::{
    zwlr_gamma_control_manager_v1::ZwlrGammaControlManagerV1,
    zwlr_gamma_control_v1::{self, ZwlrGammaControlV1},
};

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
        for o in &mut self.outputs {
            if o.control.is_none() {
                let ctrl = mgr.get_gamma_control(&o.output, qh, o.global_name);
                o.control = Some(ctrl);
            }
        }
    }

    fn ensure_control_for_global(&mut self, global_name: u32, qh: &QueueHandle<Self>) {
        if !self.target.enabled && !self.is_fading() {
            return;
        }
        let Some(mgr) = self.manager.as_ref() else {
            return;
        };
        if let Some(o) = self
            .outputs
            .iter_mut()
            .find(|o| o.global_name == global_name)
        {
            if o.control.is_none() {
                let ctrl = mgr.get_gamma_control(&o.output, qh, o.global_name);
                o.control = Some(ctrl);
            } else if o.ramp_size > 0 {
                self.apply_ramp_by_global(global_name);
            }
        }
    }

    fn apply_all_ramps(&mut self) {
        let globals: Vec<u32> = self.outputs.iter().map(|o| o.global_name).collect();
        for g in globals {
            self.apply_ramp_by_global(g);
        }
    }

    fn apply_ramp_by_global(&mut self, global_name: u32) {
        let Some(entry) = self.outputs.iter().find(|o| o.global_name == global_name) else {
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
        if let Some(shm) = create_gamma_memfd(size, r_mul, g_mul, b_mul) {
            ctrl.set_gamma(shm.as_fd());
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
                    let mgr = registry.bind::<ZwlrGammaControlManagerV1, _, _>(
                        name,
                        version.min(1),
                        qh,
                        (),
                    );
                    state.manager = Some(mgr);
                    if state.target.enabled || state.is_fading() {
                        state.ensure_controls(qh);
                        state.apply_all_ramps();
                    }
                } else if interface == "wl_output" {
                    let output = registry.bind::<WlOutput, _, _>(name, version.min(4), qh, ());
                    state.outputs.push(OutputGamma {
                        global_name: name,
                        output,
                        control: None,
                        ramp_size: 0,
                    });
                    if (state.target.enabled || state.is_fading()) && state.manager.is_some() {
                        state.ensure_control_for_global(name, qh);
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
    fn event(
        _: &mut Self,
        _: &WlOutput,
        _: <WlOutput as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrGammaControlManagerV1, ()> for WlState {
    fn event(
        _: &mut Self,
        _: &ZwlrGammaControlManagerV1,
        _: <ZwlrGammaControlManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// Keyed by stable `wl_output` global name so removing/hot-unplugging any monitor
/// never shifts indices or corrupts `user_data` for remaining outputs.
impl Dispatch<ZwlrGammaControlV1, u32> for WlState {
    fn event(
        state: &mut Self,
        ctrl: &ZwlrGammaControlV1,
        event: zwlr_gamma_control_v1::Event,
        global_name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_gamma_control_v1::Event::GammaSize { size } => {
                if let Some(entry) = state
                    .outputs
                    .iter_mut()
                    .find(|o| o.global_name == *global_name)
                {
                    entry.ramp_size = size as usize;
                }
                state.apply_ramp_by_global(*global_name);
            }
            zwlr_gamma_control_v1::Event::Failed => {
                if let Some(entry) = state
                    .outputs
                    .iter_mut()
                    .find(|o| o.global_name == *global_name)
                {
                    entry.control = None;
                    entry.ramp_size = 0;
                }
                ctrl.destroy();
            }
            _ => {}
        }
    }
}

/// Tanner Helland's blackbody approximation: color temperature (K) -> normalized RGB multipliers.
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

fn create_gamma_memfd(size: usize, r_mul: f64, g_mul: f64, b_mul: f64) -> Option<ShmMemfd> {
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
    ShmMemfd::from_bytes("expd-gamma", &bytes).ok()
}

pub struct NightLightHandle {
    desired: Arc<Mutex<NightLightState>>,
    stop: Arc<AtomicBool>,
    wake_tx: Option<WakeSender>,
}

impl Drop for NightLightHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(tx) = &self.wake_tx {
            tx.wake();
        }
    }
}

impl NightLightHandle {
    pub fn spawn(initial_enabled: bool, initial_temp_k: u32) -> Arc<Self> {
        let (wake_rd, wake_tx) = match WakePipe::new() {
            Ok(p) => {
                let (r, w) = p.split();
                (Some(r), Some(w))
            }
            Err(_) => (None, None),
        };

        let desired = Arc::new(Mutex::new(NightLightState {
            enabled: initial_enabled,
            temp_k: initial_temp_k.clamp(2000, 6500),
        }));
        let stop = Arc::new(AtomicBool::new(false));

        let desired_t = Arc::clone(&desired);
        let stop_t = Arc::clone(&stop);

        let _ = std::thread::Builder::new()
            .name("nightlight".into())
            .spawn(move || {
                run_loop(wake_rd, desired_t, stop_t);
            });

        Arc::new(Self {
            desired,
            stop,
            wake_tx,
        })
    }

    pub fn apply(&self, enabled: bool, temp_k: u32) {
        if let Ok(mut g) = self.desired.lock() {
            g.enabled = enabled;
            g.temp_k = temp_k.clamp(2000, 6500);
        }
        if let Some(tx) = &self.wake_tx {
            tx.wake();
        }
    }
}

fn run_loop(
    wake_rd: Option<WakeReader>,
    desired: Arc<Mutex<NightLightState>>,
    stop: Arc<AtomicBool>,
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

    let initial = desired
        .lock()
        .map(|g| *g)
        .unwrap_or(NightLightState {
            enabled: false,
            temp_k: 4000,
        });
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
    info!(
        "nightlight: native wlr-gamma-control ready ({} output(s))",
        state.outputs.len()
    );

    loop {
        let _ = eq.flush();
        let wl_fd = conn.as_fd().as_raw_fd();
        let wake_fd = wake_rd.as_ref().map(|r| r.as_raw_fd()).unwrap_or(-1);
        let mut pfds = [
            libc::pollfd {
                fd: wl_fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: wake_fd,
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let nfds = if wake_fd >= 0 { 2 } else { 1 };
        let timeout_ms = if state.fade_start.is_some() {
            FADE_TICK_MS
        } else {
            -1
        };
        let rc = unsafe { libc::poll(pfds.as_mut_ptr(), nfds, timeout_ms) };
        if rc < 0 {
            continue;
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if nfds == 2 && (pfds[1].revents & libc::POLLIN) != 0 {
            if let Some(rd) = &wake_rd {
                rd.drain();
            }
            if let Ok(g) = desired.lock() {
                state.begin_fade(*g, &qh);
            }
            let _ = eq.flush();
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
    fn kelvin_warm_reduces_blue_more_than_red() {
        let (r, g, b) = kelvin_to_rgb_mul(3500);
        assert!(r > g && g > b, "expected r>g>b at 3500K, got ({r}, {g}, {b})");
        let (r2, g2, b2) = kelvin_to_rgb_mul(6500);
        assert!(r2 > 0.95 && g2 > 0.95 && b2 > 0.95);
    }
}
