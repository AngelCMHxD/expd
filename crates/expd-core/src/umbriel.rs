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
    pub pid: u32,
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub title: String,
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
    pub minimized: bool,
    #[serde(default)]
    pub tab_hidden: bool,
    #[serde(default)]
    pub xwayland: bool,
    #[serde(default)]
    pub content_type: String,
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
                    let mut lines = BufReader::new(stream).lines();
                    let mut state = UmbrielState::default();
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
                                    if let Ok(ws) = serde_json::from_value::<Vec<Workspace>>(env.data)
                                        && ws != state.workspaces
                                    {
                                        state.workspaces = ws;
                                        changed = true;
                                    }
                                }
                                "windows" => {
                                    if let Ok(wins) =
                                        serde_json::from_value::<Vec<WindowInfo>>(env.data)
                                        && wins != state.windows
                                    {
                                        state.windows = wins;
                                        changed = true;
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
    send_action_payload(serde_json::json!({
        "cmd": "action",
        "action": "window-toggle-floating",
        "window": window_id,
    }))
    .await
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

    fn make_test_window(id: &str, active: bool, focused: bool, scratchpad: &str) -> WindowInfo {
        WindowInfo {
            id: id.to_string(),
            pid: 0,
            app_id: "test-app".to_string(),
            title: "Test".to_string(),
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
            minimized: false,
            tab_hidden: false,
            xwayland: false,
            content_type: String::new(),
            x: 0.0,
            y: 0.0,
            w: 800.0,
            h: 600.0,
            scratchpad: scratchpad.to_string(),
        }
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
