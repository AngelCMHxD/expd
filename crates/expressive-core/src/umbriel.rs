use serde::Deserialize;
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::watch;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Workspace {
    pub id: String,
    pub index: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub occupied: bool,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default)]
    pub window_count: i32,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct WindowInfo {
    pub id: String,
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub pid: i32,
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub workspace: String,
    #[serde(default = "default_neg_one")]
    pub column: i32,
    #[serde(default = "default_neg_one")]
    pub row: i32,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub visible: bool,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub maximized_to_edges: bool,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub windowed_fullscreen: bool,
    #[serde(default)]
    pub floating: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub minimized: bool,
    #[serde(default)]
    pub tab_hidden: bool,
    #[serde(default)]
    pub xwayland: bool,
    #[serde(default)]
    pub content_type: String,
    #[serde(default)]
    pub parent: String,
    #[serde(default)]
    pub xdg_tag: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub w: f64,
    #[serde(default)]
    pub h: f64,
    #[serde(default)]
    pub scratchpad: String,
}

fn default_neg_one() -> i32 {
    -1
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScratchpadSummary {
    pub name: String,
    pub app_id: String,
    pub visible: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct OutputInfo {
    pub name: String,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub active_workspace: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UmbrielState {
    pub outputs: Vec<OutputInfo>,
    pub workspaces: Vec<Workspace>,
    pub windows: Vec<WindowInfo>,
    pub overview_open: bool,
    pub keyboard_layouts: Vec<String>,
    pub current_keyboard_layout_index: usize,
    /// Monotonically incremented each time the Umbriel IPC stream connects or reconnects.
    pub connection_epoch: u64,
    /// True once both initial `workspaces` and `windows` snapshots have arrived for `connection_epoch`.
    pub synced: bool,
}

impl UmbrielState {
    pub fn focused_output(&self) -> &str {
        if let Some(o) = self
            .outputs
            .iter()
            .find(|o| o.enabled && o.focused && !o.name.is_empty())
        {
            return o.name.as_str();
        }
        if let Some(w) = self
            .windows
            .iter()
            .find(|w| w.active && w.focused && !w.output.is_empty())
        {
            return w.output.as_str();
        }
        if let Some(ws) = self
            .workspaces
            .iter()
            .find(|ws| ws.focused && !ws.output.is_empty())
        {
            return ws.output.as_str();
        }
        ""
    }

    pub fn focused_window_id(&self) -> &str {
        self.windows
            .iter()
            .find(|w| w.active && w.focused && !w.id.is_empty())
            .map(|w| w.id.as_str())
            .unwrap_or("")
    }

    pub fn focused_workspace_id(&self) -> &str {
        self.workspaces
            .iter()
            .find(|ws| ws.focused && !ws.id.is_empty())
            .map(|ws| ws.id.as_str())
            .unwrap_or("")
    }
    pub fn current_layout_name(&self) -> &str {
        self.keyboard_layouts
            .get(self.current_keyboard_layout_index)
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn current_layout_code(&self) -> String {
        layout_short_code(self.current_layout_name(), &self.keyboard_layouts)
    }

    pub fn has_multiple_layouts(&self) -> bool {
        self.keyboard_layouts.len() > 1
    }

    /// Windows belonging to `ws_id` (excluding scratchpads), ordered by scrolling `(column, row, id)`
    /// — 1:1 with `Umbriel.windowsInWorkspace(wsId)`.
    pub fn windows_in_workspace(&self, ws_id: &str) -> Vec<&WindowInfo> {
        let mut list: Vec<&WindowInfo> = self
            .windows
            .iter()
            .filter(|w| w.workspace == ws_id && w.scratchpad.is_empty())
            .collect();
        list.sort_by(|a, b| {
            let ca = if a.column >= 0 { a.column } else { 999 };
            let cb = if b.column >= 0 { b.column } else { 999 };
            let ra = if a.row >= 0 { a.row } else { 999 };
            let rb = if b.row >= 0 { b.row } else { 999 };
            ca.cmp(&cb).then_with(|| ra.cmp(&rb)).then_with(|| a.id.cmp(&b.id))
        });
        list
    }

    /// Deduplicated scratchpad groups preserving encounter order, 1:1 with `TopBarCenterPill.qml`.
    pub fn scratchpads(&self) -> Vec<ScratchpadSummary> {
        let mut out: Vec<ScratchpadSummary> = Vec::new();
        for w in &self.windows {
            if w.scratchpad.is_empty() {
                continue;
            }
            if let Some(existing) = out.iter_mut().find(|s| s.name == w.scratchpad) {
                if w.visible {
                    existing.visible = true;
                }
            } else {
                out.push(ScratchpadSummary {
                    name: w.scratchpad.clone(),
                    app_id: w.app_id.clone(),
                    visible: w.visible,
                });
            }
        }
        out
    }
}

pub fn layout_short_code(name: &str, all_layouts: &[String]) -> String {
    let s = name.trim();
    if s.is_empty() {
        return String::new();
    }
    let low = s.to_lowercase();
    if low.contains("uk") || low.contains("united kingdom") || low.contains("british") {
        return "GB".into();
    }
    if low.contains("latin american") {
        let has_other_es = all_layouts.iter().any(|l| {
            let ll = l.to_lowercase();
            ll.contains("spanish") && !ll.contains("latin")
        });
        return if has_other_es { "LA" } else { "ES" }.into();
    }
    if low.contains("english (us") || low == "us" || low.contains("american") {
        return "US".into();
    }
    if low.contains("spanish") {
        return "ES".into();
    }
    if low.contains("french") {
        return "FR".into();
    }
    if low.contains("german") {
        return "DE".into();
    }
    if low.contains("portuguese") || low.contains("brazil") {
        return "BR".into();
    }
    if low.contains("japanese") {
        return "JP".into();
    }
    if low.contains("russian") {
        return "RU".into();
    }
    s.chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

#[derive(Deserialize)]
struct SubscribeEnvelope {
    event: String,
    data: serde_json::Value,
}

#[derive(Deserialize)]
struct KeyboardLayoutPayload {
    #[serde(default)]
    names: Vec<String>,
    #[serde(default)]
    current_index: usize,
}

#[derive(Deserialize)]
struct OverviewPayload {
    #[serde(default)]
    open: bool,
}

pub fn socket_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("UMBRIEL_SOCKET")
        && !path.is_empty()
    {
        return Some(PathBuf::from(path));
    }
    let runtime = std::env::var("XDG_RUNTIME_DIR").ok()?;
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    Some(PathBuf::from(runtime).join(format!("umbriel-{display}.sock")))
}

/// Spawn a native async subscriber directly on `$UMBRIEL_SOCKET` (zero `umbriel` CLI forks).
pub fn spawn_umbriel_watcher(rt: &tokio::runtime::Handle) -> watch::Receiver<UmbrielState> {
    let (tx, rx) = watch::channel(UmbrielState::default());

    rt.spawn(async move {
        let mut epoch: u64 = 0;
        loop {
            let Some(path) = socket_path() else {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                continue;
            };

            match UnixStream::connect(&path).await {
                Ok(mut stream) => {
                    let sub_req = "{\"cmd\":\"subscribe\",\"events\":[\"outputs\",\"workspaces\",\"windows\",\"overview\",\"keyboard_layout\"]}\n";
                    if let Err(err) = stream.write_all(sub_req.as_bytes()).await {
                        tracing::warn!("Umbriel subscribe write failed: {err}");
                        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                        continue;
                    }
                    epoch = epoch.wrapping_add(1);
                    let mut lines = BufReader::new(stream).lines();
                    let mut state = UmbrielState {
                        connection_epoch: epoch,
                        synced: false,
                        ..Default::default()
                    };
                    let mut got_workspaces = false;
                    let mut got_windows = false;
                    while let Ok(Some(line)) = lines.next_line().await {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        if let Ok(env) = serde_json::from_str::<SubscribeEnvelope>(trimmed) {
                            let mut changed = false;
                            match env.event.as_str() {
                                "outputs" => {
                                    if let Ok(outs) =
                                        serde_json::from_value::<Vec<OutputInfo>>(env.data)
                                        && outs != state.outputs
                                    {
                                        state.outputs = outs;
                                        changed = true;
                                    }
                                }
                                "workspaces" => {
                                    if let Ok(ws) = serde_json::from_value::<Vec<Workspace>>(env.data) {
                                        let first = !got_workspaces;
                                        got_workspaces = true;
                                        if ws != state.workspaces || first {
                                            state.workspaces = ws;
                                            changed = true;
                                        }
                                    }
                                }
                                "windows" => {
                                    if let Ok(wins) =
                                        serde_json::from_value::<Vec<WindowInfo>>(env.data)
                                        && wins != state.windows
                                    {
                                        let first = !got_windows;
                                        got_windows = true;
                                        if wins != state.windows || first {
                                            state.windows = wins;
                                            changed = true;
                                        }
                                    }
                                }
                                "overview" => {
                                    if let Ok(ov) =
                                        serde_json::from_value::<OverviewPayload>(env.data)
                                        && ov.open != state.overview_open
                                    {
                                        state.overview_open = ov.open;
                                        changed = true;
                                    }
                                }
                                "keyboard_layout" => {
                                    if let Ok(kl) =
                                        serde_json::from_value::<KeyboardLayoutPayload>(env.data)
                                        && (kl.names != state.keyboard_layouts
                                            || kl.current_index != state.current_keyboard_layout_index)
                                    {
                                        state.keyboard_layouts = kl.names;
                                        state.current_keyboard_layout_index = kl.current_index;
                                        changed = true;
                                    }
                                }
                                _ => {}
                            }
                            if !state.synced && got_workspaces && got_windows {
                                state.synced = true;
                                changed = true;
                            }
                            if changed {
                                let _ = tx.send(state.clone());
                            }
                        }
                    }
                }
                Err(err) => {
                    tracing::debug!("Umbriel socket connect failed ({}): {err}", path.display());
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        }
    });

    rx
}

/// Send an Umbriel compositor action JSON payload directly over `$UMBRIEL_SOCKET`.
pub async fn send_action_payload(payload: serde_json::Value) -> anyhow::Result<()> {
    let path = socket_path().ok_or_else(|| anyhow::anyhow!("UMBRIEL_SOCKET not set"))?;
    let mut stream = UnixStream::connect(&path).await?;
    let mut line = payload.to_string();
    line.push('\n');
    stream.write_all(line.as_bytes()).await?;
    let mut resp = String::new();
    let mut reader = BufReader::new(stream);
    if reader.read_line(&mut resp).await.is_ok()
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&resp)
        && let Some(err) = val.get("err").and_then(|v| v.as_str())
    {
        tracing::warn!("umbriel action failed ({}): {err}", payload);
        anyhow::bail!("umbriel action failed: {err}");
    }
    Ok(())
}

pub async fn send_action(action: &str) -> anyhow::Result<()> {
    send_action_payload(serde_json::json!({
        "cmd": "action",
        "action": action,
    }))
    .await
}

pub async fn switch_workspace(index: i32, output: Option<&str>) -> anyhow::Result<()> {
    // Umbriel expects an integer `workspace` for positional `--index` switching
    // (a string targets a named workspace and fails for unnamed dynamic indices).
    let mut payload = serde_json::json!({
        "cmd": "action",
        "action": "workspace-switch",
        "workspace": index,
    });
    if let Some(out) = output.filter(|s| !s.is_empty())
        && let Some(map) = payload.as_object_mut()
    {
        map.insert("output".to_string(), serde_json::Value::String(out.to_string()));
    }
    send_action_payload(payload).await
}

pub async fn focus_window(window_id: &str) -> anyhow::Result<()> {
    send_action_payload(serde_json::json!({
        "cmd": "action",
        "action": "window-focus",
        "window": window_id,
    }))
    .await
}

pub async fn toggle_window_floating(window_id: &str) -> anyhow::Result<()> {
    let payload = serde_json::json!({
        "cmd": "action",
        "action": "window-toggle-floating",
        "window": window_id,
    });
    if send_action_payload(payload).await.is_ok() {
        return Ok(());
    }
    let status = tokio::process::Command::new("umbriel")
        .args(["msg", "window-toggle-floating", window_id])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await?;
    if !status.success() {
        anyhow::bail!("umbriel msg window-toggle-floating exited with {status}");
    }
    Ok(())
}

pub async fn center_window() -> anyhow::Result<()> {
    send_action("window-center").await
}

pub async fn move_focused_window_to_workspace(workspace: &str) -> anyhow::Result<()> {
    send_action_payload(serde_json::json!({
        "cmd": "action",
        "action": "window-move-to-workspace",
        "workspace": workspace,
    }))
    .await
}

async fn wait_for_window_focus(
    rx: &mut watch::Receiver<UmbrielState>,
    window_id: &str,
    timeout: std::time::Duration,
) -> bool {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        if rx.borrow().focused_window_id() == window_id {
            return true;
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return false;
        }
        match tokio::time::timeout(deadline - now, rx.changed()).await {
            Ok(Ok(())) => continue,
            _ => return false,
        }
    }
}

pub fn find_settings_window<'a>(
    st: &'a UmbrielState,
    exclude_id: Option<&str>,
) -> Option<&'a WindowInfo> {
    st.windows.iter().find(|w| {
        !w.id.is_empty()
            && exclude_id.is_none_or(|ex| w.id != ex)
            && (w.title == "expd Settings" || w.app_id.eq_ignore_ascii_case("expd"))
    })
}

/// Ensures the `expd Settings` window is focused and optionally moved to the target workspace.
/// Only floats and centers on `initial_present` (creation) so user tiling/placement is preserved
/// on re-focus. Verifies snapshot focus before sending unscoped Umbriel actions.
pub async fn present_settings_window(
    mut rx: watch::Receiver<UmbrielState>,
    exclude_id: Option<String>,
    initial_present: bool,
    move_to_workspace: Option<String>,
) {
    let exclude = exclude_id.filter(|s| !s.is_empty());
    let target_ws = move_to_workspace.filter(|s| !s.is_empty());
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(1500);
    let target = loop {
        if let Some(w) = find_settings_window(&rx.borrow(), exclude.as_deref()) {
            break Some((w.id.clone(), w.floating, w.workspace.clone()));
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
    if let Some((id, was_floating, cur_ws)) = target {
        if let Some(ws) = target_ws.as_deref()
            && cur_ws != ws
        {
            let _ = focus_window(&id).await;
            if wait_for_window_focus(&mut rx, &id, std::time::Duration::from_millis(200)).await {
                let _ = move_focused_window_to_workspace(ws).await;
            }
        }
        if initial_present && !was_floating {
            let _ = toggle_window_floating(&id).await;
        }
        let _ = focus_window(&id).await;
        if initial_present
            && !was_floating
            && wait_for_window_focus(&mut rx, &id, std::time::Duration::from_millis(200)).await
        {
            let _ = center_window().await;
        }
    }
}

pub async fn close_window(window_id: &str) -> anyhow::Result<()> {
    send_action_payload(serde_json::json!({
        "cmd": "action",
        "action": "window-close",
        "window": window_id,
    }))
    .await
}

pub async fn toggle_scratchpad(name: &str) -> anyhow::Result<()> {
    send_action_payload(serde_json::json!({
        "cmd": "action",
        "action": "scratchpad-toggle",
        "scratchpad": name,
    }))
    .await
}

pub async fn toggle_overview() -> anyhow::Result<()> {
    send_action("overview-toggle").await
}

/// Cycle Umbriel keyboard layout directly to a specific index.
pub async fn select_keyboard_layout(current_idx: usize, target_idx: usize, count: usize) {
    if count <= 1 {
        return;
    }
    let steps = (target_idx + count - (current_idx % count)) % count;
    for _ in 0..steps {
        let _ = send_action("keyboard-layout-next").await;
    }
}

/// Move the currently focused window to workspace `index` (1-based) on `output`,
/// switching focus to that workspace (Umbriel's standard `window-move-to-workspace`).
/// Uses the direct Unix socket action first and falls back to `umbriel msg` if needed.
pub async fn move_window_to_workspace(index: i32, output: Option<&str>) -> anyhow::Result<()> {
    let mut payload = serde_json::json!({
        "cmd": "action",
        "action": "window-move-to-workspace",
        "workspace": index,
    });
    if let Some(out) = output.filter(|s| !s.is_empty())
        && let Some(map) = payload.as_object_mut()
    {
        map.insert(
            "output".to_string(),
            serde_json::Value::String(out.to_string()),
        );
    }
    if send_action_payload(payload).await.is_ok() {
        return Ok(());
    }

    let idx_str = index.to_string();
    let mut cmd = tokio::process::Command::new("umbriel");
    cmd.args(["msg", "window-move-to-workspace", "--index", &idx_str]);
    if let Some(out) = output.filter(|s| !s.is_empty()) {
        cmd.args(["--output", out]);
    }
    let status = cmd
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await?;
    if !status.success() {
        anyhow::bail!("umbriel msg window-move-to-workspace exited with {status}");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingWorkspaceMove {
    pub window_id: String,
    pub needs_focus: bool,
    pub target_index: i32,
    pub output: String,
}

fn is_ignored_auxiliary_window(w: &WindowInfo) -> bool {
    let app_lo = w.app_id.trim().to_ascii_lowercase();
    let title_lo = w.title.trim().to_ascii_lowercase();
    let tag_lo = w.xdg_tag.trim().to_ascii_lowercase();

    if tag_lo.contains("dialog") || tag_lo.contains("popup") || tag_lo.contains("notification") {
        return true;
    }
    if title_lo.starts_with("notificationtoasts_") {
        return true;
    }
    if app_lo == "expd"
        || app_lo.contains("polkit")
        || app_lo.contains("pinentry")
        || app_lo.contains("notification")
        || app_lo.contains("sharepicker")
        || app_lo.contains("xdg-desktop-portal")
    {
        return true;
    }
    false
}

/// Returns true if a newly opened window qualifies to be moved to a fresh empty workspace.
pub fn qualifies_for_new_workspace(w: &WindowInfo) -> bool {
    if w.id.is_empty() || w.workspace.is_empty() || w.output.is_empty() {
        return false;
    }
    if w.floating || w.pinned || w.minimized || !w.visible {
        return false;
    }
    if !w.scratchpad.is_empty() || !w.parent.is_empty() {
        return false;
    }
    if is_ignored_auxiliary_window(w) {
        return false;
    }
    true
}

/// Finds the last empty dynamic workspace index on `output` (excluding `current_ws_id`).
pub fn find_empty_dynamic_workspace(
    state: &UmbrielState,
    output: &str,
    current_ws_id: &str,
) -> Option<i32> {
    let mut best_empty: Option<i32> = None;
    let mut max_index: i32 = 0;

    for ws in &state.workspaces {
        if ws.output != output {
            continue;
        }
        if ws.index > max_index {
            max_index = ws.index;
        }
        if ws.id == current_ws_id {
            continue;
        }
        let has_windows = ws.occupied
            || ws.window_count > 0
            || state
                .windows
                .iter()
                .any(|w| w.workspace == ws.id && w.scratchpad.is_empty());
        if !has_windows && best_empty.is_none_or(|cur| ws.index > cur) {
            best_empty = Some(ws.index);
        }
    }

    if let Some(idx) = best_empty {
        return Some(idx);
    }
    if max_index > 0 && max_index < 64 {
        return Some(max_index + 1);
    }
    None
}

/// Pure stateful tracker for "open new windows in an empty workspace".
/// Keeps `known_ids` synchronized across startup, reconnects, and feature toggles so existing
/// windows are never moved unexpectedly.
#[derive(Debug, Default)]
pub struct AutoNewWorkspaceTracker {
    seeded_epoch: Option<u64>,
    known_ids: std::collections::HashSet<String>,
}

impl AutoNewWorkspaceTracker {
    pub fn process_state(
        &mut self,
        state: &UmbrielState,
        enabled: bool,
    ) -> Vec<PendingWorkspaceMove> {
        if !state.synced {
            return Vec::new();
        }

        let current_ids: std::collections::HashSet<String> = state
            .windows
            .iter()
            .filter(|w| !w.id.is_empty())
            .map(|w| w.id.clone())
            .collect();

        // First synced snapshot after startup or Umbriel reconnect: seed all existing windows.
        if self.seeded_epoch != Some(state.connection_epoch) {
            self.seeded_epoch = Some(state.connection_epoch);
            self.known_ids = current_ids;
            return Vec::new();
        }

        // Remove closed windows so the set never grows unbounded.
        self.known_ids.retain(|id| current_ids.contains(id));

        if !enabled {
            // Keep known_ids up to date while disabled so toggling on never moves existing windows.
            self.known_ids.extend(current_ids);
            return Vec::new();
        }

        let mut moves = Vec::new();
        let mut newly_seen = Vec::new();

        for w in &state.windows {
            if w.id.is_empty() || self.known_ids.contains(&w.id) {
                continue;
            }
            newly_seen.push(w.id.clone());

            if !qualifies_for_new_workspace(w) {
                continue;
            }

            // Only move if the window's current workspace already has at least one other regular window.
            let other_in_ws = state.windows.iter().any(|o| {
                o.id != w.id
                    && o.workspace == w.workspace
                    && o.scratchpad.is_empty()
                    && !o.pinned
                    && !o.minimized
            });
            if !other_in_ws {
                continue;
            }

            if let Some(target_index) =
                find_empty_dynamic_workspace(state, &w.output, &w.workspace)
            {
                moves.push(PendingWorkspaceMove {
                    window_id: w.id.clone(),
                    needs_focus: !(w.active && w.focused),
                    target_index,
                    output: w.output.clone(),
                });
            }
        }

        for id in newly_seen {
            self.known_ids.insert(id);
        }

        moves
    }
}

/// Spawns a single long-lived task on the existing Umbriel `watch::Receiver<UmbrielState>`.
/// No duplicate listeners are ever created when toggling the setting or reloading config.
pub fn spawn_auto_new_workspace_task(
    rt: &tokio::runtime::Handle,
    mut state_rx: watch::Receiver<UmbrielState>,
    enabled: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    rt.spawn(async move {
        let mut tracker = AutoNewWorkspaceTracker::default();
        loop {
            let moves = {
                let st = state_rx.borrow().clone();
                let on = enabled.load(std::sync::atomic::Ordering::Relaxed);
                tracker.process_state(&st, on)
            };

            for mv in moves {
                tracing::debug!(
                    "umbriel auto-new-workspace: moving window {} to workspace {} on {}",
                    mv.window_id,
                    mv.target_index,
                    mv.output
                );
                if mv.needs_focus {
                    let _ = focus_window(&mv.window_id).await;
                }
                if let Err(err) =
                    move_window_to_workspace(mv.target_index, Some(&mv.output)).await
                {
                    tracing::warn!(
                        "umbriel auto-new-workspace: failed to move {}: {err}",
                        mv.window_id
                    );
                }
            }

            if state_rx.changed().await.is_err() {
                break;
            }
        }
    });
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseOrHideAction {
    ToggleScratchpad(String),
    CloseWindow(String),
    CloseFocusedFallback,
}

pub fn decide_close_or_hide(state: &UmbrielState) -> CloseOrHideAction {
    if let Some(w) = state.windows.iter().find(|w| w.active && w.focused) {
        if !w.scratchpad.is_empty() {
            return CloseOrHideAction::ToggleScratchpad(w.scratchpad.clone());
        }
        return CloseOrHideAction::CloseWindow(w.id.clone());
    }
    CloseOrHideAction::CloseFocusedFallback
}

pub async fn close_or_hide_focused(state: &UmbrielState) -> anyhow::Result<()> {
    match decide_close_or_hide(state) {
        CloseOrHideAction::ToggleScratchpad(name) => toggle_scratchpad(&name).await,
        CloseOrHideAction::CloseWindow(id) => close_window(&id).await,
        CloseOrHideAction::CloseFocusedFallback => send_action("window-close").await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_ws(id: &str, index: i32, output: &str, occupied: bool, count: i32) -> Workspace {
        Workspace {
            id: id.to_string(),
            index,
            name: index.to_string(),
            output: output.to_string(),
            active: occupied,
            focused: occupied,
            occupied,
            urgent: false,
            window_count: count,
        }
    }

    fn mk_win(id: &str, ws: &str, output: &str) -> WindowInfo {
        WindowInfo {
            id: id.to_string(),
            app_id: "com.mitchellh.ghostty".to_string(),
            title: "Ghostty".to_string(),
            pid: 1000,
            output: output.to_string(),
            workspace: ws.to_string(),
            column: 0,
            row: 0,
            active: true,
            focused: true,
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
            w: 1200.0,
            h: 800.0,
            scratchpad: String::new(),
        }
    }

    fn make_test_window(id: &str, active: bool, focused: bool, scratchpad: &str) -> WindowInfo {
        WindowInfo {
            id: id.to_string(),
            app_id: "test-app".to_string(),
            title: "Test".to_string(),
            pid: 1000,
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
    fn startup_and_reconnect_seed_existing_windows_without_moving() {
        let mut tracker = AutoNewWorkspaceTracker::default();
        let mut st = UmbrielState {
            connection_epoch: 1,
            synced: false,
            workspaces: vec![mk_ws("ws-1", 1, "DP-1", true, 2), mk_ws("ws-2", 2, "DP-1", false, 0)],
            windows: vec![mk_win("w1", "ws-1", "DP-1"), mk_win("w2", "ws-1", "DP-1")],
            ..Default::default()
        };
        assert!(tracker.process_state(&st, true).is_empty());

        // First synced snapshot seeds w1 and w2 without moving either.
        st.synced = true;
        assert!(tracker.process_state(&st, true).is_empty());

        // Reconnect (new epoch) with same or extra windows also seeds cleanly.
        st.connection_epoch = 2;
        st.windows.push(mk_win("w3", "ws-1", "DP-1"));
        assert!(tracker.process_state(&st, true).is_empty());
    }

    #[test]
    fn moves_new_tiled_window_on_occupied_workspace_to_last_empty_on_same_output() {
        let mut tracker = AutoNewWorkspaceTracker::default();
        let mut st = UmbrielState {
            connection_epoch: 1,
            synced: true,
            workspaces: vec![
                mk_ws("ws-1", 1, "DP-1", true, 1),
                mk_ws("ws-2", 2, "DP-1", false, 0),
                mk_ws("ws-3", 3, "DP-1", false, 0),
                mk_ws("ws-h1", 1, "HDMI-A-1", true, 1),
                mk_ws("ws-h2", 2, "HDMI-A-1", false, 0),
            ],
            windows: vec![mk_win("w1", "ws-1", "DP-1")],
            ..Default::default()
        };
        assert!(tracker.process_state(&st, true).is_empty());

        // Open a second tiled window on ws-1 (DP-1).
        st.windows.push(mk_win("w2", "ws-1", "DP-1"));
        let moves = tracker.process_state(&st, true);
        assert_eq!(
            moves,
            vec![PendingWorkspaceMove {
                window_id: "w2".to_string(),
                needs_focus: false,
                target_index: 3,
                output: "DP-1".to_string(),
            }]
        );

        // Subsequent events for w2 do not re-move it.
        assert!(tracker.process_state(&st, true).is_empty());
    }

    #[test]
    fn ignores_first_window_on_empty_workspace() {
        let mut tracker = AutoNewWorkspaceTracker::default();
        let mut st = UmbrielState {
            connection_epoch: 1,
            synced: true,
            workspaces: vec![
                mk_ws("ws-1", 1, "DP-1", false, 0),
                mk_ws("ws-2", 2, "DP-1", false, 0),
            ],
            windows: vec![],
            ..Default::default()
        };
        assert!(tracker.process_state(&st, true).is_empty());

        st.windows.push(mk_win("w1", "ws-1", "DP-1"));
        assert!(tracker.process_state(&st, true).is_empty());
    }

    #[test]
    fn ignores_floating_pinned_scratchpad_dialogs_and_notifications() {
        let mut tracker = AutoNewWorkspaceTracker::default();
        let mut st = UmbrielState {
            connection_epoch: 1,
            synced: true,
            workspaces: vec![
                mk_ws("ws-1", 1, "DP-1", true, 1),
                mk_ws("ws-2", 2, "DP-1", false, 0),
            ],
            windows: vec![mk_win("w-base", "ws-1", "DP-1")],
            ..Default::default()
        };
        assert!(tracker.process_state(&st, true).is_empty());

        let mut floating = mk_win("w-float", "ws-1", "DP-1");
        floating.floating = true;

        let mut pinned = mk_win("w-pin", "ws-1", "DP-1");
        pinned.pinned = true;

        let mut scratch = mk_win("w-sp", "ws-1", "DP-1");
        scratch.scratchpad = "term".to_string();

        let mut dialog = mk_win("w-dlg", "ws-1", "DP-1");
        dialog.parent = "w-base".to_string();

        let mut notif = mk_win("w-notif", "ws-1", "DP-1");
        notif.title = "notificationtoasts_1_desktop".to_string();

        let mut portal = mk_win("w-portal", "ws-1", "DP-1");
        portal.app_id = "dev.noctalia.UmbrielSharePicker".to_string();

        st.windows
            .extend([floating, pinned, scratch, dialog, notif, portal]);
        assert!(tracker.process_state(&st, true).is_empty());
    }

    #[test]
    fn enabling_toggle_later_does_not_move_already_open_windows() {
        let mut tracker = AutoNewWorkspaceTracker::default();
        let mut st = UmbrielState {
            connection_epoch: 1,
            synced: true,
            workspaces: vec![
                mk_ws("ws-1", 1, "DP-1", true, 1),
                mk_ws("ws-2", 2, "DP-1", false, 0),
            ],
            windows: vec![mk_win("w1", "ws-1", "DP-1")],
            ..Default::default()
        };
        assert!(tracker.process_state(&st, false).is_empty());

        // w2 opens while feature is disabled.
        st.windows.push(mk_win("w2", "ws-1", "DP-1"));
        assert!(tracker.process_state(&st, false).is_empty());

        // User enables the toggle: neither w1 nor w2 should move.
        assert!(tracker.process_state(&st, true).is_empty());

        // Only w3 opened afterwards gets moved.
        st.windows.push(mk_win("w3", "ws-1", "DP-1"));
        let moves = tracker.process_state(&st, true);
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].window_id, "w3");
        assert_eq!(moves[0].target_index, 2);
    }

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
    }

    #[test]
    fn close_or_hide_toggles_scratchpad_for_focused_scratchpad_window() {
        let st = UmbrielState {
            windows: vec![
                make_test_window("w1", false, true, ""),
                make_test_window("w2", true, true, "term"),
            ],
            ..Default::default()
        };
        assert_eq!(
            decide_close_or_hide(&st),
            CloseOrHideAction::ToggleScratchpad("term".to_string())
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
            decide_close_or_hide(&st),
            CloseOrHideAction::CloseWindow("w2".to_string())
        );
    }

    #[test]
    fn close_or_hide_falls_back_when_no_focused_window() {
        let st = UmbrielState {
            windows: vec![make_test_window("w1", false, true, "")],
            ..Default::default()
        };
        assert_eq!(
            decide_close_or_hide(&st),
            CloseOrHideAction::CloseFocusedFallback
        );
    }
}
