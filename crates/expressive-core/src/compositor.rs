use crate::umbriel::{self, UmbrielState};
use crate::wlroots::{self, WlrootsCommand};
use std::os::unix::net::UnixStream as StdUnixStream;
use tokio::sync::{mpsc, watch};
use tracing::info;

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
        if is_umbriel_active() {
            info!("compositor: detected Umbriel session; using native Umbriel IPC backend");
            let state_rx = umbriel::spawn_umbriel_watcher(rt);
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
            }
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
