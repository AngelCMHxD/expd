use std::os::fd::{AsFd, AsRawFd};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tracing::{info, warn};
use wayland_client::protocol::{wl_registry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

#[derive(Clone, Copy)]
struct IdleTimeouts {
    lock_sec: u32,
    suspend_sec: u32,
}

#[derive(Clone, Copy)]
enum NotifyKind {
    Lock,
    Suspend,
}

fn trigger_lock() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe)
            .arg("lock")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return;
    }
    let _ = Command::new("loginctl")
        .arg("lock-session")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn trigger_suspend() {
    let _ = std::thread::Builder::new()
        .name("idle-suspend".into())
        .spawn(|| {
            trigger_lock();
            std::thread::sleep(std::time::Duration::from_millis(400));
            let _ = Command::new("systemctl")
                .arg("suspend")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        });
}

struct IdleWlState {
    notifier: Option<ExtIdleNotifierV1>,
    seat: Option<WlSeat>,
    lock_notif: Option<ExtIdleNotificationV1>,
    suspend_notif: Option<ExtIdleNotificationV1>,
    timeouts: IdleTimeouts,
}

impl IdleWlState {
    fn rebuild(&mut self, qh: &QueueHandle<Self>) {
        if let Some(n) = self.lock_notif.take() {
            n.destroy();
        }
        if let Some(n) = self.suspend_notif.take() {
            n.destroy();
        }
        let (Some(notifier), Some(seat)) = (self.notifier.as_ref(), self.seat.as_ref()) else {
            return;
        };
        if self.timeouts.lock_sec > 0 {
            let ms = self.timeouts.lock_sec.saturating_mul(1000);
            self.lock_notif = Some(notifier.get_idle_notification(ms, seat, qh, NotifyKind::Lock));
        }
        if self.timeouts.suspend_sec > 0 {
            let ms = self.timeouts.suspend_sec.saturating_mul(1000);
            self.suspend_notif =
                Some(notifier.get_idle_notification(ms, seat, qh, NotifyKind::Suspend));
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for IdleWlState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            if interface == "ext_idle_notifier_v1" {
                state.notifier =
                    Some(registry.bind::<ExtIdleNotifierV1, _, _>(name, version.min(1), qh, ()));
            } else if interface == "wl_seat" && state.seat.is_none() {
                state.seat = Some(registry.bind::<WlSeat, _, _>(name, version.min(1), qh, ()));
            }
        }
    }
}

impl Dispatch<WlSeat, ()> for IdleWlState {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: <WlSeat as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtIdleNotifierV1, ()> for IdleWlState {
    fn event(
        _: &mut Self,
        _: &ExtIdleNotifierV1,
        _: <ExtIdleNotifierV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtIdleNotificationV1, NotifyKind> for IdleWlState {
    fn event(
        _: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        kind: &NotifyKind,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, ext_idle_notification_v1::Event::Idled) {
            match kind {
                NotifyKind::Lock => trigger_lock(),
                NotifyKind::Suspend => trigger_suspend(),
            }
        }
    }
}

fn run_wayland_loop(wake_rd: i32, desired: Arc<Mutex<IdleTimeouts>>, stop: Arc<AtomicBool>) {
    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(err) => {
            warn!("idle: Wayland connect failed: {err}");
            return;
        }
    };
    let mut eq = conn.new_event_queue::<IdleWlState>();
    let qh = eq.handle();
    let _registry = conn.display().get_registry(&qh, ());

    let initial = desired
        .lock()
        .map(|g| *g)
        .unwrap_or(IdleTimeouts {
            lock_sec: 0,
            suspend_sec: 0,
        });
    let mut state = IdleWlState {
        notifier: None,
        seat: None,
        lock_notif: None,
        suspend_notif: None,
        timeouts: initial,
    };

    if let Err(err) = eq.roundtrip(&mut state) {
        warn!("idle: initial roundtrip failed: {err}");
        return;
    }
    if state.notifier.is_none() || state.seat.is_none() {
        warn!("idle: compositor does not expose ext_idle_notifier_v1 or wl_seat");
        return;
    }
    state.rebuild(&qh);
    info!(
        "idle: native ext-idle-notify ready (lock={}s, suspend={}s)",
        state.timeouts.lock_sec, state.timeouts.suspend_sec
    );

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
        let rc = unsafe { libc::poll(pfds.as_mut_ptr(), 2, -1) };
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
                state.timeouts = *g;
            }
            state.rebuild(&qh);
            info!(
                "idle: updated native timers (lock={}s, suspend={}s)",
                state.timeouts.lock_sec, state.timeouts.suspend_sec
            );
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

pub struct IdleHandle {
    side_by_side: bool,
    desired: Arc<Mutex<IdleTimeouts>>,
    stop: Arc<AtomicBool>,
    wake_fd: i32,
}

impl Drop for IdleHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.wake();
        if self.wake_fd >= 0 {
            unsafe { libc::close(self.wake_fd) };
        }
    }
}

impl IdleHandle {
    pub fn spawn(side_by_side: bool, lock_sec: u32, suspend_sec: u32) -> Arc<Self> {
        let mut fds = [0i32; 2];
        let pipe_ok =
            unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } == 0;
        let (wake_rd, wake_wr) = if pipe_ok { (fds[0], fds[1]) } else { (-1, -1) };

        let desired = Arc::new(Mutex::new(IdleTimeouts {
            lock_sec,
            suspend_sec,
        }));
        let stop = Arc::new(AtomicBool::new(false));

        if side_by_side {
            info!("idle: side-by-side mode; skipping native ext-idle-notify management");
            if wake_rd >= 0 {
                unsafe { libc::close(wake_rd) };
            }
        } else {
            let desired_t = Arc::clone(&desired);
            let stop_t = Arc::clone(&stop);
            let _ = std::thread::Builder::new()
                .name("idle-notify".into())
                .spawn(move || {
                    run_wayland_loop(wake_rd, desired_t, stop_t);
                    if wake_rd >= 0 {
                        unsafe { libc::close(wake_rd) };
                    }
                });
        }

        Arc::new(Self {
            side_by_side,
            desired,
            stop,
            wake_fd: wake_wr,
        })
    }

    fn wake(&self) {
        if self.wake_fd >= 0 {
            let b = [1u8];
            unsafe { libc::write(self.wake_fd, b.as_ptr().cast(), 1) };
        }
    }

    pub fn apply(&self, lock_sec: u32, suspend_sec: u32) {
        if self.side_by_side {
            return;
        }
        if let Ok(mut g) = self.desired.lock() {
            g.lock_sec = lock_sec;
            g.suspend_sec = suspend_sec;
        }
        self.wake();
    }
}
