//! Compositor-agnostic trait facade wrapping `umbriel` so `expd-shell`
//! stays decoupled from compositor wire details.

use crate::umbriel::{self, UmbrielState};
use std::sync::Arc;
use tokio::runtime::Handle;
use tokio::sync::watch;

pub trait CompositorBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn state_rx(&self) -> watch::Receiver<UmbrielState>;
    fn focus_workspace(&self, index: i32, output: Option<String>);
    fn prev_workspace(&self);
    fn next_workspace(&self);
    fn toggle_overview(&self);
    fn next_keyboard_layout(&self);
    fn switch_keyboard_layout(&self, target_idx: usize);
    fn focus_window(&self, id: String);
    fn close_window(&self, id: String);
    fn close_or_hide_focused(&self);
    fn toggle_scratchpad(&self, name: String);
    fn present_settings_window(&self);
}

pub struct UmbrielCompositor {
    rt: Handle,
    state_rx: watch::Receiver<UmbrielState>,
}

impl UmbrielCompositor {
    pub fn spawn(rt: &Handle) -> Arc<Self> {
        let state_rx = umbriel::spawn_umbriel_watcher(rt);
        Arc::new(Self {
            rt: rt.clone(),
            state_rx,
        })
    }
}

impl CompositorBackend for UmbrielCompositor {
    fn name(&self) -> &'static str {
        "Umbriel"
    }

    fn state_rx(&self) -> watch::Receiver<UmbrielState> {
        self.state_rx.clone()
    }

    fn focus_workspace(&self, index: i32, output: Option<String>) {
        self.rt.spawn(async move {
            let _ = umbriel::switch_workspace(index, output.as_deref()).await;
        });
    }

    fn prev_workspace(&self) {
        self.rt.spawn(async {
            let _ = umbriel::send_action("focus-workspace-up").await;
        });
    }

    fn next_workspace(&self) {
        self.rt.spawn(async {
            let _ = umbriel::send_action("focus-workspace-down").await;
        });
    }

    fn toggle_overview(&self) {
        self.rt.spawn(async {
            let _ = umbriel::toggle_overview().await;
        });
    }

    fn next_keyboard_layout(&self) {
        self.rt.spawn(async {
            let _ = umbriel::send_action("switch-layout").await;
        });
    }

    fn switch_keyboard_layout(&self, target_idx: usize) {
        let st = self.state_rx.borrow().clone();
        let cur = st.current_keyboard_layout_index;
        let count = st.keyboard_layouts.len();
        self.rt.spawn(async move {
            umbriel::select_keyboard_layout(cur, target_idx, count).await;
        });
    }

    fn focus_window(&self, id: String) {
        self.rt.spawn(async move {
            let _ = umbriel::focus_window(&id).await;
        });
    }

    fn close_window(&self, id: String) {
        self.rt.spawn(async move {
            let _ = umbriel::close_window(&id).await;
        });
    }

    fn close_or_hide_focused(&self) {
        let st = self.state_rx.borrow().clone();
        self.rt.spawn(async move {
            let _ = umbriel::close_or_hide_focused(&st).await;
        });
    }

    fn toggle_scratchpad(&self, name: String) {
        self.rt.spawn(async move {
            let _ = umbriel::toggle_scratchpad(&name).await;
        });
    }

    fn present_settings_window(&self) {
        let rx = self.state_rx.clone();
        let target_ws = rx.borrow().focused_workspace_id().to_string();
        let move_ws = (!target_ws.is_empty()).then_some(target_ws);
        self.rt.spawn(async move {
            let _ = umbriel::present_settings_window(rx, None, true, move_ws).await;
        });
    }
}

pub type DynCompositor = Arc<dyn CompositorBackend>;
