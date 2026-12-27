use crate::sounds::{KeyKind, RtShared, SoundTrigger};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

// Standard Linux input event types & codes (from <linux/input-event-codes.h>).
const EV_KEY: u16 = 0x01;
const EV_REL: u16 = 0x02;
const EV_ABS: u16 = 0x03;

const REL_X: u16 = 0x00;
const REL_Y: u16 = 0x01;
const REL_HWHEEL: u16 = 0x06;
const REL_WHEEL: u16 = 0x08;
const REL_WHEEL_HI_RES: u16 = 0x0b;
const REL_HWHEEL_HI_RES: u16 = 0x0c;

const HI_RES_NOTCH_UNITS: i32 = 120;
const SCROLL_MIN_INTERVAL_MS: u64 = 18;

const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;

const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;
const BTN_SIDE: u16 = 0x113;
const BTN_EXTRA: u16 = 0x114;
const BTN_TOUCH: u16 = 0x14a;

const KEY_ESC: u16 = 1;
const KEY_BACKSPACE: u16 = 14;
const KEY_Q: u16 = 16;
const KEY_ENTER: u16 = 28;
const KEY_A: u16 = 30;
const KEY_Z: u16 = 44;
const KEY_SPACE: u16 = 57;
const KEY_KPENTER: u16 = 96;
const KEY_DELETE: u16 = 111;
const KEY_MAX_KEYBOARD: u16 = 248;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct InputAbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

const fn ioc_read(ty: u8, nr: u8, size: usize) -> libc::Ioctl {
    (((2u64) << 30) | ((size as u64) << 16) | ((ty as u64) << 8) | (nr as u64)) as libc::Ioctl
}

const fn eviocgbit(ev: u8, len: usize) -> libc::Ioctl {
    ioc_read(b'E', 0x20 + ev, len)
}

const fn eviocgabs(abs: u8) -> libc::Ioctl {
    ioc_read(b'E', 0x40 + abs, std::mem::size_of::<InputAbsInfo>())
}

#[inline]
fn bit_is_set(bits: &[u8], bit: usize) -> bool {
    (bits.get(bit / 8).copied().unwrap_or(0) & (1u8 << (bit % 8))) != 0
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EvdevProbeResult {
    pub available: bool,
    pub permission_denied: bool,
    pub device_count: usize,
}

#[derive(Clone, Copy)]
struct DeviceCaps {
    has_keys: bool,
    has_mouse_buttons: bool,
    has_rel_xy: bool,
    has_rel_wheel: bool,
    has_rel_wheel_hi_res: bool,
    has_rel_hwheel: bool,
    has_rel_hwheel_hi_res: bool,
    has_touchpad_abs: bool,
    abs_scale_x: f32,
    abs_scale_y: f32,
}

impl DeviceCaps {
    fn is_interesting(self) -> bool {
        self.has_keys
            || self.has_mouse_buttons
            || self.has_rel_xy
            || self.has_rel_wheel
            || self.has_rel_hwheel
            || self.has_touchpad_abs
    }
}

struct OpenDevice {
    fd: i32,
    caps: DeviceCaps,
    touch_down: bool,
    last_abs_x: Option<i32>,
    last_abs_y: Option<i32>,
    wheel_hi_accum: i32,
    hwheel_hi_accum: i32,
    last_scroll_at: Option<Instant>,
}

impl Drop for OpenDevice {
    fn drop(&mut self) {
        if self.fd >= 0 {
            unsafe { libc::close(self.fd) };
            self.fd = -1;
        }
    }
}

fn list_event_paths() -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir("/dev/input") else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name();
        if let Some(s) = name.to_str()
            && s.starts_with("event")
            && s.len() > 5
            && s[5..].bytes().all(|b| b.is_ascii_digit())
        {
            paths.push(entry.path());
        }
    }
    paths.sort();
    paths
}

fn open_evdev_fd(path: &Path) -> Result<i32, i32> {
    let Ok(cpath) = CString::new(path.as_os_str().as_bytes()) else {
        return Err(libc::EINVAL);
    };
    let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC) };
    if fd < 0 {
        let err = std::io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(libc::EIO);
        Err(err)
    } else {
        Ok(fd)
    }
}

fn query_caps(fd: i32) -> Option<DeviceCaps> {
    let mut ev_bits = [0u8; 8];
    if unsafe { libc::ioctl(fd, eviocgbit(0, ev_bits.len()), ev_bits.as_mut_ptr()) } < 0 {
        return None;
    }

    let mut key_bits = [0u8; 96];
    let has_ev_key = bit_is_set(&ev_bits, EV_KEY as usize);
    if has_ev_key {
        let _ = unsafe { libc::ioctl(fd, eviocgbit(EV_KEY as u8, key_bits.len()), key_bits.as_mut_ptr()) };
    }

    let mut rel_bits = [0u8; 4];
    let has_ev_rel = bit_is_set(&ev_bits, EV_REL as usize);
    if has_ev_rel {
        let _ = unsafe { libc::ioctl(fd, eviocgbit(EV_REL as u8, rel_bits.len()), rel_bits.as_mut_ptr()) };
    }

    let mut abs_bits = [0u8; 8];
    let has_ev_abs = bit_is_set(&ev_bits, EV_ABS as usize);
    if has_ev_abs {
        let _ = unsafe { libc::ioctl(fd, eviocgbit(EV_ABS as u8, abs_bits.len()), abs_bits.as_mut_ptr()) };
    }

    // Real keyboards expose standard alpha + space/enter keys.
    let has_keys = has_ev_key
        && (bit_is_set(&key_bits, KEY_A as usize)
            || bit_is_set(&key_bits, KEY_Q as usize)
            || bit_is_set(&key_bits, KEY_Z as usize)
            || (bit_is_set(&key_bits, KEY_SPACE as usize) && bit_is_set(&key_bits, KEY_ENTER as usize)));

    let has_mouse_buttons = has_ev_key
        && (bit_is_set(&key_bits, BTN_LEFT as usize) || bit_is_set(&key_bits, BTN_RIGHT as usize));

    let has_rel_xy = has_ev_rel
        && bit_is_set(&rel_bits, REL_X as usize)
        && bit_is_set(&rel_bits, REL_Y as usize);

    let has_rel_wheel_hi_res = has_ev_rel && bit_is_set(&rel_bits, REL_WHEEL_HI_RES as usize);
    let has_rel_wheel = has_rel_wheel_hi_res
        || (has_ev_rel && bit_is_set(&rel_bits, REL_WHEEL as usize));
    let has_rel_hwheel_hi_res = has_ev_rel && bit_is_set(&rel_bits, REL_HWHEEL_HI_RES as usize);
    let has_rel_hwheel = has_rel_hwheel_hi_res
        || (has_ev_rel && bit_is_set(&rel_bits, REL_HWHEEL as usize));

    let has_touchpad_abs = has_ev_abs
        && has_ev_key
        && bit_is_set(&key_bits, BTN_TOUCH as usize)
        && bit_is_set(&abs_bits, ABS_X as usize)
        && bit_is_set(&abs_bits, ABS_Y as usize);

    let mut abs_scale_x = 0.35f32;
    let mut abs_scale_y = 0.35f32;
    if has_touchpad_abs {
        let mut info_x = InputAbsInfo::default();
        if unsafe { libc::ioctl(fd, eviocgabs(ABS_X as u8), &mut info_x) } >= 0 {
            let span = (info_x.maximum - info_x.minimum).max(1) as f32;
            abs_scale_x = (1400.0 / span).clamp(0.05, 4.0);
        }
        let mut info_y = InputAbsInfo::default();
        if unsafe { libc::ioctl(fd, eviocgabs(ABS_Y as u8), &mut info_y) } >= 0 {
            let span = (info_y.maximum - info_y.minimum).max(1) as f32;
            abs_scale_y = (900.0 / span).clamp(0.05, 4.0);
        }
    }

    Some(DeviceCaps {
        has_keys,
        has_mouse_buttons,
        has_rel_xy,
        has_rel_wheel,
        has_rel_wheel_hi_res,
        has_rel_hwheel,
        has_rel_hwheel_hi_res,
        has_touchpad_abs,
        abs_scale_x,
        abs_scale_y,
    })
}

/// Lightweight one-shot probe of `/dev/input/event*` readability (runs even when sounds are off
/// so Quick Settings can show the `input` group hint upfront without keeping fds open).
pub fn probe_evdev_access() -> EvdevProbeResult {
    let paths = list_event_paths();
    if paths.is_empty() {
        return EvdevProbeResult::default();
    }
    let mut any_denied = false;
    let mut usable = 0usize;
    for path in paths {
        match open_evdev_fd(&path) {
            Ok(fd) => {
                if let Some(caps) = query_caps(fd)
                    && caps.is_interesting()
                {
                    usable += 1;
                }
                unsafe { libc::close(fd) };
            }
            Err(err) if err == libc::EACCES || err == libc::EPERM => {
                any_denied = true;
            }
            Err(_) => {}
        }
    }
    EvdevProbeResult {
        available: usable > 0,
        permission_denied: usable == 0 && any_denied,
        device_count: usable,
    }
}

/// Pure classifier for physical key category (never logs or stores key identity).
#[inline]
pub fn classify_key_code(code: u16) -> Option<KeyKind> {
    if code == 0 || code > KEY_MAX_KEYBOARD {
        return None;
    }
    match code {
        KEY_SPACE | KEY_ENTER | KEY_KPENTER => Some(KeyKind::SpaceEnter),
        KEY_BACKSPACE | KEY_ESC | KEY_DELETE => Some(KeyKind::BackEsc),
        _ => Some(KeyKind::Normal),
    }
}

#[inline]
pub fn is_mouse_button(code: u16) -> bool {
    matches!(code, BTN_LEFT | BTN_RIGHT | BTN_MIDDLE | BTN_SIDE | BTN_EXTRA)
}

pub(crate) struct EvdevSession {
    stop: Arc<AtomicBool>,
    wake_wr: i32,
    join: Option<std::thread::JoinHandle<()>>,
}

impl EvdevSession {
    pub(crate) fn start(
        shared: Arc<RtShared>,
        status_cb: impl Fn(EvdevProbeResult) + Send + 'static,
    ) -> Self {
        let mut wake_fds = [0i32; 2];
        let pipe_ok = unsafe { libc::pipe2(wake_fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } == 0;
        let (wake_rd, wake_wr) = if pipe_ok { (wake_fds[0], wake_fds[1]) } else { (-1, -1) };

        let stop = Arc::new(AtomicBool::new(false));
        let stop_t = Arc::clone(&stop);

        let join = std::thread::Builder::new()
            .name("evdev-ui-sounds".into())
            .spawn(move || {
                run_evdev_loop(wake_rd, stop_t, shared, &status_cb);
                if wake_rd >= 0 {
                    unsafe { libc::close(wake_rd) };
                }
            })
            .ok();

        Self {
            stop,
            wake_wr,
            join,
        }
    }

    pub(crate) fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if self.wake_wr >= 0 {
            let b = [1u8];
            unsafe { libc::write(self.wake_wr, b.as_ptr().cast(), 1) };
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        if self.wake_wr >= 0 {
            unsafe { libc::close(self.wake_wr) };
            self.wake_wr = -1;
        }
    }
}

impl Drop for EvdevSession {
    fn drop(&mut self) {
        self.stop();
    }
}

fn rescan_devices(devices: &mut HashMap<PathBuf, OpenDevice>) -> EvdevProbeResult {
    let paths = list_event_paths();
    let mut present = std::collections::HashSet::with_capacity(paths.len());
    let mut any_denied = false;

    for path in paths {
        present.insert(path.clone());
        if devices.contains_key(&path) {
            continue;
        }
        match open_evdev_fd(&path) {
            Ok(fd) => {
                if let Some(caps) = query_caps(fd)
                    && caps.is_interesting()
                {
                    devices.insert(
                        path,
                        OpenDevice {
                            fd,
                            caps,
                            touch_down: false,
                            last_abs_x: None,
                            last_abs_y: None,
                            wheel_hi_accum: 0,
                            hwheel_hi_accum: 0,
                            last_scroll_at: None,
                        },
                    );
                } else {
                    unsafe { libc::close(fd) };
                }
            }
            Err(err) if err == libc::EACCES || err == libc::EPERM => {
                any_denied = true;
            }
            Err(_) => {}
        }
    }

    devices.retain(|p, _| present.contains(p));
    let count = devices.len();
    EvdevProbeResult {
        available: count > 0,
        permission_denied: count == 0 && any_denied,
        device_count: count,
    }
}

fn run_evdev_loop(
    wake_rd: i32,
    stop: Arc<AtomicBool>,
    shared: Arc<RtShared>,
    status_cb: &dyn Fn(EvdevProbeResult),
) {
    // Hot-plug pipe fed by `notify` watching `/dev/input`
    let mut hotplug_fds = [0i32; 2];
    let hp_ok = unsafe { libc::pipe2(hotplug_fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } == 0;
    let (hp_rd, hp_wr) = if hp_ok { (hotplug_fds[0], hotplug_fds[1]) } else { (-1, -1) };

    let _watcher: Option<RecommendedWatcher> = if hp_wr >= 0 {
        let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(ev) = res
                && matches!(
                    ev.kind,
                    EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(_)
                )
            {
                let b = [1u8];
                unsafe { libc::write(hp_wr, b.as_ptr().cast(), 1) };
            }
        })
        .ok();
        if let Some(ref mut watcher) = w {
            let _ = watcher.watch(Path::new("/dev/input"), RecursiveMode::NonRecursive);
        }
        w
    } else {
        None
    };

    let mut devices: HashMap<PathBuf, OpenDevice> = HashMap::new();
    let mut last_probe = rescan_devices(&mut devices);
    status_cb(last_probe);

    if last_probe.permission_denied {
        warn!(
            "sounds: cannot read /dev/input/event* (permission denied); add user to 'input' group for global mouse/keyboard sounds"
        );
    } else {
        info!(
            "sounds: evdev global input watcher active ({} input device(s))",
            last_probe.device_count
        );
    }

    let mut pfds: Vec<libc::pollfd> = Vec::with_capacity(32);
    let mut fd_order: Vec<PathBuf> = Vec::with_capacity(32);
    let mut ev_buf = [unsafe { std::mem::zeroed::<libc::input_event>() }; 64];
    let mut pending_rescan_at: Option<Instant> = None;

    while !stop.load(Ordering::Relaxed) {
        pfds.clear();
        fd_order.clear();

        if wake_rd >= 0 {
            pfds.push(libc::pollfd {
                fd: wake_rd,
                events: libc::POLLIN,
                revents: 0,
            });
        }
        if hp_rd >= 0 {
            pfds.push(libc::pollfd {
                fd: hp_rd,
                events: libc::POLLIN,
                revents: 0,
            });
        }
        let dev_start_idx = pfds.len();
        for (path, dev) in &devices {
            pfds.push(libc::pollfd {
                fd: dev.fd,
                events: libc::POLLIN,
                revents: 0,
            });
            fd_order.push(path.clone());
        }

        let timeout_ms = if let Some(deadline) = pending_rescan_at {
            let rem = deadline.saturating_duration_since(Instant::now());
            rem.as_millis().min(1000) as i32
        } else {
            -1
        };

        let rc = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, timeout_ms) };
        if stop.load(Ordering::Relaxed) {
            break;
        }

        if rc < 0 {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if err == libc::EINTR {
                continue;
            }
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }

        // Drain wake pipe
        if wake_rd >= 0 && !pfds.is_empty() && (pfds[0].revents & libc::POLLIN) != 0 {
            let mut b = [0u8; 32];
            unsafe { libc::read(wake_rd, b.as_mut_ptr().cast(), b.len()) };
            if stop.load(Ordering::Relaxed) {
                break;
            }
        }

        // Drain hot-plug notifications (debounce 250 ms so udev finishes setting group permissions)
        let hp_idx = usize::from(wake_rd >= 0);
        if hp_rd >= 0 && pfds.len() > hp_idx && (pfds[hp_idx].revents & libc::POLLIN) != 0 {
            let mut b = [0u8; 64];
            unsafe { libc::read(hp_rd, b.as_mut_ptr().cast(), b.len()) };
            pending_rescan_at = Some(Instant::now() + Duration::from_millis(250));
        }

        let mut disconnected: Vec<PathBuf> = Vec::new();
        let click_on = shared.mouse_click_enabled();
        let key_on = shared.key_press_enabled();
        let move_on = shared.mouse_move_enabled();
        let scroll_on = shared.scroll_wheel_enabled();
        let hscroll_on = scroll_on && shared.scroll_horizontal_enabled();

        for (i, path) in fd_order.iter().enumerate() {
            let revents = pfds[dev_start_idx + i].revents;
            if revents == 0 {
                continue;
            }
            if (revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
                disconnected.push(path.clone());
                continue;
            }
            if (revents & libc::POLLIN) == 0 {
                continue;
            }

            let Some(dev) = devices.get_mut(path) else {
                continue;
            };
            let ev_size = std::mem::size_of::<libc::input_event>();
            let mut batch_dx_tenths = 0i32;
            let mut batch_dy_tenths = 0i32;

            loop {
                let n = unsafe {
                    libc::read(
                        dev.fd,
                        ev_buf.as_mut_ptr().cast(),
                        ev_buf.len() * ev_size,
                    )
                };
                if n <= 0 {
                    if n < 0 {
                        let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                        if err == libc::ENODEV {
                            disconnected.push(path.clone());
                        }
                    }
                    break;
                }
                let count = (n as usize) / ev_size;
                for ev in &ev_buf[..count] {
                    match ev.type_ {
                        EV_KEY => {
                            if ev.code == BTN_TOUCH {
                                dev.touch_down = ev.value != 0;
                                if !dev.touch_down {
                                    dev.last_abs_x = None;
                                    dev.last_abs_y = None;
                                }
                            } else if is_mouse_button(ev.code) {
                                if click_on && (ev.value == 1 || ev.value == 0) {
                                    shared.push_trigger(SoundTrigger::MouseClick {
                                        down: ev.value == 1,
                                    });
                                }
                            } else if dev.caps.has_keys && key_on && ev.value == 1 {
                                // Privacy: only classify into 3 physical categories; never log codes.
                                if let Some(kind) = classify_key_code(ev.code) {
                                    shared.push_trigger(SoundTrigger::KeyPress { kind });
                                }
                            }
                        }
                        EV_REL => {
                            if move_on && ev.code == REL_X {
                                batch_dx_tenths = batch_dx_tenths.saturating_add(ev.value.saturating_mul(10));
                            } else if move_on && ev.code == REL_Y {
                                batch_dy_tenths = batch_dy_tenths.saturating_add(ev.value.saturating_mul(10));
                            } else if scroll_on && ev.value != 0 {
                                let emit_notch = |dev: &mut OpenDevice, up: bool| {
                                    let now = Instant::now();
                                    let speed = if let Some(prev) = dev.last_scroll_at {
                                        let ms = now.duration_since(prev).as_millis() as u64;
                                        if ms < SCROLL_MIN_INTERVAL_MS {
                                            return;
                                        }
                                        // 20 ms -> 1.0 (fast spin), 160+ ms -> 0.0 (single notch)
                                        (1.0 - ((ms as f32 - 20.0) / 140.0)).clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };
                                    dev.last_scroll_at = Some(now);
                                    shared.push_trigger(SoundTrigger::ScrollWheel { up, speed });
                                };

                                if ev.code == REL_WHEEL_HI_RES && dev.caps.has_rel_wheel_hi_res {
                                    // Reset accumulator immediately when reversing wheel direction.
                                    if (dev.wheel_hi_accum > 0 && ev.value < 0)
                                        || (dev.wheel_hi_accum < 0 && ev.value > 0)
                                    {
                                        dev.wheel_hi_accum = 0;
                                    }
                                    dev.wheel_hi_accum = dev.wheel_hi_accum.saturating_add(ev.value);
                                    while dev.wheel_hi_accum >= HI_RES_NOTCH_UNITS {
                                        dev.wheel_hi_accum -= HI_RES_NOTCH_UNITS;
                                        emit_notch(dev, true);
                                    }
                                    while dev.wheel_hi_accum <= -HI_RES_NOTCH_UNITS {
                                        dev.wheel_hi_accum += HI_RES_NOTCH_UNITS;
                                        emit_notch(dev, false);
                                    }
                                } else if ev.code == REL_WHEEL && !dev.caps.has_rel_wheel_hi_res {
                                    emit_notch(dev, ev.value > 0);
                                } else if hscroll_on
                                    && ev.code == REL_HWHEEL_HI_RES
                                    && dev.caps.has_rel_hwheel_hi_res
                                {
                                    if (dev.hwheel_hi_accum > 0 && ev.value < 0)
                                        || (dev.hwheel_hi_accum < 0 && ev.value > 0)
                                    {
                                        dev.hwheel_hi_accum = 0;
                                    }
                                    dev.hwheel_hi_accum = dev.hwheel_hi_accum.saturating_add(ev.value);
                                    while dev.hwheel_hi_accum >= HI_RES_NOTCH_UNITS {
                                        dev.hwheel_hi_accum -= HI_RES_NOTCH_UNITS;
                                        emit_notch(dev, true);
                                    }
                                    while dev.hwheel_hi_accum <= -HI_RES_NOTCH_UNITS {
                                        dev.hwheel_hi_accum += HI_RES_NOTCH_UNITS;
                                        emit_notch(dev, false);
                                    }
                                } else if hscroll_on
                                    && ev.code == REL_HWHEEL
                                    && !dev.caps.has_rel_hwheel_hi_res
                                {
                                    emit_notch(dev, ev.value > 0);
                                }
                            }
                        }
                        EV_ABS => {
                            if move_on && dev.caps.has_touchpad_abs && dev.touch_down {
                                if ev.code == ABS_X {
                                    if let Some(prev) = dev.last_abs_x {
                                        let d = ((ev.value - prev) as f32 * dev.caps.abs_scale_x * 10.0)
                                            .clamp(-4000.0, 4000.0)
                                            .round() as i32;
                                        batch_dx_tenths = batch_dx_tenths.saturating_add(d);
                                    }
                                    dev.last_abs_x = Some(ev.value);
                                } else if ev.code == ABS_Y {
                                    if let Some(prev) = dev.last_abs_y {
                                        let d = ((ev.value - prev) as f32 * dev.caps.abs_scale_y * 10.0)
                                            .clamp(-4000.0, 4000.0)
                                            .round() as i32;
                                        batch_dy_tenths = batch_dy_tenths.saturating_add(d);
                                    }
                                    dev.last_abs_y = Some(ev.value);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if count < ev_buf.len() {
                    break;
                }
            }

            if batch_dx_tenths != 0 || batch_dy_tenths != 0 {
                shared.add_mouse_delta_tenths(batch_dx_tenths, batch_dy_tenths);
            }
        }

        if !disconnected.is_empty() {
            for p in disconnected {
                devices.remove(&p);
            }
            pending_rescan_at = Some(Instant::now() + Duration::from_millis(150));
        }

        if let Some(deadline) = pending_rescan_at
            && Instant::now() >= deadline
        {
            pending_rescan_at = None;
            let next_probe = rescan_devices(&mut devices);
            if next_probe != last_probe {
                debug!(
                    "sounds: evdev devices updated (available={}, count={})",
                    next_probe.available, next_probe.device_count
                );
                last_probe = next_probe;
                status_cb(next_probe);
            }
        }
    }

    if hp_rd >= 0 {
        unsafe { libc::close(hp_rd) };
    }
    if hp_wr >= 0 {
        unsafe { libc::close(hp_wr) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_classifier_separates_physical_groups() {
        assert_eq!(classify_key_code(KEY_SPACE), Some(KeyKind::SpaceEnter));
        assert_eq!(classify_key_code(KEY_ENTER), Some(KeyKind::SpaceEnter));
        assert_eq!(classify_key_code(KEY_KPENTER), Some(KeyKind::SpaceEnter));
        assert_eq!(classify_key_code(KEY_BACKSPACE), Some(KeyKind::BackEsc));
        assert_eq!(classify_key_code(KEY_ESC), Some(KeyKind::BackEsc));
        assert_eq!(classify_key_code(KEY_DELETE), Some(KeyKind::BackEsc));
        assert_eq!(classify_key_code(KEY_A), Some(KeyKind::Normal));
        assert_eq!(classify_key_code(BTN_LEFT), None);
        assert!(is_mouse_button(BTN_LEFT));
        assert!(is_mouse_button(BTN_RIGHT));
        assert!(!is_mouse_button(KEY_A));
    }
}
