//! Single-instance POSIX `flock` guard (`$XDG_RUNTIME_DIR/expd.lock`), `--replace` handoff,
//! and detached `systemd-run` self-restart (ported from `host/InstanceLock.h` & `ShellBridge.cpp`).

use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct InstanceLock {
    fd: Option<OwnedFd>,
}

impl InstanceLock {
    pub fn try_acquire() -> Option<Self> {
        let path = expd_core::paths::instance_lock_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let cpath = CString::new(path.to_string_lossy().as_bytes()).ok()?;
        let raw = unsafe {
            libc::open(
                cpath.as_ptr(),
                libc::O_CREAT | libc::O_RDWR | libc::O_CLOEXEC,
                0o600,
            )
        };
        if raw < 0 {
            return None;
        }
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        let rc = unsafe { libc::flock(fd.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            return None;
        }
        Some(Self { fd: Some(fd) })
    }

    /// Ask an existing instance to quit via IPC, then wait up to `timeout` to acquire the lock.
    pub fn acquire_replacing(timeout: Duration) -> Option<Self> {
        if let Some(lock) = Self::try_acquire() {
            return Some(lock);
        }
        let _ = expd_core::ipc::send_cli_command("quit");
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(lock) = Self::try_acquire() {
                return Some(lock);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }

    pub fn release(&mut self) {
        if let Some(fd) = self.fd.take() {
            unsafe {
                libc::flock(fd.as_raw_fd(), libc::LOCK_UN);
            }
        }
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        self.release();
    }
}

/// Detached self-restart via `systemd-run --user --collect --quiet` (falling back to direct
/// spawn), stripping `NOTIFY_SOCKET`, `INVOCATION_ID`, and `JOURNAL_STREAM` so systemd does not
/// tie the replacement process's lifetime to the exiting unit.
pub fn spawn_detached_restart(extra_args: &[String]) -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let env_vars: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| !matches!(k.as_str(), "NOTIFY_SOCKET" | "INVOCATION_ID" | "JOURNAL_STREAM"))
        .collect();

    if expd_core::util::find_in_path("systemd-run") {
        let mut cmd = Command::new("systemd-run");
        cmd.args(["--user", "--collect", "--quiet", "--"])
            .arg(&exe)
            .arg("--replace")
            .args(extra_args)
            .env_clear()
            .envs(env_vars.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if cmd.spawn().is_ok() {
            return Ok(());
        }
    }

    let mut cmd = Command::new(&exe);
    cmd.arg("--replace")
        .args(extra_args)
        .env_clear()
        .envs(env_vars.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn()?;
    Ok(())
}

/// Linux glibc arena tuning + `SIGPIPE` ignore (ported from `host/main.cpp`).
pub fn init_process_hygiene() {
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        #[cfg(target_env = "gnu")]
        {
            const M_TRIM_THRESHOLD: libc::c_int = -1;
            const M_ARENA_MAX: libc::c_int = -8;
            libc::mallopt(M_ARENA_MAX, 2);
            libc::mallopt(M_TRIM_THRESHOLD, 128 * 1024);
        }
    }
}
