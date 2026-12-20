use serde::Serialize;
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::process::{Child, Command};
use tokio::runtime::Handle;
use tokio::sync::oneshot;
use tracing::{info, warn};
use zbus::zvariant::{OwnedValue, Value};
use zbus::{interface, Connection};

const AGENT_PATH: &str = "/org/expressive/PolkitAgent";
const HELPER_SOCKET: &str = "/run/polkit/agent-helper.socket";
const HELPER_PATHS: &[&str] = &[
    "/usr/lib/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-agent-helper-1",
    "/usr/lib/policykit-1/polkit-agent-helper-1",
];

type DynWriter = Box<dyn AsyncWrite + Unpin + Send>;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PolkitState {
    pub active: bool,
    pub action_id: String,
    pub message: String,
    pub icon_name: String,
    pub user: String,
    pub input_prompt: String,
    pub response_required: bool,
    pub response_visible: bool,
    pub supplementary_message: String,
    pub supplementary_is_error: bool,
    pub failed: bool,
    pub is_mock: bool,
}

struct ActiveSession {
    cookie: String,
    username: String,
    is_mock: bool,
    helper_stdin: Option<DynWriter>,
    helper_child: Option<Child>,
    done_tx: Option<oneshot::Sender<bool>>,
    state: PolkitState,
}

struct PolkitInner {
    active: Mutex<Option<ActiveSession>>,
    on_change: Arc<dyn Fn(PolkitState) + Send + Sync>,
    runtime: Handle,
}

impl PolkitInner {
    fn emit_current(&self) {
        let snap = self
            .active
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.state.clone()))
            .unwrap_or_default();
        (self.on_change)(snap);
    }

    fn clear_session(&self, cookie_match: Option<&str>, authorized: bool) {
        let removed = if let Ok(mut g) = self.active.lock() {
            let should_remove = match (&*g, cookie_match) {
                (Some(s), Some(c)) => s.cookie == c,
                (Some(_), None) => true,
                (None, _) => false,
            };
            if should_remove {
                g.take()
            } else {
                None
            }
        } else {
            None
        };

        if let Some(mut sess) = removed {
            drop(sess.helper_stdin.take());
            if let Some(mut child) = sess.helper_child.take() {
                let _ = child.start_kill();
            }
            if let Some(tx) = sess.done_tx.take() {
                let _ = tx.send(authorized);
            }
            self.emit_current();
        }
    }
}

fn spawn_helper_task(inner: Arc<PolkitInner>, cookie: String, username: String) {
    let inner_clone = Arc::clone(&inner);
    inner.runtime.spawn(async move {
        let (writer, reader_lines, child_opt): (
            DynWriter,
            Box<dyn tokio::io::AsyncRead + Unpin + Send>,
            Option<Child>,
        ) = if std::path::Path::new(HELPER_SOCKET).exists() {
            // Modern polkit 128+: socket-activated helper (no setuid binary needed)
            let stream = match UnixStream::connect(HELPER_SOCKET).await {
                Ok(s) => s,
                Err(err) => {
                    warn!("polkit: failed to connect to {HELPER_SOCKET}: {err}");
                    if let Ok(mut g) = inner_clone.active.lock()
                        && let Some(s) = g.as_mut()
                        && s.cookie == cookie
                    {
                        s.state.supplementary_message = format!("Failed to connect to auth helper socket: {err}");
                        s.state.supplementary_is_error = true;
                        s.state.failed = true;
                    }
                    inner_clone.emit_current();
                    return;
                }
            };
            let (rh, mut wh) = stream.into_split();
            let init = format!("{username}\n{cookie}\n");
            if let Err(err) = wh.write_all(init.as_bytes()).await {
                warn!("polkit: failed writing init to helper socket: {err}");
            }
            let _ = wh.flush().await;
            (Box::new(wh), Box::new(rh), None)
        } else {
            // Fallback for older setuid polkit-agent-helper-1
            let Some(helper_path) = HELPER_PATHS
                .iter()
                .copied()
                .find(|p| std::path::Path::new(p).exists())
            else {
                warn!("polkit-agent-helper-1 not found");
                if let Ok(mut g) = inner_clone.active.lock()
                    && let Some(s) = g.as_mut()
                    && s.cookie == cookie
                {
                    s.state.supplementary_message =
                        "polkit-agent-helper-1 not found on system".to_string();
                    s.state.supplementary_is_error = true;
                    s.state.failed = true;
                    s.state.response_required = false;
                }
                inner_clone.emit_current();
                return;
            };

            let mut cmd = Command::new(helper_path);
            cmd.arg(&username)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(err) => {
                    warn!("failed to spawn polkit-agent-helper-1: {err}");
                    if let Ok(mut g) = inner_clone.active.lock()
                        && let Some(s) = g.as_mut()
                        && s.cookie == cookie
                    {
                        s.state.supplementary_message = format!("Failed to start auth helper: {err}");
                        s.state.supplementary_is_error = true;
                        s.state.failed = true;
                    }
                    inner_clone.emit_current();
                    return;
                }
            };

            let Some(mut stdin) = child.stdin.take() else {
                let _ = child.start_kill();
                return;
            };
            let Some(stdout) = child.stdout.take() else {
                let _ = child.start_kill();
                return;
            };

            let line = format!("{cookie}\n");
            if let Err(err) = stdin.write_all(line.as_bytes()).await {
                warn!("failed writing cookie to polkit helper: {err}");
            }
            let _ = stdin.flush().await;
            (Box::new(stdin), Box::new(stdout), Some(child))
        };

        {
            let mut g = match inner_clone.active.lock() {
                Ok(g) => g,
                Err(_) => {
                    if let Some(mut c) = child_opt {
                        let _ = c.start_kill();
                    }
                    return;
                }
            };
            if let Some(s) = g.as_mut()
                && s.cookie == cookie
            {
                s.helper_stdin = Some(writer);
                s.helper_child = child_opt;
            } else {
                drop(g);
                if let Some(mut c) = child_opt {
                    let _ = c.start_kill();
                }
                return;
            }
        }

        let mut reader = BufReader::new(reader_lines).lines();
        let mut outcome_success = false;
        let mut outcome_failure = false;

        while let Ok(Some(line)) = reader.next_line().await {
            if let Some(msg) = line.strip_prefix("PAM_PROMPT_ECHO_OFF ") {
                if let Ok(mut g) = inner_clone.active.lock()
                    && let Some(s) = g.as_mut()
                    && s.cookie == cookie
                {
                    s.state.input_prompt = msg.trim().to_string();
                    s.state.response_required = true;
                    s.state.response_visible = false;
                }
                inner_clone.emit_current();
            } else if let Some(msg) = line.strip_prefix("PAM_PROMPT_ECHO_ON ") {
                if let Ok(mut g) = inner_clone.active.lock()
                    && let Some(s) = g.as_mut()
                    && s.cookie == cookie
                {
                    s.state.input_prompt = msg.trim().to_string();
                    s.state.response_required = true;
                    s.state.response_visible = true;
                }
                inner_clone.emit_current();
            } else if let Some(msg) = line.strip_prefix("PAM_ERROR_MSG ") {
                if let Ok(mut g) = inner_clone.active.lock()
                    && let Some(s) = g.as_mut()
                    && s.cookie == cookie
                {
                    s.state.supplementary_message = msg.trim().to_string();
                    s.state.supplementary_is_error = true;
                }
                inner_clone.emit_current();
            } else if let Some(msg) = line.strip_prefix("PAM_TEXT_INFO ") {
                let text = msg.trim().to_string();
                let is_fp = text.to_lowercase().contains("finger");
                if let Ok(mut g) = inner_clone.active.lock()
                    && let Some(s) = g.as_mut()
                    && s.cookie == cookie
                {
                    s.state.supplementary_message = text;
                    s.state.supplementary_is_error = false;
                    if is_fp {
                        s.state.response_required = false;
                    }
                }
                inner_clone.emit_current();
            } else if line.trim() == "SUCCESS" {
                outcome_success = true;
                break;
            } else if line.trim() == "FAILURE" {
                outcome_failure = true;
                break;
            }
        }

        if outcome_success {
            inner_clone.clear_session(Some(&cookie), true);
        } else if outcome_failure {
            // Keep dialog open so the user can retry authentication.
            let retry_user = {
                if let Ok(mut g) = inner_clone.active.lock()
                    && let Some(s) = g.as_mut()
                    && s.cookie == cookie
                {
                    drop(s.helper_stdin.take());
                    if let Some(mut c) = s.helper_child.take() {
                        let _ = c.start_kill();
                    }
                    s.state.failed = true;
                    s.state.supplementary_is_error = true;
                    if s.state.supplementary_message.is_empty() {
                        s.state.supplementary_message =
                            "Authentication failed — please try again".to_string();
                    }
                    s.state.response_required = true;
                    Some(s.username.clone())
                } else {
                    None
                }
            };
            inner_clone.emit_current();
            if let Some(u) = retry_user {
                spawn_helper_task(inner_clone, cookie, u);
            }
        }
    });
}

fn current_username() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "root".to_string())
}

fn pick_identity(identities: &[(String, HashMap<String, OwnedValue>)]) -> String {
    let cur = current_username();
    for (kind, props) in identities {
        if kind == "unix-user"
            && let Some(v) = props.get("uid")
            && let Ok(uid) = u32::try_from(v)
        {
            if uid == unsafe { libc::geteuid() } {
                return cur;
            }
            unsafe {
                let pw = libc::getpwuid(uid);
                if !pw.is_null() && !(*pw).pw_name.is_null() {
                    let cstr = std::ffi::CStr::from_ptr((*pw).pw_name);
                    if let Ok(name) = cstr.to_str() {
                        return name.to_string();
                    }
                }
            }
        }
    }
    cur
}

fn current_subject() -> (String, HashMap<String, Value<'static>>) {
    let mut details: HashMap<String, Value<'static>> = HashMap::new();
    if let Ok(sid) = std::env::var("XDG_SESSION_ID")
        && !sid.trim().is_empty()
    {
        details.insert("session-id".to_string(), Value::from(sid.trim().to_string()));
        return ("unix-session".to_string(), details);
    }
    details.insert("pid".to_string(), Value::from(std::process::id()));
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat")
        && let Some(after_comm) = stat.rfind(')')
        && let Some(st) = stat[after_comm + 1..]
            .split_whitespace()
            .nth(19)
            .and_then(|v| v.parse::<u64>().ok())
    {
        details.insert("start-time".to_string(), Value::from(st));
    }
    ("unix-process".to_string(), details)
}

#[derive(zbus::DBusError, Debug)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum PolkitError {
    #[zbus(error)]
    ZBus(zbus::Error),
    Cancelled(String),
}

struct PolkitDbusAgent {
    inner: Arc<PolkitInner>,
}

#[interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl PolkitDbusAgent {
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> Result<(), PolkitError> {
        let username = pick_identity(&identities);
        info!("polkit: BeginAuthentication action={action_id} user={username}");
        let (done_tx, done_rx) = oneshot::channel();

        // Cancel any previous lingering request
        self.inner.clear_session(None, false);

        let state = PolkitState {
            active: true,
            action_id,
            message,
            icon_name,
            user: username.clone(),
            input_prompt: "Password:".to_string(),
            response_required: true,
            response_visible: false,
            supplementary_message: String::new(),
            supplementary_is_error: false,
            failed: false,
            is_mock: false,
        };

        if let Ok(mut g) = self.inner.active.lock() {
            *g = Some(ActiveSession {
                cookie: cookie.clone(),
                username: username.clone(),
                is_mock: false,
                helper_stdin: None,
                helper_child: None,
                done_tx: Some(done_tx),
                state,
            });
        }
        self.inner.emit_current();
        spawn_helper_task(Arc::clone(&self.inner), cookie, username);

        match done_rx.await {
            Ok(true) => Ok(()),
            _ => Err(PolkitError::Cancelled("Authentication cancelled".to_string())),
        }
    }

    fn cancel_authentication(&self, cookie: String) {
        self.inner.clear_session(Some(&cookie), false);
    }
}

pub struct PolkitHandle {
    inner: Arc<PolkitInner>,
}

impl PolkitHandle {
    pub fn spawn(
        runtime: &Handle,
        side_by_side: bool,
        on_change: impl Fn(PolkitState) + Send + Sync + 'static,
    ) -> Arc<Self> {
        let inner = Arc::new(PolkitInner {
            active: Mutex::new(None),
            on_change: Arc::new(on_change),
            runtime: runtime.clone(),
        });

        if !side_by_side {
            let inner_srv = Arc::clone(&inner);
            runtime.spawn(async move {
                let conn = match Connection::system().await {
                    Ok(c) => c,
                    Err(err) => {
                        warn!("polkit: failed to connect to system bus: {err}");
                        return;
                    }
                };
                if let Err(err) = conn
                    .object_server()
                    .at(
                        AGENT_PATH,
                        PolkitDbusAgent {
                            inner: Arc::clone(&inner_srv),
                        },
                    )
                    .await
                {
                    warn!("polkit: failed to export agent object: {err}");
                    return;
                }

                let subject = current_subject();
                let locale = std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".to_string());
                let res = conn
                    .call_method(
                        Some("org.freedesktop.PolicyKit1"),
                        "/org/freedesktop/PolicyKit1/Authority",
                        Some("org.freedesktop.PolicyKit1.Authority"),
                        "RegisterAuthenticationAgent",
                        &(subject, locale.as_str(), AGENT_PATH),
                    )
                    .await;
                match res {
                    Ok(_) => {
                        info!("Registered org.freedesktop.PolicyKit1.AuthenticationAgent");
                        // Keep the system bus connection alive for the lifetime of the shell.
                        std::future::pending::<()>().await;
                    }
                    Err(err) => warn!("polkit: could not register agent (another active?): {err}"),
                }
            });
        } else {
            info!("polkit: side-by-side mode; skipping system agent registration (test-polkit still works)");
        }

        Arc::new(Self { inner })
    }

    pub fn submit(&self, password: &str) {
        let (is_mock, cookie, stdin_opt) = {
            let mut g = match self.inner.active.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let Some(s) = g.as_mut() else {
                return;
            };
            (s.is_mock, s.cookie.clone(), s.helper_stdin.take())
        };

        if is_mock {
            if password.is_empty() {
                if let Ok(mut g) = self.inner.active.lock()
                    && let Some(s) = g.as_mut()
                {
                    s.state.failed = true;
                    s.state.supplementary_message =
                        "Mock test: enter any non-empty text (or Esc to cancel)".to_string();
                    s.state.supplementary_is_error = true;
                }
                self.inner.emit_current();
            } else {
                self.inner.clear_session(Some(&cookie), true);
            }
            return;
        }

        if let Some(mut sin) = stdin_opt {
            let mut payload = Vec::with_capacity(password.len() + 1);
            payload.extend_from_slice(password.as_bytes());
            payload.push(b'\n');
            let inner = Arc::clone(&self.inner);
            self.inner.runtime.spawn(async move {
                let _ = sin.write_all(&payload).await;
                let _ = sin.flush().await;
                payload.fill(0);
                // Put writer back in case PAM asks another prompt.
                if let Ok(mut g) = inner.active.lock()
                    && let Some(s) = g.as_mut()
                    && s.cookie == cookie
                {
                    s.helper_stdin = Some(sin);
                }
            });
        }
    }

    pub fn cancel(&self) {
        self.inner.clear_session(None, false);
    }

    pub fn trigger_mock(&self) {
        self.inner.clear_session(None, false);
        let state = PolkitState {
            active: true,
            action_id: "org.freedesktop.policykit.exec".to_string(),
            message: "Authentication is needed to run `/usr/bin/true` as the super user (test prompt)".to_string(),
            icon_name: "dialog-password".to_string(),
            user: current_username(),
            input_prompt: "Enter password...".to_string(),
            response_required: true,
            response_visible: false,
            supplementary_message: String::new(),
            supplementary_is_error: false,
            failed: false,
            is_mock: true,
        };
        if let Ok(mut g) = self.inner.active.lock() {
            *g = Some(ActiveSession {
                cookie: "__mock__".to_string(),
                username: current_username(),
                is_mock: true,
                helper_stdin: None,
                helper_child: None,
                done_tx: None,
                state,
            });
        }
        self.inner.emit_current();
    }
}
