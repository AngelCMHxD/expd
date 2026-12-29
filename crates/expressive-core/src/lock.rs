use serde::Serialize;
use std::ffi::{c_char, c_int, c_void, CString};
use std::process::Stdio;
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};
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

struct LockInner {
    state: Mutex<LockState>,
    throttle: Mutex<AuthThrottle>,
    grace_until: Mutex<Option<Instant>>,
    grace_gen: AtomicU64,
    fprint_child: Mutex<Option<Child>>,
    on_change: Arc<dyn Fn(LockState) + Send + Sync>,
    runtime: Handle,
}

impl LockInner {
    fn emit(&self) {
        let snap = self
            .state
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        (self.on_change)(snap);
    }

    fn stop_fprint(&self) {
        if let Ok(mut g) = self.fprint_child.lock()
            && let Some(mut c) = g.take()
        {
            let _ = c.start_kill();
        }
        if let Ok(mut st) = self.state.lock() {
            st.fprint_active = false;
        }
    }

    fn unlock(&self) {
        self.grace_gen.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut g) = self.grace_until.lock() {
            *g = None;
        }
        if let Ok(mut t) = self.throttle.lock() {
            t.failed_attempts = 0;
            t.cooldown_until = None;
        }
        self.stop_fprint();
        if let Ok(mut st) = self.state.lock() {
            if !st.locked {
                return;
            }
            st.locked = false;
            st.restored = false;
            st.in_grace = false;
            st.authenticating = false;
            st.waiting_cooldown = false;
            st.hint.clear();
            st.error.clear();
            st.is_error = false;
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
            let is_locked = inner_c.state.lock().map(|s| s.locked).unwrap_or(false);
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
            if let Ok(mut s) = inner_c.state.lock() {
                s.fprint_active = true;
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
                if let Ok(mut s) = inner_c.state.lock()
                    && s.locked
                {
                    s.hint = "Fingerprint not recognized".to_string();
                }
                inner_c.emit();
            } else if lower.contains("verify-retry-scan") {
                if let Ok(mut s) = inner_c.state.lock()
                    && s.locked
                {
                    s.hint = "Try scanning again".to_string();
                }
                inner_c.emit();
            }
        }

        let still_locked = inner_c.state.lock().map(|s| s.locked).unwrap_or(false);
        if let Ok(mut s) = inner_c.state.lock() {
            s.fprint_active = false;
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
            state: Mutex::new(LockState {
                locked: restored,
                restored,
                user: current_username(),
                ..Default::default()
            }),
            throttle: Mutex::new(AuthThrottle::default()),
            grace_until: Mutex::new(None),
            grace_gen: AtomicU64::new(0),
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
            .state
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn is_locked(&self) -> bool {
        self.inner.state.lock().map(|s| s.locked).unwrap_or(false)
    }

    pub fn lock(&self) {
        self.lock_with_grace(Duration::ZERO);
    }

    pub fn lock_with_grace(&self, grace: Duration) {
        let in_grace = !grace.is_zero();
        {
            let Ok(mut st) = self.inner.state.lock() else {
                return;
            };
            if st.locked {
                // If already locked in grace and a hard (manual/suspend) lock arrives, end grace immediately.
                if !in_grace && st.in_grace {
                    self.inner.grace_gen.fetch_add(1, Ordering::SeqCst);
                    if let Ok(mut g) = self.inner.grace_until.lock() {
                        *g = None;
                    }
                    st.in_grace = false;
                    drop(st);
                    self.inner.emit();
                    spawn_fprint(Arc::clone(&self.inner));
                }
                return;
            }
            st.locked = true;
            st.restored = false;
            st.in_grace = in_grace;
            st.authenticating = false;
            st.waiting_cooldown = false;
            st.hint.clear();
            st.error.clear();
            st.is_error = false;
            st.user = current_username();
        }
        if let Ok(mut t) = self.inner.throttle.lock() {
            t.failed_attempts = 0;
            t.cooldown_until = None;
        }
        let grace_generation = self.inner.grace_gen.fetch_add(1, Ordering::SeqCst) + 1;
        if let Ok(mut g) = self.inner.grace_until.lock() {
            *g = if in_grace {
                Some(Instant::now() + grace)
            } else {
                None
            };
        }
        write_lock_state_file(true);
        if in_grace {
            info!("lock: session auto-locked with {}s grace period", grace.as_secs());
            self.inner.emit();
            let inner = Arc::clone(&self.inner);
            self.inner.runtime.spawn(async move {
                tokio::time::sleep(grace).await;
                if inner.grace_gen.load(Ordering::SeqCst) != grace_generation {
                    return;
                }
                if let Ok(mut g) = inner.grace_until.lock() {
                    *g = None;
                }
                let still_locked = if let Ok(mut st) = inner.state.lock() {
                    if !st.locked || !st.in_grace {
                        false
                    } else {
                        st.in_grace = false;
                        true
                    }
                } else {
                    false
                };
                if still_locked {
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

    /// Unlocks the session if it was auto-locked and is still within the grace window.
    /// Returns `true` if unlocked.
    pub fn unlock_if_in_grace(&self) -> bool {
        let valid_window = self
            .inner
            .grace_until
            .lock()
            .ok()
            .and_then(|g| *g)
            .is_some_and(|until| Instant::now() <= until);
        if !valid_window {
            return false;
        }
        let can_unlock = self
            .inner
            .state
            .lock()
            .map(|st| st.locked && st.in_grace && !st.authenticating)
            .unwrap_or(false);
        if !can_unlock {
            return false;
        }
        info!("lock: activity detected during grace period; unlocking");
        self.inner.unlock();
        true
    }

    pub fn retry_fprint(&self) {
        let locked = self.inner.state.lock().map(|s| s.locked).unwrap_or(false);
        if !locked {
            return;
        }
        if let Ok(mut s) = self.inner.state.lock() {
            s.hint.clear();
        }
        spawn_fprint(Arc::clone(&self.inner));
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
        let username = {
            let Ok(mut st) = self.inner.state.lock() else {
                return;
            };
            if !st.locked || st.authenticating {
                return;
            }
            st.authenticating = true;
            st.waiting_cooldown = !wait_dur.is_zero();
            st.error.clear();
            st.is_error = false;
            st.user.clone()
        };
        self.inner.emit();

        let lock_gen = self.inner.grace_gen.load(Ordering::SeqCst);
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let mut pw = password;
            if !wait_dur.is_zero() {
                tokio::time::sleep(wait_dur).await;
                let still_current = inner.grace_gen.load(Ordering::SeqCst) == lock_gen
                    && inner.state.lock().map(|s| s.locked).unwrap_or(false);
                if !still_current {
                    unsafe {
                        pw.as_bytes_mut().fill(0);
                    }
                    std::sync::atomic::compiler_fence(Ordering::SeqCst);
                    return;
                }
                if let Ok(mut st) = inner.state.lock() {
                    st.waiting_cooldown = false;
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

            if inner_pam.grace_gen.load(Ordering::SeqCst) != lock_gen {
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
                    if let Ok(mut st) = inner_pam.state.lock()
                        && st.locked
                    {
                        st.authenticating = false;
                        st.waiting_cooldown = false;
                        st.error = msg;
                        st.is_error = true;
                        st.shake_tick = st.shake_tick.wrapping_add(1);
                    }
                    inner_pam.emit();
                }
                Ok(Err(err)) => {
                    warn!("lock: PAM error: {err}");
                    if let Ok(mut st) = inner_pam.state.lock()
                        && st.locked
                    {
                        st.authenticating = false;
                        st.waiting_cooldown = false;
                        st.error = "Authentication error".to_string();
                        st.is_error = true;
                        st.shake_tick = st.shake_tick.wrapping_add(1);
                    }
                    inner_pam.emit();
                }
                Err(err) => {
                    warn!("lock: PAM task join error: {err}");
                    if let Ok(mut st) = inner_pam.state.lock()
                        && st.locked
                    {
                        st.authenticating = false;
                        st.waiting_cooldown = false;
                        st.error = "Authentication error".to_string();
                        st.is_error = true;
                        st.shake_tick = st.shake_tick.wrapping_add(1);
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
}
