use crate::umbriel::{self, UmbrielState};
use crate::wlroots::{self, WlrootsCommand};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream as StdUnixStream;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tracing::{info, warn};

#[derive(Debug, Clone, PartialEq)]
pub struct CompositorCapabilities {
    pub id: String,
    pub name: String,
    pub supports_overview: bool,
    pub supports_scratchpads: bool,
    pub supports_keyboard_layout_switch: bool,
    pub supports_workspaces: bool,
}

enum CompositorBackend {
    Umbriel,
    Wlroots(mpsc::UnboundedSender<WlrootsCommand>),
}

/// Unified compositor handle: keeps Umbriel IPC 100% intact when running on Umbriel,
/// and falls back to the generic wlroots Wayland backend (`labwc`, Sway, etc.) otherwise.
pub struct CompositorHandle {
    pub state_rx: watch::Receiver<UmbrielState>,
    pub capabilities: CompositorCapabilities,
    backend: CompositorBackend,
    auto_new_workspace: Arc<AtomicBool>,
    force_terminate_on_close: Arc<Mutex<Vec<String>>>,
}

pub fn is_umbriel_active() -> bool {
    if let Ok(path) = std::env::var("UMBRIEL_SOCKET")
        && !path.is_empty()
        && std::path::Path::new(&path).exists()
    {
        return true;
    }
    if let Some(path) = umbriel::socket_path()
        && path.exists()
        && StdUnixStream::connect(&path).is_ok()
    {
        return true;
    }
    if let Ok(desk) = std::env::var("XDG_CURRENT_DESKTOP")
        && desk.to_lowercase().contains("umbriel")
    {
        return true;
    }
    false
}

fn detect_wlroots_identity() -> (String, String) {
    if std::env::var("LABWC_PID")
        .ok()
        .is_some_and(|v| !v.trim().is_empty())
    {
        return ("labwc".into(), "labwc".into());
    }
    if let Ok(desk) = std::env::var("XDG_CURRENT_DESKTOP") {
        let low = desk.to_lowercase();
        if low.contains("labwc") {
            return ("labwc".into(), "labwc".into());
        }
        if low.contains("sway") {
            return ("sway".into(), "Sway".into());
        }
        if low.contains("river") {
            return ("river".into(), "River".into());
        }
        if low.contains("wayfire") {
            return ("wayfire".into(), "Wayfire".into());
        }
        if low.contains("hyprland") {
            return ("hyprland".into(), "Hyprland".into());
        }
        if low.contains("niri") {
            return ("niri".into(), "Niri".into());
        }
    }
    if std::env::var("SWAYSOCK")
        .ok()
        .is_some_and(|v| !v.trim().is_empty())
    {
        return ("sway".into(), "Sway".into());
    }
    ("wlroots".into(), "wlroots".into())
}

impl CompositorHandle {
    pub fn spawn(rt: &tokio::runtime::Handle) -> Self {
        Self::spawn_with_options(rt, false, Vec::new())
    }

    pub fn spawn_with_options(
        rt: &tokio::runtime::Handle,
        open_windows_in_new_workspace: bool,
        force_terminate_on_close: Vec<String>,
    ) -> Self {
        let auto_new_workspace = Arc::new(AtomicBool::new(open_windows_in_new_workspace));
        let force_terminate = Arc::new(Mutex::new(force_terminate_on_close));
        if is_umbriel_active() {
            info!("compositor: detected Umbriel session; using native Umbriel IPC backend");
            let state_rx = umbriel::spawn_umbriel_watcher(rt);
            umbriel::spawn_auto_new_workspace_task(
                rt,
                state_rx.clone(),
                Arc::clone(&auto_new_workspace),
            );
            Self {
                state_rx,
                capabilities: CompositorCapabilities {
                    id: "umbriel".into(),
                    name: "Umbriel".into(),
                    supports_overview: true,
                    supports_scratchpads: true,
                    supports_keyboard_layout_switch: true,
                    supports_workspaces: true,
                },
                backend: CompositorBackend::Umbriel,
                auto_new_workspace,
                force_terminate_on_close: force_terminate,
            }
        } else {
            let (id, name) = detect_wlroots_identity();
            info!(
                "compositor: Umbriel not active; starting generic wlroots backend (detected={})",
                name
            );
            let wl = wlroots::spawn_wlroots();
            Self {
                state_rx: wl.state_rx,
                capabilities: CompositorCapabilities {
                    id,
                    name,
                    supports_overview: false,
                    supports_scratchpads: false,
                    supports_keyboard_layout_switch: false,
                    supports_workspaces: true,
                },
                backend: CompositorBackend::Wlroots(wl.cmd_tx),
                auto_new_workspace,
                force_terminate_on_close: force_terminate,
            }
        }
    }

    pub fn set_open_windows_in_new_workspace(&self, enabled: bool) {
        self.auto_new_workspace.store(enabled, Ordering::Relaxed);
    }

    pub fn set_force_terminate_on_close(&self, apps: Vec<String>) {
        if let Ok(mut guard) = self.force_terminate_on_close.lock() {
            *guard = apps;
        }
    }

    pub fn focus_window(&self, rt: &tokio::runtime::Handle, window_id: String) {
        match &self.backend {
            CompositorBackend::Umbriel => {
                rt.spawn(async move {
                    let _ = umbriel::focus_window(&window_id).await;
                });
            }
            CompositorBackend::Wlroots(tx) => {
                let _ = tx.send(WlrootsCommand::FocusWindow(window_id));
            }
        }
    }

    /// Ensures the `expd Settings` window is floating, centered (when transitioned from tiled),
    /// raised above both tiled and floating windows, and focused.
    /// Waits briefly for newly mapped windows to appear in the compositor snapshot, optionally
    /// skipping a closing window ID (`exclude_id`) when recreating Settings on the active workspace.
    pub fn present_settings_window(
        &self,
        rt: &tokio::runtime::Handle,
        exclude_id: Option<String>,
    ) {
        let mut rx = self.state_rx.clone();
        let exclude = exclude_id.filter(|s| !s.is_empty());
        match &self.backend {
            CompositorBackend::Umbriel => {
                rt.spawn(async move {
                    let deadline = tokio::time::Instant::now() + Duration::from_millis(1500);
                    let target = loop {
                        if let Some(w) = find_settings_window(&rx.borrow(), exclude.as_deref()) {
                            break Some((w.id.clone(), w.floating));
                        }
                        let now = tokio::time::Instant::now();
                        if now >= deadline {
                            break None;
                        }
                        match tokio::time::timeout(deadline - now, rx.changed()).await {
                            Ok(Ok(())) => continue,
                            _ => break None,
                        }
                    };
                    if let Some((id, was_floating)) = target {
                        if !was_floating {
                            let _ = umbriel::toggle_window_floating(&id).await;
                        }
                        let _ = umbriel::focus_window(&id).await;
                        if !was_floating {
                            let _ = umbriel::center_window().await;
                        }
                    }
                });
            }
            CompositorBackend::Wlroots(tx) => {
                let tx = tx.clone();
                rt.spawn(async move {
                    let deadline = tokio::time::Instant::now() + Duration::from_millis(1000);
                    let target = loop {
                        if let Some(w) = find_settings_window(&rx.borrow(), exclude.as_deref()) {
                            break Some(w.id.clone());
                        }
                        let now = tokio::time::Instant::now();
                        if now >= deadline {
                            break None;
                        }
                        match tokio::time::timeout(deadline - now, rx.changed()).await {
                            Ok(Ok(())) => continue,
                            _ => break None,
                        }
                    };
                    if let Some(id) = target {
                        let _ = tx.send(WlrootsCommand::FocusWindow(id));
                    }
                });
            }
        }
    }

    pub fn close_window(&self, rt: &tokio::runtime::Handle, window_id: String) {
        match &self.backend {
            CompositorBackend::Umbriel => {
                rt.spawn(async move {
                    let _ = umbriel::close_window(&window_id).await;
                });
            }
            CompositorBackend::Wlroots(tx) => {
                let _ = tx.send(WlrootsCommand::CloseWindow(window_id));
            }
        }
    }

    pub fn close_or_hide_focused(&self, rt: &tokio::runtime::Handle) {
        let (action, cleanup_app_id) = {
            let st = self.state_rx.borrow();
            let act = decide_close_or_hide(
                &st,
                self.capabilities.supports_scratchpads,
                matches!(self.backend, CompositorBackend::Umbriel),
            );
            let cleanup = if let CloseOrHideAction::CloseWindow(ref id) = act {
                let apps = self
                    .force_terminate_on_close
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                st.windows
                    .iter()
                    .find(|w| &w.id == id && matches_force_terminate_list(&w.app_id, &apps))
                    .map(|w| w.app_id.clone())
            } else {
                None
            };
            (act, cleanup)
        };
        match action {
            CloseOrHideAction::ToggleScratchpad(name) => self.toggle_scratchpad(rt, name),
            CloseOrHideAction::CloseWindow(id) => {
                self.close_window(rt, id);
                if let Some(app_id) = cleanup_app_id {
                    // For configured apps that close their window on WM_DELETE_WINDOW without
                    // exiting, wait briefly and then terminate any lingering process matching the
                    // app_id executable basename (ignoring guest PIDs that might collide on host).
                    rt.spawn(async move {
                        tokio::time::sleep(Duration::from_millis(500)).await;
                        let _ = terminate_app_processes(app_id, Vec::new()).await;
                    });
                }
            }
            CloseOrHideAction::CloseFocusedFallback => {
                rt.spawn(async {
                    let _ = umbriel::send_action("window-close").await;
                });
            }
            CloseOrHideAction::Noop => {}
        }
    }

    pub fn switch_workspace(
        &self,
        rt: &tokio::runtime::Handle,
        index: i32,
        output: Option<String>,
    ) {
        match &self.backend {
            CompositorBackend::Umbriel => {
                rt.spawn(async move {
                    let _ = umbriel::switch_workspace(index, output.as_deref()).await;
                });
            }
            CompositorBackend::Wlroots(tx) => {
                let _ = tx.send(WlrootsCommand::SwitchWorkspace { index, output });
            }
        }
    }

    pub fn prev_workspace(&self, rt: &tokio::runtime::Handle) {
        match &self.backend {
            CompositorBackend::Umbriel => {
                rt.spawn(async {
                    let _ = umbriel::send_action("workspace-previous").await;
                });
            }
            CompositorBackend::Wlroots(tx) => {
                let _ = tx.send(WlrootsCommand::PrevWorkspace);
            }
        }
    }

    pub fn next_workspace(&self, rt: &tokio::runtime::Handle) {
        match &self.backend {
            CompositorBackend::Umbriel => {
                rt.spawn(async {
                    let _ = umbriel::send_action("workspace-next").await;
                });
            }
            CompositorBackend::Wlroots(tx) => {
                let _ = tx.send(WlrootsCommand::NextWorkspace);
            }
        }
    }

    pub fn toggle_overview(&self, rt: &tokio::runtime::Handle) {
        if !self.capabilities.supports_overview {
            return;
        }
        if matches!(self.backend, CompositorBackend::Umbriel) {
            rt.spawn(async {
                let _ = umbriel::toggle_overview().await;
            });
        }
    }

    pub fn toggle_scratchpad(&self, rt: &tokio::runtime::Handle, name: String) {
        if !self.capabilities.supports_scratchpads {
            return;
        }
        if matches!(self.backend, CompositorBackend::Umbriel) {
            rt.spawn(async move {
                let _ = umbriel::toggle_scratchpad(&name).await;
            });
        }
    }

    pub fn next_keyboard_layout(&self, rt: &tokio::runtime::Handle) {
        if !self.capabilities.supports_keyboard_layout_switch {
            return;
        }
        if matches!(self.backend, CompositorBackend::Umbriel) {
            rt.spawn(async {
                let _ = umbriel::send_action("keyboard-layout-next").await;
            });
        }
    }

    pub fn select_keyboard_layout(
        &self,
        rt: &tokio::runtime::Handle,
        current_idx: usize,
        target_idx: usize,
        count: usize,
    ) {
        if !self.capabilities.supports_keyboard_layout_switch {
            return;
        }
        if matches!(self.backend, CompositorBackend::Umbriel) {
            rt.spawn(async move {
                umbriel::select_keyboard_layout(current_idx, target_idx, count).await;
            });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseOrHideAction {
    ToggleScratchpad(String),
    CloseWindow(String),
    CloseFocusedFallback,
    Noop,
}

/// Returns true if `app_id` matches any configured entry in `compositor.force_terminate_on_close`
/// (case-insensitive exact match).
pub fn matches_force_terminate_list(app_id: &str, configured: &[String]) -> bool {
    let id = app_id.trim();
    if id.is_empty() {
        return false;
    }
    configured
        .iter()
        .any(|entry| !entry.trim().is_empty() && entry.trim().eq_ignore_ascii_case(id))
}

pub fn decide_close_or_hide(
    state: &UmbrielState,
    supports_scratchpads: bool,
    is_umbriel: bool,
) -> CloseOrHideAction {
    if let Some(w) = state.windows.iter().find(|w| w.active && w.focused) {
        if supports_scratchpads && !w.scratchpad.is_empty() {
            return CloseOrHideAction::ToggleScratchpad(w.scratchpad.clone());
        }
        return CloseOrHideAction::CloseWindow(w.id.clone());
    }
    if is_umbriel {
        CloseOrHideAction::CloseFocusedFallback
    } else {
        CloseOrHideAction::Noop
    }
}

const PROTECTED_PROCESS_NAMES: &[&str] = &[
    "umbriel",
    "labwc",
    "sway",
    "river",
    "hyprland",
    "xwayland",
    "xwayland-satellite",
    "expd",
    "qs",
    "quickshell",
    "systemd",
    "dbus-daemon",
    "dbus-broker",
    "pipewire",
    "wireplumber",
    "greetd",
];

fn is_protected_comm(comm: &str) -> bool {
    let lo = comm.trim().to_ascii_lowercase();
    PROTECTED_PROCESS_NAMES.iter().any(|&p| p == lo)
}

fn app_id_match_candidates(app_id: &str) -> Vec<String> {
    let low = app_id.trim().to_ascii_lowercase();
    if low.is_empty() {
        return Vec::new();
    }
    let mut out = vec![low.clone()];
    if let Some(base) = low.rsplit('.').next()
        && !base.is_empty()
        && base != low
        && base.len() >= 3
    {
        out.push(base.to_string());
    }
    out
}

fn read_proc_comm(pid: i32) -> Option<String> {
    std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|s| s.trim().to_string())
}

fn read_proc_argv0_basename(pid: i32) -> Option<String> {
    let raw = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let first = raw.split(|&b| b == 0).next()?;
    if first.is_empty() {
        return None;
    }
    let s = String::from_utf8_lossy(first);
    let base = Path::new(s.as_ref())
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(s.as_ref());
    if base.is_empty() {
        None
    } else {
        Some(base.to_ascii_lowercase())
    }
}

fn read_proc_ppid(pid: i32) -> Option<i32> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("PPid:") {
            return rest.trim().parse::<i32>().ok();
        }
    }
    None
}

fn is_valid_target_pid(pid: i32, my_uid: u32, my_pid: i32) -> bool {
    if pid <= 1 || pid == my_pid {
        return false;
    }
    let Ok(meta) = std::fs::metadata(format!("/proc/{pid}")) else {
        return false;
    };
    if meta.uid() != my_uid {
        return false;
    }
    let Some(comm) = read_proc_comm(pid) else {
        return false;
    };
    !is_protected_comm(&comm)
}

fn pid_is_alive_non_zombie(pid: i32) -> bool {
    let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let Some(close_paren) = stat.rfind(')') else {
        return false;
    };
    let state = stat[close_paren + 1..]
        .trim_start()
        .chars()
        .next()
        .unwrap_or('Z');
    state != 'Z' && state != 'X'
}

fn collect_target_pids(app_id: &str, reported_pids: &[i32], my_uid: u32, my_pid: i32) -> Vec<i32> {
    let mut roots = BTreeSet::new();
    for &p in reported_pids {
        if is_valid_target_pid(p, my_uid, my_pid) {
            roots.insert(p);
        }
    }

    let candidates = app_id_match_candidates(app_id);
    let mut children_by_ppid: HashMap<i32, Vec<i32>> = HashMap::new();

    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            let Ok(pid) = name_str.parse::<i32>() else {
                continue;
            };
            if !is_valid_target_pid(pid, my_uid, my_pid) {
                continue;
            }
            if let Some(ppid) = read_proc_ppid(pid) {
                children_by_ppid.entry(ppid).or_default().push(pid);
            }
            if !candidates.is_empty() {
                let comm_lo = read_proc_comm(pid)
                    .map(|c| c.to_ascii_lowercase())
                    .unwrap_or_default();
                let exe_lo = read_proc_argv0_basename(pid).unwrap_or_default();
                if candidates
                    .iter()
                    .any(|cand| cand == &comm_lo || cand == &exe_lo)
                {
                    roots.insert(pid);
                }
            }
        }
    }

    // Walk full descendant tree for every matched root PID.
    let mut all = BTreeSet::new();
    let mut queue: VecDeque<i32> = roots.into_iter().collect();
    while let Some(pid) = queue.pop_front() {
        if !all.insert(pid) {
            continue;
        }
        if let Some(kids) = children_by_ppid.get(&pid) {
            for &kid in kids {
                if !all.contains(&kid) {
                    queue.push_back(kid);
                }
            }
        }
    }

    all.into_iter().collect()
}

/// Force-terminate an application ("End task"):
/// validates reported PIDs against the current UID and a protected-daemon allowlist,
/// falls back to matching by `app_id` / executable basename (for XWayland/wrappers/labwc),
/// collects the full process tree, sends `SIGTERM`, waits up to 1.5s, and sends `SIGKILL`
/// to any surviving processes.
pub async fn terminate_app_processes(
    app_id: String,
    reported_pids: Vec<i32>,
) -> Result<usize, String> {
    let my_uid = unsafe { libc::geteuid() };
    let my_pid = std::process::id() as i32;

    let targets = collect_target_pids(&app_id, &reported_pids, my_uid, my_pid);
    if targets.is_empty() {
        let label = if app_id.trim().is_empty() {
            "this window".to_string()
        } else {
            app_id
        };
        return Err(format!("Couldn't find a process for {label}"));
    }

    info!(
        "end_task: sending SIGTERM to {} process(es) for app_id='{}': {:?}",
        targets.len(),
        app_id,
        targets
    );
    for &pid in &targets {
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
    }

    let mut alive = targets.clone();
    for _ in 0..15 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        alive.retain(|&pid| pid_is_alive_non_zombie(pid));
        if alive.is_empty() {
            return Ok(targets.len());
        }
    }

    warn!(
        "end_task: escalating to SIGKILL for {} surviving process(es) of '{}': {:?}",
        alive.len(),
        app_id,
        alive
    );
    for &pid in &alive {
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
    }

    Ok(targets.len())
}

pub fn find_settings_window<'a>(
    st: &'a UmbrielState,
    exclude_id: Option<&str>,
) -> Option<&'a umbriel::WindowInfo> {
    st.windows.iter().find(|w| {
        !w.id.is_empty()
            && exclude_id.is_none_or(|ex| w.id != ex)
            && (w.title == "expd Settings" || w.app_id.eq_ignore_ascii_case("expd"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_settings_window_matches_and_respects_exclude_id() {
        let mut st = UmbrielState::default();
        let mut w1 = make_test_window("w-old", false, false, "");
        w1.app_id = "expd".to_string();
        w1.title = "expd Settings".to_string();
        let mut w2 = make_test_window("w-new", false, false, "");
        w2.app_id = "expd".to_string();
        w2.title = "expd Settings".to_string();
        st.windows = vec![make_test_window("w-other", true, true, ""), w1, w2];

        assert_eq!(find_settings_window(&st, None).map(|w| w.id.as_str()), Some("w-old"));
        assert_eq!(
            find_settings_window(&st, Some("w-old")).map(|w| w.id.as_str()),
            Some("w-new")
        );
        assert!(find_settings_window(&UmbrielState::default(), None).is_none());
    }

    #[test]
    fn protected_comms_block_session_daemons() {
        assert!(is_protected_comm("umbriel"));
        assert!(is_protected_comm("Xwayland"));
        assert!(is_protected_comm("expd"));
        assert!(is_protected_comm("pipewire"));
        assert!(is_protected_comm("labwc"));
        assert!(!is_protected_comm("reaper"));
        assert!(!is_protected_comm("helium"));
    }

    #[test]
    fn app_id_candidates_extract_reverse_dns_base() {
        assert_eq!(
            app_id_match_candidates("com.mitchellh.ghostty"),
            vec!["com.mitchellh.ghostty", "ghostty"]
        );
        assert_eq!(app_id_match_candidates("REAPER"), vec!["reaper"]);
        assert_eq!(app_id_match_candidates("foo.x"), vec!["foo.x"]);
        assert!(app_id_match_candidates("  ").is_empty());
    }

    #[test]
    fn self_pid_is_never_targeted() {
        let my_uid = unsafe { libc::geteuid() };
        let my_pid = std::process::id() as i32;
        assert!(!is_valid_target_pid(my_pid, my_uid, my_pid));
        assert!(!is_valid_target_pid(1, my_uid, my_pid));
        assert!(!is_valid_target_pid(0, my_uid, my_pid));
    }

    fn make_test_window(id: &str, active: bool, focused: bool, scratchpad: &str) -> umbriel::WindowInfo {
        umbriel::WindowInfo {
            id: id.to_string(),
            app_id: "test-app".to_string(),
            title: "Test".to_string(),
            pid: 1234,
            output: "DP-1".to_string(),
            workspace: "ws-1".to_string(),
            column: 0,
            row: 0,
            active,
            focused,
            visible: true,
            maximized: false,
            maximized_to_edges: false,
            fullscreen: false,
            windowed_fullscreen: false,
            floating: false,
            pinned: false,
            minimized: false,
            tab_hidden: false,
            xwayland: false,
            content_type: String::new(),
            parent: String::new(),
            xdg_tag: String::new(),
            x: 0.0,
            y: 0.0,
            w: 800.0,
            h: 600.0,
            scratchpad: scratchpad.to_string(),
        }
    }

    #[test]
    fn close_or_hide_toggles_scratchpad_when_supported() {
        let st = UmbrielState {
            windows: vec![
                make_test_window("w1", false, true, ""),
                make_test_window("w2", true, true, "term"),
            ],
            ..Default::default()
        };
        assert_eq!(
            decide_close_or_hide(&st, true, true),
            CloseOrHideAction::ToggleScratchpad("term".to_string())
        );
        // Without scratchpad support (e.g. wlroots), closes the window instead.
        assert_eq!(
            decide_close_or_hide(&st, false, false),
            CloseOrHideAction::CloseWindow("w2".to_string())
        );
    }

    #[test]
    fn close_or_hide_closes_normal_focused_window() {
        let st = UmbrielState {
            windows: vec![
                make_test_window("w1", false, true, "term"),
                make_test_window("w2", true, true, ""),
            ],
            ..Default::default()
        };
        assert_eq!(
            decide_close_or_hide(&st, true, true),
            CloseOrHideAction::CloseWindow("w2".to_string())
        );
        assert_eq!(
            decide_close_or_hide(&st, false, false),
            CloseOrHideAction::CloseWindow("w2".to_string())
        );
    }

    #[test]
    fn close_or_hide_falls_back_on_umbriel_and_noops_on_wlroots_when_unfocused() {
        let st = UmbrielState {
            windows: vec![make_test_window("w1", false, true, "")],
            ..Default::default()
        };
        assert_eq!(
            decide_close_or_hide(&st, true, true),
            CloseOrHideAction::CloseFocusedFallback
        );
        assert_eq!(
            decide_close_or_hide(&st, false, false),
            CloseOrHideAction::Noop
        );
    }

    #[test]
    fn force_terminate_on_close_matches_configured_entries_only() {
        let configured = vec!["ExampleGame".to_string(), "  StubbornApp ".to_string()];
        assert!(matches_force_terminate_list("ExampleGame", &configured));
        assert!(matches_force_terminate_list("examplegame", &configured));
        assert!(matches_force_terminate_list("stubbornapp", &configured));
        assert!(!matches_force_terminate_list("OtherApp", &configured));
        assert!(!matches_force_terminate_list("ExampleGame", &[]));
        assert!(!matches_force_terminate_list("", &configured));
    }
}
