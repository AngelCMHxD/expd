use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use tracing::{info, warn};

fn has_bin(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|p| p.join(name).is_file()))
        .unwrap_or(false)
}

fn lock_command() -> String {
    if let Ok(exe) = std::env::current_exe() {
        let p = exe.display().to_string();
        if !p.is_empty() {
            return format!("{p} lock");
        }
    }
    "loginctl lock-session".to_string()
}

pub struct IdleHandle {
    side_by_side: bool,
    child: Mutex<Option<Child>>,
}

impl Drop for IdleHandle {
    fn drop(&mut self) {
        self.stop_child();
    }
}

impl IdleHandle {
    pub fn spawn(side_by_side: bool, lock_sec: u32, suspend_sec: u32) -> Arc<Self> {
        let h = Arc::new(Self {
            side_by_side,
            child: Mutex::new(None),
        });
        if side_by_side {
            info!("idle: side-by-side mode; skipping swayidle management");
        } else {
            h.apply(lock_sec, suspend_sec);
        }
        h
    }

    fn stop_child(&self) {
        if let Ok(mut g) = self.child.lock()
            && let Some(mut c) = g.take()
        {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    pub fn apply(&self, lock_sec: u32, suspend_sec: u32) {
        if self.side_by_side {
            return;
        }
        self.stop_child();

        if lock_sec == 0 && suspend_sec == 0 {
            info!("idle: disabled (both lock and suspend timeouts are 0)");
            return;
        }
        if !has_bin("swayidle") {
            warn!("idle: swayidle not found; install swayidle for automatic lock/suspend");
            return;
        }

        let lock_cmd = lock_command();
        let mut cmd = Command::new("swayidle");
        cmd.args(["-w", "before-sleep", &lock_cmd]);
        if lock_sec > 0 {
            cmd.args(["timeout", &lock_sec.to_string(), &lock_cmd]);
        }
        if suspend_sec > 0 {
            cmd.args(["timeout", &suspend_sec.to_string(), "systemctl suspend"]);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        match cmd.spawn() {
            Ok(c) => {
                info!(
                    "idle: started swayidle (lock={}s, suspend={}s)",
                    lock_sec, suspend_sec
                );
                if let Ok(mut g) = self.child.lock() {
                    *g = Some(c);
                }
            }
            Err(err) => {
                warn!("idle: failed to spawn swayidle: {err}");
            }
        }
    }
}
