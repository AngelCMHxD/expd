use serde::Serialize;
use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;
use std::ptr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tracing::{info, warn};
use zbus::export::ordered_stream::OrderedStreamExt;
use zbus::zvariant::OwnedObjectPath;
use zbus::{Connection, Proxy};
use zeroize::Zeroize;

const PAM_SUCCESS: c_int = 0;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;

#[repr(C)]
struct PamMessage {
    msg_style: c_int,
    msg: *const c_char,
}

#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    resp_retcode: c_int,
}

type PamConvFn = Option<
    unsafe extern "C" fn(
        num_msg: c_int,
        msg: *mut *const PamMessage,
        resp: *mut *mut PamResponse,
        appdata_ptr: *mut c_void,
    ) -> c_int,
>;

#[repr(C)]
struct PamConv {
    conv: PamConvFn,
    appdata_ptr: *mut c_void,
}

#[link(name = "pam")]
unsafe extern "C" {
    fn pam_start(
        service_name: *const c_char,
        user: *const c_char,
        pam_conversation: *const PamConv,
        pamh: *mut *mut c_void,
    ) -> c_int;
    fn pam_authenticate(pamh: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(pamh: *mut c_void, pam_status: c_int) -> c_int;
}

unsafe extern "C" fn pam_conv_cb(
    num_msg: c_int,
    msg: *mut *const PamMessage,
    resp: *mut *mut PamResponse,
    appdata_ptr: *mut c_void,
) -> c_int {
    if num_msg <= 0 || msg.is_null() || resp.is_null() || appdata_ptr.is_null() {
        return 19; // PAM_CONV_ERR
    }
    let count = num_msg as usize;
    let replies =
        unsafe { libc::calloc(count, std::mem::size_of::<PamResponse>()) as *mut PamResponse };
    if replies.is_null() {
        return 5; // PAM_BUF_ERR
    }
    let pw_ptr = appdata_ptr as *const c_char;
    for i in 0..count {
        let m = unsafe { *msg.add(i) };
        if !m.is_null()
            && matches!(unsafe { (*m).msg_style }, PAM_PROMPT_ECHO_OFF | PAM_PROMPT_ECHO_ON)
        {
            let dup = unsafe { libc::strdup(pw_ptr) };
            unsafe {
                (*replies.add(i)).resp = dup;
                (*replies.add(i)).resp_retcode = 0;
            }
        }
    }
    unsafe {
        *resp = replies;
    }
    PAM_SUCCESS
}

/// Detect a valid PAM service name portably across Arch, Fedora, Debian, Ubuntu, and openSUSE.
pub(crate) fn detect_pam_service() -> &'static str {
    for candidate in ["expd", "login", "system-auth", "common-auth", "su"] {
        if Path::new("/etc/pam.d").join(candidate).is_file() {
            return candidate;
        }
    }
    "login"
}

pub(crate) fn verify_pam_password(username: &str, password: &str) -> Result<bool, String> {
    let service = CString::new(detect_pam_service()).map_err(|e| e.to_string())?;
    let user = CString::new(username).map_err(|e| e.to_string())?;
    let pw = CString::new(password).map_err(|e| e.to_string())?;
    let mut pw_bytes = pw.into_bytes_with_nul();

    let conv = PamConv {
        conv: Some(pam_conv_cb),
        appdata_ptr: pw_bytes.as_mut_ptr() as *mut c_void,
    };
    let mut pamh: *mut c_void = ptr::null_mut();

    let start_rc = unsafe { pam_start(service.as_ptr(), user.as_ptr(), &conv, &mut pamh) };
    if start_rc != PAM_SUCCESS || pamh.is_null() {
        pw_bytes.zeroize();
        return Err(format!("pam_start failed ({start_rc})"));
    }

    let auth_rc = unsafe { pam_authenticate(pamh, 0) };
    unsafe {
        pam_end(pamh, auth_rc);
    }
    pw_bytes.zeroize();

    Ok(auth_rc == PAM_SUCCESS)
}

pub(crate) fn current_username() -> String {
    crate::util::current_username()
}

fn write_lock_state_file(locked: bool) {
    let path = crate::paths::lock_state_path();
    let _ = std::fs::write(&path, if locked { "1" } else { "0" });
}

fn read_lock_state_file() -> bool {
    std::fs::read_to_string(crate::paths::lock_state_path())
        .map(|s| s.trim() == "1")
        .unwrap_or(false)
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockState {
    pub locked: bool,
    pub restored: bool,
    pub in_grace: bool,
    pub authenticating: bool,
    pub fprint_active: bool,
    pub hint: String,
    pub error: String,
    pub is_error: bool,
    pub shake_tick: u32,
    pub user: String,
}

/// Monotonic clock that continues advancing while the system is suspended.
/// Prevents auto-lock grace windows from freezing across suspend/resume.
#[cfg(target_os = "linux")]
pub(crate) fn boottime_now() -> Duration {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut ts) };
    if rc == 0 && ts.tv_sec >= 0 && ts.tv_nsec >= 0 {
        Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32)
    } else {
        Duration::ZERO
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn boottime_now() -> Duration {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
}

struct LockData {
    state: LockState,
    /// `CLOCK_BOOTTIME` deadline after which activity unlock is denied.
    grace_until: Option<Duration>,
    grace_gen: u64,
}

struct LockInner {
    data: Mutex<LockData>,
    fprint_task: Mutex<Option<JoinHandle<()>>>,
    on_change: Arc<dyn Fn(LockState) + Send + Sync>,
    runtime: Handle,
}

impl LockInner {
    fn emit(&self) {
        let snap = self
            .data
            .lock()
            .map(|g| g.state.clone())
            .unwrap_or_default();
        (self.on_change)(snap);
    }

    fn stop_fprint(&self) {
        if let Ok(mut g) = self.fprint_task.lock()
            && let Some(handle) = g.take()
        {
            handle.abort();
        }
        if let Ok(mut d) = self.data.lock() {
            d.state.fprint_active = false;
        }
    }

    fn unlock(&self) {
        let changed = if let Ok(mut d) = self.data.lock() {
            d.grace_gen = d.grace_gen.wrapping_add(1);
            d.grace_until = None;
            if !d.state.locked {
                false
            } else {
                d.state.locked = false;
                d.state.restored = false;
                d.state.in_grace = false;
                d.state.authenticating = false;
                d.state.hint.clear();
                d.state.error.clear();
                d.state.is_error = false;
                true
            }
        } else {
            false
        };
        self.stop_fprint();
        if !changed {
            return;
        }
        write_lock_state_file(false);
        info!("lock: session unlocked");
        self.emit();
    }
}

/// Native `net.reactivated.Fprint` D-Bus fingerprint verification (zero `fprintd-verify` subprocess).
fn spawn_fprint(inner: Arc<LockInner>) {
    let inner_c = Arc::clone(&inner);
    let task = inner.runtime.spawn(async move {
        let Ok(conn) = Connection::system().await else {
            return;
        };
        let Ok(mgr) = Proxy::new(
            &conn,
            "net.reactivated.Fprint",
            "/net/reactivated/Fprint/Manager",
            "net.reactivated.Fprint.Manager",
        )
        .await
        else {
            return;
        };
        let Ok(dev_path) = mgr.call::<_, _, OwnedObjectPath>("GetDefaultDevice", &()).await else {
            return;
        };
        let Ok(dev) = Proxy::new(
            &conn,
            "net.reactivated.Fprint",
            dev_path.as_str(),
            "net.reactivated.Fprint.Device",
        )
        .await
        else {
            return;
        };

        let is_locked = inner_c
            .data
            .lock()
            .map(|d| d.state.locked && !d.state.in_grace)
            .unwrap_or(false);
        if !is_locked {
            return;
        }

        let user = current_username();
        if dev.call::<_, _, ()>("Claim", &(user.as_str(),)).await.is_err() {
            return;
        }
        let Ok(mut stream) = dev.receive_signal("VerifyStatus").await else {
            let _ = dev.call::<_, _, ()>("Release", &()).await;
            return;
        };
        if dev.call::<_, _, ()>("VerifyStart", &("any",)).await.is_err() {
            let _ = dev.call::<_, _, ()>("Release", &()).await;
            return;
        }

        if let Ok(mut d) = inner_c.data.lock() {
            d.state.fprint_active = true;
        }
        inner_c.emit();

        while let Some(msg) = stream.next().await {
            let Ok((result, done)) = msg.body().deserialize::<(String, bool)>() else {
                continue;
            };
            let lower = result.to_ascii_lowercase();
            if lower == "verify-match" {
                let _ = dev.call::<_, _, ()>("VerifyStop", &()).await;
                let _ = dev.call::<_, _, ()>("Release", &()).await;
                inner_c.unlock();
                return;
            } else if lower == "verify-no-match" {
                if let Ok(mut d) = inner_c.data.lock()
                    && d.state.locked
                {
                    d.state.hint = "Fingerprint not recognized".to_string();
                }
                inner_c.emit();
            } else if lower.contains("retry") {
                if let Ok(mut d) = inner_c.data.lock()
                    && d.state.locked
                {
                    d.state.hint = "Try scanning again".to_string();
                }
                inner_c.emit();
            }
            if done {
                // Restart verify loop if still locked so user can scan again.
                let still_locked = inner_c.data.lock().map(|d| d.state.locked).unwrap_or(false);
                let _ = dev.call::<_, _, ()>("VerifyStop", &()).await;
                if !still_locked || dev.call::<_, _, ()>("VerifyStart", &("any",)).await.is_err() {
                    break;
                }
            }
        }

        let _ = dev.call::<_, _, ()>("VerifyStop", &()).await;
        let _ = dev.call::<_, _, ()>("Release", &()).await;
        let still_locked = inner_c.data.lock().map(|d| d.state.locked).unwrap_or(false);
        if let Ok(mut d) = inner_c.data.lock() {
            d.state.fprint_active = false;
        }
        if still_locked {
            inner_c.emit();
        }
    });

    if let Ok(mut g) = inner.fprint_task.lock() {
        if let Some(old) = g.replace(task) {
            old.abort();
        }
    }
}

pub struct LockHandle {
    inner: Arc<LockInner>,
}

impl Drop for LockHandle {
    fn drop(&mut self) {
        self.inner.stop_fprint();
    }
}

impl LockHandle {
    pub fn spawn(
        runtime: &Handle,
        restore_on_boot: bool,
        on_change: impl Fn(LockState) + Send + Sync + 'static,
    ) -> Arc<Self> {
        let restored = restore_on_boot && read_lock_state_file();
        let inner = Arc::new(LockInner {
            data: Mutex::new(LockData {
                state: LockState {
                    locked: restored,
                    restored,
                    user: current_username(),
                    ..Default::default()
                },
                grace_until: None,
                grace_gen: 0,
            }),
            fprint_task: Mutex::new(None),
            on_change: Arc::new(on_change),
            runtime: runtime.clone(),
        });
        if restored {
            info!("lock: restored locked state across restart");
            spawn_fprint(Arc::clone(&inner));
        }
        Arc::new(Self { inner })
    }

    pub fn snapshot(&self) -> LockState {
        self.inner
            .data
            .lock()
            .map(|g| g.state.clone())
            .unwrap_or_default()
    }

    pub fn is_locked(&self) -> bool {
        self.inner
            .data
            .lock()
            .map(|d| d.state.locked)
            .unwrap_or(false)
    }

    pub fn lock(&self) {
        self.lock_with_grace(Duration::ZERO);
    }

    pub fn lock_with_grace(&self, grace: Duration) {
        let in_grace = !grace.is_zero();
        let now = boottime_now();
        let deadline = in_grace.then(|| now.saturating_add(grace));
        let (grace_generation, transitioned_hard_lock) = {
            let Ok(mut d) = self.inner.data.lock() else {
                return;
            };
            if d.state.locked {
                // If already locked in grace and a hard (manual/suspend/fallback) lock arrives,
                // atomically cancel grace and arm the lock immediately.
                if !in_grace && (d.state.in_grace || d.grace_until.is_some()) {
                    d.grace_gen = d.grace_gen.wrapping_add(1);
                    d.grace_until = None;
                    d.state.in_grace = false;
                    (d.grace_gen, true)
                } else {
                    return;
                }
            } else {
                d.grace_gen = d.grace_gen.wrapping_add(1);
                d.grace_until = deadline;
                d.state.locked = true;
                d.state.restored = false;
                d.state.in_grace = in_grace;
                d.state.authenticating = false;
                d.state.hint.clear();
                d.state.error.clear();
                d.state.is_error = false;
                d.state.user = current_username();
                (d.grace_gen, false)
            }
        };

        if transitioned_hard_lock {
            info!("lock: hard lock cancelled active grace period");
            self.inner.emit();
            spawn_fprint(Arc::clone(&self.inner));
            return;
        }

        write_lock_state_file(true);
        if let Some(until) = deadline {
            info!(
                "lock: session auto-locked with {}s grace period",
                grace.as_secs()
            );
            self.inner.emit();
            let inner = Arc::clone(&self.inner);
            self.inner.runtime.spawn(async move {
                loop {
                    let cur = boottime_now();
                    if cur >= until {
                        break;
                    }
                    let remaining = until.saturating_sub(cur).min(Duration::from_secs(1));
                    tokio::time::sleep(remaining).await;
                    let still_valid = inner
                        .data
                        .lock()
                        .map(|d| d.grace_gen == grace_generation && d.state.locked && d.state.in_grace)
                        .unwrap_or(false);
                    if !still_valid {
                        return;
                    }
                }
                let armed = if let Ok(mut d) = inner.data.lock() {
                    if d.grace_gen != grace_generation || !d.state.locked || !d.state.in_grace {
                        false
                    } else {
                        d.grace_until = None;
                        d.state.in_grace = false;
                        true
                    }
                } else {
                    false
                };
                if armed {
                    info!("lock: grace period expired; lock is now armed");
                    inner.emit();
                    spawn_fprint(inner);
                }
            });
        } else {
            info!("lock: session locked");
            self.inner.emit();
            spawn_fprint(Arc::clone(&self.inner));
        }
    }

    /// Atomically checks the `CLOCK_BOOTTIME` deadline and transitions from locked-in-grace
    /// to unlocked under the single lock mutex. If the deadline has passed, disarms grace
    /// immediately and returns `false`.
    pub fn unlock_if_in_grace(&self) -> bool {
        let now = boottime_now();
        let outcome = {
            let Ok(mut d) = self.inner.data.lock() else {
                return false;
            };
            if !d.state.locked || !d.state.in_grace || d.state.authenticating {
                return false;
            }
            match d.grace_until {
                Some(until) if now < until => {
                    d.grace_gen = d.grace_gen.wrapping_add(1);
                    d.grace_until = None;
                    d.state.locked = false;
                    d.state.restored = false;
                    d.state.in_grace = false;
                    d.state.authenticating = false;
                    d.state.hint.clear();
                    d.state.error.clear();
                    d.state.is_error = false;
                    true
                }
                _ => {
                    d.grace_gen = d.grace_gen.wrapping_add(1);
                    d.grace_until = None;
                    d.state.in_grace = false;
                    false
                }
            }
        };

        if outcome {
            self.inner.stop_fprint();
            write_lock_state_file(false);
            info!("lock: activity detected during grace period; unlocking");
            self.inner.emit();
            true
        } else {
            self.inner.emit();
            spawn_fprint(Arc::clone(&self.inner));
            false
        }
    }

    pub fn retry_fprint(&self) {
        let should_spawn = if let Ok(mut d) = self.inner.data.lock() {
            if !d.state.locked || d.state.in_grace {
                false
            } else {
                d.state.hint.clear();
                true
            }
        } else {
            false
        };
        if should_spawn {
            spawn_fprint(Arc::clone(&self.inner));
        }
    }

    pub fn submit_password(&self, password: String) {
        let username = {
            let Ok(mut d) = self.inner.data.lock() else {
                return;
            };
            if !d.state.locked || d.state.authenticating {
                return;
            }
            d.state.authenticating = true;
            d.state.error.clear();
            d.state.is_error = false;
            d.state.user.clone()
        };
        self.inner.emit();

        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn_blocking(move || {
            let mut pw = password;
            let res = verify_pam_password(&username, &pw);
            // Best-effort zeroing of password bytes
            unsafe {
                pw.as_bytes_mut().fill(0);
            }
            drop(pw);

            match res {
                Ok(true) => {
                    inner.unlock();
                }
                Ok(false) => {
                    if let Ok(mut d) = inner.data.lock() {
                        d.state.authenticating = false;
                        d.state.error = "Wrong password".to_string();
                        d.state.is_error = true;
                        d.state.shake_tick = d.state.shake_tick.wrapping_add(1);
                    }
                    inner.emit();
                }
                Err(err) => {
                    warn!("lock: PAM error: {err}");
                    if let Ok(mut d) = inner.data.lock() {
                        d.state.authenticating = false;
                        d.state.error = "Authentication error".to_string();
                        d.state.is_error = true;
                        d.state.shake_tick = d.state.shake_tick.wrapping_add(1);
                    }
                    inner.emit();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_handle(rt: &Handle) -> Arc<LockHandle> {
        LockHandle::spawn(rt, false, |_| {})
    }

    #[test]
    fn boottime_now_is_monotonic() {
        let a = boottime_now();
        std::thread::sleep(Duration::from_millis(5));
        let b = boottime_now();
        assert!(b >= a);
    }

    #[test]
    fn grace_unlock_succeeds_before_deadline() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let h = test_handle(rt.handle());
        h.lock_with_grace(Duration::from_secs(5));
        assert!(h.snapshot().locked);
        assert!(h.snapshot().in_grace);
        assert!(h.unlock_if_in_grace());
        assert!(!h.snapshot().locked);
        assert!(!h.snapshot().in_grace);
    }

    #[test]
    fn grace_unlock_fails_after_expiry() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let h = test_handle(rt.handle());
        h.lock_with_grace(Duration::from_millis(25));
        assert!(h.snapshot().in_grace);
        std::thread::sleep(Duration::from_millis(45));
        assert!(!h.unlock_if_in_grace());
        let snap = h.snapshot();
        assert!(snap.locked);
        assert!(!snap.in_grace);
    }

    #[test]
    fn hard_lock_cancels_active_grace() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let h = test_handle(rt.handle());
        h.lock_with_grace(Duration::from_secs(10));
        assert!(h.snapshot().in_grace);
        h.lock();
        let snap = h.snapshot();
        assert!(snap.locked);
        assert!(!snap.in_grace);
        assert!(!h.unlock_if_in_grace());
        assert!(h.snapshot().locked);
    }
}
