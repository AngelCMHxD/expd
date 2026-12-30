use serde::Serialize;
use std::ffi::{c_char, c_int, c_void, CString};
use std::process::Stdio;
use std::ptr;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::runtime::Handle;
use tracing::{info, warn};

const PAM_SUCCESS: c_int = 0;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;
const PAM_ERROR_MSG: c_int = 3;
const PAM_FAIL_DELAY: c_int = 10;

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
    fn pam_set_item(pamh: *mut c_void, item_type: c_int, item: *const c_void) -> c_int;
    fn pam_authenticate(pamh: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(pamh: *mut c_void, pam_status: c_int) -> c_int;
}

struct PamAppData {
    password: *const c_char,
    fail_delay_usec: u32,
    error_msg: Option<String>,
}

pub(crate) struct PamVerifyOutcome {
    pub authenticated: bool,
    pub fail_delay_usec: u32,
    pub error_msg: Option<String>,
}

/// Progressive non-blocking cooldown applied between consecutive failed attempts.
/// Keeps the first accidental typo instant to retry while still honoring PAM's
/// requested rate-limiting delay on repeated failures (and leaving pam_faillock intact).
pub(crate) fn compute_fail_cooldown(failed_attempts: u32, pam_delay_usec: u32) -> Duration {
    let pam_delay = Duration::from_micros(pam_delay_usec as u64);
    match failed_attempts {
        0 | 1 => Duration::from_millis(250),
        2 => {
            let target = Duration::from_millis(900);
            if pam_delay.is_zero() {
                target
            } else {
                target.min(pam_delay)
            }
        }
        3 => {
            if pam_delay.is_zero() {
                Duration::from_millis(2000)
            } else {
                pam_delay.clamp(Duration::from_millis(1500), Duration::from_millis(3000))
            }
        }
        _ => {
            let base = if pam_delay.is_zero() {
                Duration::from_millis(2000)
            } else {
                pam_delay
            };
            let mult = (failed_attempts - 2).min(3);
            (base * mult).clamp(Duration::from_millis(2000), Duration::from_millis(5000))
        }
    }
}

unsafe extern "C" fn pam_fail_delay_cb(
    retval: c_int,
    usec_delay: libc::c_uint,
    appdata_ptr: *mut c_void,
) {
    if retval != PAM_SUCCESS && !appdata_ptr.is_null() {
        let app = unsafe { &mut *(appdata_ptr as *mut PamAppData) };
        app.fail_delay_usec = app.fail_delay_usec.max(usec_delay);
    }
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
    let app = unsafe { &mut *(appdata_ptr as *mut PamAppData) };
    for i in 0..count {
        let m = unsafe { *msg.add(i) };
        if m.is_null() {
            continue;
        }
        match unsafe { (*m).msg_style } {
            PAM_PROMPT_ECHO_OFF | PAM_PROMPT_ECHO_ON => {
                let dup = unsafe { libc::strdup(app.password) };
                unsafe {
                    (*replies.add(i)).resp = dup;
                    (*replies.add(i)).resp_retcode = 0;
                }
            }
            PAM_ERROR_MSG => {
                let msg_ptr = unsafe { (*m).msg };
                if !msg_ptr.is_null() {
                    let s = unsafe { std::ffi::CStr::from_ptr(msg_ptr) }
                        .to_string_lossy()
                        .trim()
                        .to_string();
                    if !s.is_empty() {
                        app.error_msg = Some(s);
                    }
                }
            }
            _ => {}
        }
    }
    unsafe {
        *resp = replies;
    }
    PAM_SUCCESS
}

pub(crate) fn verify_pam_password(username: &str, password: &str) -> Result<PamVerifyOutcome, String> {
    let service = CString::new("system-auth").map_err(|e| e.to_string())?;
    let user = CString::new(username).map_err(|e| e.to_string())?;
    let pw = CString::new(password).map_err(|e| e.to_string())?;
    let mut pw_bytes = pw.into_bytes_with_nul();

    let mut app_data = PamAppData {
        password: pw_bytes.as_ptr() as *const c_char,
        fail_delay_usec: 0,
        error_msg: None,
    };

    let conv = PamConv {
        conv: Some(pam_conv_cb),
        appdata_ptr: (&mut app_data as *mut PamAppData).cast::<c_void>(),
    };
    let mut pamh: *mut c_void = ptr::null_mut();

    let start_rc = unsafe { pam_start(service.as_ptr(), user.as_ptr(), &conv, &mut pamh) };
    if start_rc != PAM_SUCCESS || pamh.is_null() {
        pw_bytes.fill(0);
        std::sync::atomic::compiler_fence(Ordering::SeqCst);
        return Err(format!("pam_start failed ({start_rc})"));
    }

    // Override PAM's synchronous sleep-on-failure via the official PAM_FAIL_DELAY
    // callback so the UI can give immediate feedback and handle rate-limiting
    // asynchronously without freezing the password input.
    let delay_fn: unsafe extern "C" fn(c_int, libc::c_uint, *mut c_void) = pam_fail_delay_cb;
    let _ = unsafe { pam_set_item(pamh, PAM_FAIL_DELAY, delay_fn as *const c_void) };

    let auth_rc = unsafe { pam_authenticate(pamh, 0) };
    unsafe {
        pam_end(pamh, auth_rc);
    }
    pw_bytes.fill(0);
    std::sync::atomic::compiler_fence(Ordering::SeqCst);

    Ok(PamVerifyOutcome {
        authenticated: auth_rc == PAM_SUCCESS,
        fail_delay_usec: app_data.fail_delay_usec,
        error_msg: app_data.error_msg,
    })
}

pub(crate) fn current_username() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "user".to_string())
}

fn has_bin(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|p| p.join(name).is_file()))
        .unwrap_or(false)
}

fn lock_state_path() -> std::path::PathBuf {
    let base = std::env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/tmp".to_string());
    std::path::PathBuf::from(base).join("expd-lock-state")
}

fn write_lock_state_file(locked: bool) {
    let path = lock_state_path();
    let _ = std::fs::write(&path, if locked { "1" } else { "0" });
}

fn read_lock_state_file() -> bool {
    std::fs::read_to_string(lock_state_path())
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
    pub waiting_cooldown: bool,
    pub fprint_active: bool,
    pub hint: String,
    pub error: String,
    pub is_error: bool,
    pub shake_tick: u32,
    pub user: String,
}

#[derive(Default)]
struct AuthThrottle {
    failed_attempts: u32,
    cooldown_until: Option<Instant>,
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
    throttle: Mutex<AuthThrottle>,
    fprint_child: Mutex<Option<Child>>,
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
        if let Ok(mut g) = self.fprint_child.lock()
            && let Some(mut c) = g.take()
        {
            let _ = c.start_kill();
        }
        if let Ok(mut d) = self.data.lock() {
            d.state.fprint_active = false;
        }
    }

    fn unlock(&self) {
        if let Ok(mut t) = self.throttle.lock() {
            t.failed_attempts = 0;
            t.cooldown_until = None;
        }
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
                d.state.waiting_cooldown = false;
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

fn spawn_fprint(inner: Arc<LockInner>) {
    if !has_bin("fprintd-verify") {
        return;
    }
    let inner_c = Arc::clone(&inner);
    inner.runtime.spawn(async move {
        let mut child = match Command::new("fprintd-verify")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => return,
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.start_kill();
            return;
        };
        {
            let is_locked = inner_c
                .data
                .lock()
                .map(|d| d.state.locked && !d.state.in_grace)
                .unwrap_or(false);
            if !is_locked {
                let _ = child.start_kill();
                return;
            }
            if let Ok(mut g) = inner_c.fprint_child.lock() {
                if let Some(mut old) = g.take() {
                    let _ = old.start_kill();
                }
                *g = Some(child);
            }
            if let Ok(mut d) = inner_c.data.lock() {
                d.state.fprint_active = true;
            }
            inner_c.emit();
        }

        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let lower = line.trim().to_lowercase();
            if lower.contains("verify-match") {
                inner_c.unlock();
                return;
            } else if lower.contains("verify-no-match") {
                if let Ok(mut d) = inner_c.data.lock()
                    && d.state.locked
                {
                    d.state.hint = "Fingerprint not recognized".to_string();
                }
                inner_c.emit();
            } else if lower.contains("verify-retry-scan") {
                if let Ok(mut d) = inner_c.data.lock()
                    && d.state.locked
                {
                    d.state.hint = "Try scanning again".to_string();
                }
                inner_c.emit();
            }
        }

        let still_locked = inner_c.data.lock().map(|d| d.state.locked).unwrap_or(false);
        if let Ok(mut d) = inner_c.data.lock() {
            d.state.fprint_active = false;
        }
        if still_locked {
            inner_c.emit();
        }
    });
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
            throttle: Mutex::new(AuthThrottle::default()),
            fprint_child: Mutex::new(None),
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
        self.lock_with_grace_and_auth(Duration::ZERO, true);
    }

    pub fn lock_with_grace(&self, grace: Duration) {
        self.lock_with_grace_and_auth(grace, true);
    }

    pub fn lock_with_grace_and_auth(&self, grace: Duration, require_password: bool) {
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
                d.state.waiting_cooldown = false;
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
            if require_password {
                spawn_fprint(Arc::clone(&self.inner));
            }
            return;
        }

        if let Ok(mut t) = self.inner.throttle.lock() {
            t.failed_attempts = 0;
            t.cooldown_until = None;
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
                    if require_password {
                        spawn_fprint(inner);
                    }
                }
            });
        } else {
            info!("lock: session locked");
            self.inner.emit();
            if require_password {
                spawn_fprint(Arc::clone(&self.inner));
            }
        }
    }

    pub fn unlock_direct(&self) {
        self.inner.unlock();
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
                    d.state.waiting_cooldown = false;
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
            if let Ok(mut t) = self.inner.throttle.lock() {
                t.failed_attempts = 0;
                t.cooldown_until = None;
            }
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
        let wait_dur = self
            .inner
            .throttle
            .lock()
            .ok()
            .and_then(|t| t.cooldown_until)
            .and_then(|until| until.checked_duration_since(Instant::now()))
            .unwrap_or(Duration::ZERO);
        let (username, lock_gen) = {
            let Ok(mut d) = self.inner.data.lock() else {
                return;
            };
            if !d.state.locked || d.state.authenticating {
                return;
            }
            d.state.authenticating = true;
            d.state.waiting_cooldown = !wait_dur.is_zero();
            d.state.error.clear();
            d.state.is_error = false;
            (d.state.user.clone(), d.grace_gen)
        };
        self.inner.emit();

        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let mut pw = password;
            if !wait_dur.is_zero() {
                tokio::time::sleep(wait_dur).await;
                let still_current = inner
                    .data
                    .lock()
                    .map(|d| d.grace_gen == lock_gen && d.state.locked)
                    .unwrap_or(false);
                if !still_current {
                    unsafe {
                        pw.as_bytes_mut().fill(0);
                    }
                    std::sync::atomic::compiler_fence(Ordering::SeqCst);
                    return;
                }
                if let Ok(mut d) = inner.data.lock() {
                    d.state.waiting_cooldown = false;
                }
                inner.emit();
            }

            let inner_pam = Arc::clone(&inner);
            let res = tokio::task::spawn_blocking(move || {
                let outcome = verify_pam_password(&username, &pw);
                // Best-effort zeroing of password bytes
                unsafe {
                    pw.as_bytes_mut().fill(0);
                }
                std::sync::atomic::compiler_fence(Ordering::SeqCst);
                drop(pw);
                outcome
            })
            .await;

            let still_current = inner_pam
                .data
                .lock()
                .map(|d| d.grace_gen == lock_gen && d.state.locked)
                .unwrap_or(false);
            if !still_current {
                return;
            }

            match res {
                Ok(Ok(outcome)) if outcome.authenticated => {
                    inner_pam.unlock();
                }
                Ok(Ok(outcome)) => {
                    if let Ok(mut t) = inner_pam.throttle.lock() {
                        t.failed_attempts = t.failed_attempts.saturating_add(1);
                        let d = compute_fail_cooldown(t.failed_attempts, outcome.fail_delay_usec);
                        t.cooldown_until = Some(Instant::now() + d);
                    }
                    let msg = outcome
                        .error_msg
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Wrong password".to_string());
                    if let Ok(mut d) = inner_pam.data.lock()
                        && d.grace_gen == lock_gen
                        && d.state.locked
                    {
                        d.state.authenticating = false;
                        d.state.waiting_cooldown = false;
                        d.state.error = msg;
                        d.state.is_error = true;
                        d.state.shake_tick = d.state.shake_tick.wrapping_add(1);
                    }
                    inner_pam.emit();
                }
                Ok(Err(err)) => {
                    warn!("lock: PAM error: {err}");
                    if let Ok(mut d) = inner_pam.data.lock()
                        && d.grace_gen == lock_gen
                        && d.state.locked
                    {
                        d.state.authenticating = false;
                        d.state.waiting_cooldown = false;
                        d.state.error = "Authentication error".to_string();
                        d.state.is_error = true;
                        d.state.shake_tick = d.state.shake_tick.wrapping_add(1);
                    }
                    inner_pam.emit();
                }
                Err(err) => {
                    warn!("lock: PAM task join error: {err}");
                    if let Ok(mut d) = inner_pam.data.lock()
                        && d.grace_gen == lock_gen
                        && d.state.locked
                    {
                        d.state.authenticating = false;
                        d.state.waiting_cooldown = false;
                        d.state.error = "Authentication error".to_string();
                        d.state.is_error = true;
                        d.state.shake_tick = d.state.shake_tick.wrapping_add(1);
                    }
                    inner_pam.emit();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fail_cooldown_is_instant_for_first_typo_and_escalates_on_repeats() {
        assert_eq!(
            compute_fail_cooldown(1, 2_000_000),
            Duration::from_millis(250)
        );
        assert_eq!(
            compute_fail_cooldown(2, 2_000_000),
            Duration::from_millis(900)
        );
        assert_eq!(
            compute_fail_cooldown(2, 500_000),
            Duration::from_millis(500)
        );
        assert_eq!(
            compute_fail_cooldown(3, 2_000_000),
            Duration::from_millis(2000)
        );
        assert_eq!(
            compute_fail_cooldown(3, 0),
            Duration::from_millis(2000)
        );
        assert_eq!(
            compute_fail_cooldown(4, 2_000_000),
            Duration::from_millis(4000)
        );
        assert_eq!(
            compute_fail_cooldown(6, 2_000_000),
            Duration::from_millis(5000)
        );
    }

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

    #[test]
    fn unlock_direct_clears_lock_without_pam() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let h = test_handle(rt.handle());
        h.lock_with_grace_and_auth(Duration::ZERO, false);
        assert!(h.snapshot().locked);
        assert!(!h.snapshot().authenticating);
        h.unlock_direct();
        let snap = h.snapshot();
        assert!(!snap.locked);
        assert!(!snap.in_grace);
        assert!(!snap.authenticating);
        assert!(!snap.waiting_cooldown);
        assert!(snap.error.is_empty());
        assert!(!snap.is_error);
    }
}
