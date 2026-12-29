use crate::umbriel::{OutputInfo, UmbrielState, WindowInfo, Workspace};
use std::collections::HashMap;
use std::os::fd::AsRawFd;
use tokio::sync::{mpsc, watch};
use tracing::{debug, info, warn};
use wayland_client::protocol::{wl_output, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, event_created_child};
use wayland_protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1::{self, ExtWorkspaceGroupHandleV1},
    ext_workspace_handle_v1::{self, ExtWorkspaceHandleV1},
    ext_workspace_manager_v1::{self, ExtWorkspaceManagerV1},
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};

#[derive(Debug, Clone)]
pub enum WlrootsCommand {
    FocusWindow(String),
    CloseWindow(String),
    SwitchWorkspace { index: i32, output: Option<String> },
    PrevWorkspace,
    NextWorkspace,
}

pub struct WlrootsHandle {
    pub state_rx: watch::Receiver<UmbrielState>,
    pub cmd_tx: mpsc::UnboundedSender<WlrootsCommand>,
}

struct OutputEntry {
    global_name: u32,
    proxy: wl_output::WlOutput,
    name: String,
}

struct ToplevelEntry {
    id: String,
    proxy: ZwlrForeignToplevelHandleV1,
    pending_title: String,
    pending_app_id: String,
    pending_maximized: bool,
    pending_minimized: bool,
    pending_activated: bool,
    pending_fullscreen: bool,
    pending_outputs: Vec<u32>,
    title: String,
    app_id: String,
    maximized: bool,
    minimized: bool,
    activated: bool,
    fullscreen: bool,
    outputs: Vec<u32>,
    ready: bool,
}

struct WorkspaceGroupEntry {
    proxy: ExtWorkspaceGroupHandleV1,
    outputs: Vec<u32>,
    workspaces: Vec<u32>,
}

struct WorkspaceEntry {
    proxy: ExtWorkspaceHandleV1,
    ext_id: String,
    name: String,
    coordinates: Vec<i32>,
    active: bool,
    urgent: bool,
    hidden: bool,
    order: usize,
}

struct WlrootsApp {
    outputs: HashMap<u32, OutputEntry>,
    output_proxy_to_global: HashMap<wayland_client::backend::ObjectId, u32>,
    seat: Option<wl_seat::WlSeat>,
    toplevel_mgr: Option<ZwlrForeignToplevelManagerV1>,
    workspace_mgr: Option<ExtWorkspaceManagerV1>,
    toplevels: HashMap<wayland_client::backend::ObjectId, ToplevelEntry>,
    toplevel_order: Vec<wayland_client::backend::ObjectId>,
    next_toplevel_id: u64,
    ws_groups: HashMap<wayland_client::backend::ObjectId, WorkspaceGroupEntry>,
    workspaces: HashMap<wayland_client::backend::ObjectId, WorkspaceEntry>,
    ws_order_counter: usize,
    dirty: bool,
}

impl WlrootsApp {
    fn new() -> Self {
        Self {
            outputs: HashMap::new(),
            output_proxy_to_global: HashMap::new(),
            seat: None,
            toplevel_mgr: None,
            workspace_mgr: None,
            toplevels: HashMap::new(),
            toplevel_order: Vec::new(),
            next_toplevel_id: 1,
            ws_groups: HashMap::new(),
            workspaces: HashMap::new(),
            ws_order_counter: 0,
            dirty: false,
        }
    }

    fn output_name_for_global(&self, global: u32) -> String {
        self.outputs
            .get(&global)
            .map(|o| o.name.clone())
            .unwrap_or_default()
    }

    fn build_state(&self) -> UmbrielState {
        // 1. Collect workspaces ordered deterministically
        let mut ws_items: Vec<(&wayland_client::backend::ObjectId, &WorkspaceEntry)> = self
            .workspaces
            .iter()
            .filter(|(_, w)| !w.hidden)
            .collect();
        ws_items.sort_by(|(_, a), (_, b)| {
            a.coordinates
                .cmp(&b.coordinates)
                .then_with(|| a.order.cmp(&b.order))
        });

        let mut workspaces: Vec<Workspace> = Vec::with_capacity(ws_items.len());
        let mut active_ws_by_output: HashMap<String, String> = HashMap::new();
        let mut fallback_active_ws = String::new();

        for (pos, (obj_id, w)) in ws_items.iter().enumerate() {
            let mut out_name = String::new();
            for grp in self.ws_groups.values() {
                if grp.workspaces.contains(&obj_id.protocol_id()) {
                    if let Some(&og) = grp.outputs.first() {
                        out_name = self.output_name_for_global(og);
                    }
                    break;
                }
            }
            let id = if !w.ext_id.is_empty() {
                w.ext_id.clone()
            } else if !w.name.is_empty() {
                w.name.clone()
            } else {
                format!("ws-{}", pos + 1)
            };
            let idx = (pos + 1) as i32;
            if w.active {
                if !out_name.is_empty() {
                    active_ws_by_output.insert(out_name.clone(), id.clone());
                }
                if fallback_active_ws.is_empty() {
                    fallback_active_ws = id.clone();
                }
            }
            workspaces.push(Workspace {
                id,
                index: idx,
                name: w.name.clone(),
                output: out_name,
                active: w.active,
                focused: w.active,
                occupied: false,
                urgent: w.urgent,
                window_count: 0,
            });
        }

        // 2. Collect windows in encounter order
        let mut windows: Vec<WindowInfo> = Vec::with_capacity(self.toplevel_order.len());
        let mut focused_output = String::new();
        for (col_idx, obj_id) in self.toplevel_order.iter().enumerate() {
            let Some(t) = self.toplevels.get(obj_id) else {
                continue;
            };
            if !t.ready {
                continue;
            }
            let out_name = t
                .outputs
                .first()
                .map(|g| self.output_name_for_global(*g))
                .unwrap_or_default();
            if t.activated && !out_name.is_empty() {
                focused_output = out_name.clone();
            }
            let visible = !t.minimized;
            let ws_id = if visible {
                active_ws_by_output
                    .get(&out_name)
                    .cloned()
                    .unwrap_or_else(|| fallback_active_ws.clone())
            } else {
                String::new()
            };
            windows.push(WindowInfo {
                id: t.id.clone(),
                app_id: t.app_id.clone(),
                title: t.title.clone(),
                pid: 0,
                output: out_name,
                workspace: ws_id,
                column: col_idx as i32,
                row: 0,
                active: t.activated,
                focused: t.activated,
                visible,
                maximized: t.maximized,
                maximized_to_edges: false,
                fullscreen: t.fullscreen,
                windowed_fullscreen: false,
                floating: false,
                pinned: false,
                minimized: t.minimized,
                tab_hidden: false,
                xwayland: false,
                content_type: String::new(),
                parent: String::new(),
                xdg_tag: String::new(),
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
                scratchpad: String::new(),
            });
        }

        // Update workspace window counts & occupied flags
        for ws in &mut workspaces {
            let count = windows
                .iter()
                .filter(|w| !w.workspace.is_empty() && w.workspace == ws.id)
                .count() as i32;
            ws.window_count = count;
            ws.occupied = count > 0;
        }

        // 3. Collect outputs
        let mut outputs: Vec<OutputInfo> = self
            .outputs
            .values()
            .filter(|o| !o.name.is_empty())
            .map(|o| OutputInfo {
                name: o.name.clone(),
                focused: !focused_output.is_empty() && o.name == focused_output,
                enabled: true,
                active_workspace: active_ws_by_output
                    .get(&o.name)
                    .cloned()
                    .unwrap_or_else(|| fallback_active_ws.clone()),
            })
            .collect();
        outputs.sort_by(|a, b| a.name.cmp(&b.name));

        UmbrielState {
            outputs,
            workspaces,
            windows,
            overview_open: false,
            keyboard_layouts: Vec::new(),
            current_keyboard_layout_index: 0,
            connection_epoch: 1,
            synced: true,
        }
    }

    fn handle_command(&self, cmd: WlrootsCommand) {
        match cmd {
            WlrootsCommand::FocusWindow(id) => {
                let Some(seat) = self.seat.as_ref() else {
                    return;
                };
                if let Some(t) = self.toplevels.values().find(|t| t.id == id) {
                    if t.minimized {
                        t.proxy.unset_minimized();
                    }
                    t.proxy.activate(seat);
                }
            }
            WlrootsCommand::CloseWindow(id) => {
                if let Some(t) = self.toplevels.values().find(|t| t.id == id) {
                    t.proxy.close();
                }
            }
            WlrootsCommand::SwitchWorkspace { index, output } => {
                let Some(mgr) = self.workspace_mgr.as_ref() else {
                    return;
                };
                let sorted = self.sorted_workspace_proxies(output.as_deref());
                if index >= 1
                    && let Some(proxy) = sorted.get((index - 1) as usize)
                {
                    proxy.activate();
                    mgr.commit();
                }
            }
            WlrootsCommand::PrevWorkspace => {
                self.step_workspace(-1);
            }
            WlrootsCommand::NextWorkspace => {
                self.step_workspace(1);
            }
        }
    }

    fn sorted_workspace_proxies(&self, filter_output: Option<&str>) -> Vec<&ExtWorkspaceHandleV1> {
        let mut items: Vec<(&wayland_client::backend::ObjectId, &WorkspaceEntry)> = self
            .workspaces
            .iter()
            .filter(|(oid, w)| {
                if w.hidden {
                    return false;
                }
                if let Some(want_out) = filter_output.filter(|s| !s.is_empty()) {
                    for grp in self.ws_groups.values() {
                        if grp.workspaces.contains(&oid.protocol_id()) {
                            return grp.outputs.is_empty()
                                || grp
                                    .outputs
                                    .iter()
                                    .any(|g| self.output_name_for_global(*g) == want_out);
                        }
                    }
                }
                true
            })
            .collect();
        items.sort_by(|(_, a), (_, b)| {
            a.coordinates
                .cmp(&b.coordinates)
                .then_with(|| a.order.cmp(&b.order))
        });
        items.into_iter().map(|(_, w)| &w.proxy).collect()
    }

    fn step_workspace(&self, delta: isize) {
        let Some(mgr) = self.workspace_mgr.as_ref() else {
            return;
        };
        let mut items: Vec<&WorkspaceEntry> = self
            .workspaces
            .values()
            .filter(|w| !w.hidden)
            .collect();
        if items.len() <= 1 {
            return;
        }
        items.sort_by(|a, b| {
            a.coordinates
                .cmp(&b.coordinates)
                .then_with(|| a.order.cmp(&b.order))
        });
        let cur = items.iter().position(|w| w.active).unwrap_or(0) as isize;
        let len = items.len() as isize;
        let next = (cur + delta).rem_euclid(len) as usize;
        items[next].proxy.activate();
        mgr.commit();
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for WlrootsApp {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_output" => {
                    let out = registry.bind::<wl_output::WlOutput, _, _>(
                        name,
                        version.min(4),
                        qh,
                        name,
                    );
                    state.output_proxy_to_global.insert(out.id(), name);
                    state.outputs.insert(
                        name,
                        OutputEntry {
                            global_name: name,
                            proxy: out,
                            name: String::new(),
                        },
                    );
                }
                "wl_seat" if state.seat.is_none() => {
                    state.seat =
                        Some(registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(1), qh, ()));
                }
                "zwlr_foreign_toplevel_manager_v1" if state.toplevel_mgr.is_none() => {
                    let mgr = registry.bind::<ZwlrForeignToplevelManagerV1, _, _>(
                        name,
                        version.min(3),
                        qh,
                        (),
                    );
                    state.toplevel_mgr = Some(mgr);
                    info!("wlroots: bound zwlr_foreign_toplevel_manager_v1 (v{})", version.min(3));
                }
                "ext_workspace_manager_v1" if state.workspace_mgr.is_none() => {
                    let mgr = registry.bind::<ExtWorkspaceManagerV1, _, _>(
                        name,
                        version.min(1),
                        qh,
                        (),
                    );
                    state.workspace_mgr = Some(mgr);
                    info!("wlroots: bound ext_workspace_manager_v1 (v{})", version.min(1));
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(entry) = state.outputs.remove(&name) {
                    state.output_proxy_to_global.remove(&entry.proxy.id());
                    let _ = entry.global_name;
                    state.dirty = true;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, u32> for WlrootsApp {
    fn event(
        state: &mut Self,
        _proxy: &wl_output::WlOutput,
        event: wl_output::Event,
        global_name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event
            && let Some(entry) = state.outputs.get_mut(global_name)
        {
            entry.name = name;
            state.dirty = true;
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for WlrootsApp {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for WlrootsApp {
    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } => {
                let id = state.next_toplevel_id.to_string();
                state.next_toplevel_id += 1;
                let oid = toplevel.id();
                state.toplevel_order.push(oid.clone());
                state.toplevels.insert(
                    oid,
                    ToplevelEntry {
                        id,
                        proxy: toplevel,
                        pending_title: String::new(),
                        pending_app_id: String::new(),
                        pending_maximized: false,
                        pending_minimized: false,
                        pending_activated: false,
                        pending_fullscreen: false,
                        pending_outputs: Vec::new(),
                        title: String::new(),
                        app_id: String::new(),
                        maximized: false,
                        minimized: false,
                        activated: false,
                        fullscreen: false,
                        outputs: Vec::new(),
                        ready: false,
                    },
                );
            }
            zwlr_foreign_toplevel_manager_v1::Event::Finished => {
                state.toplevel_mgr = None;
            }
            _ => {}
        }
    }

    event_created_child!(WlrootsApp, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for WlrootsApp {
    fn event(
        state: &mut Self,
        proxy: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let oid = proxy.id();
        match event {
            zwlr_foreign_toplevel_handle_v1::Event::Title { title } => {
                if let Some(t) = state.toplevels.get_mut(&oid) {
                    t.pending_title = title;
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                if let Some(t) = state.toplevels.get_mut(&oid) {
                    t.pending_app_id = app_id;
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::OutputEnter { output } => {
                if let Some(&g) = state.output_proxy_to_global.get(&output.id())
                    && let Some(t) = state.toplevels.get_mut(&oid)
                    && !t.pending_outputs.contains(&g)
                {
                    t.pending_outputs.push(g);
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::OutputLeave { output } => {
                if let Some(&g) = state.output_proxy_to_global.get(&output.id())
                    && let Some(t) = state.toplevels.get_mut(&oid)
                {
                    t.pending_outputs.retain(|x| *x != g);
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::State { state: raw } => {
                if let Some(t) = state.toplevels.get_mut(&oid) {
                    t.pending_maximized = false;
                    t.pending_minimized = false;
                    t.pending_activated = false;
                    t.pending_fullscreen = false;
                    for chunk in raw.chunks_exact(4) {
                        let code = u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                        match code {
                            0 => t.pending_maximized = true,
                            1 => t.pending_minimized = true,
                            2 => t.pending_activated = true,
                            3 => t.pending_fullscreen = true,
                            _ => {}
                        }
                    }
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::Done => {
                if let Some(t) = state.toplevels.get_mut(&oid) {
                    t.title = t.pending_title.clone();
                    t.app_id = t.pending_app_id.clone();
                    t.maximized = t.pending_maximized;
                    t.minimized = t.pending_minimized;
                    t.activated = t.pending_activated;
                    t.fullscreen = t.pending_fullscreen;
                    t.outputs = t.pending_outputs.clone();
                    t.ready = true;
                    state.dirty = true;
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::Closed => {
                state.toplevels.remove(&oid);
                state.toplevel_order.retain(|x| x != &oid);
                proxy.destroy();
                state.dirty = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<ExtWorkspaceManagerV1, ()> for WlrootsApp {
    fn event(
        state: &mut Self,
        _: &ExtWorkspaceManagerV1,
        event: ext_workspace_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_workspace_manager_v1::Event::WorkspaceGroup { workspace_group } => {
                let oid = workspace_group.id();
                state.ws_groups.insert(
                    oid,
                    WorkspaceGroupEntry {
                        proxy: workspace_group,
                        outputs: Vec::new(),
                        workspaces: Vec::new(),
                    },
                );
            }
            ext_workspace_manager_v1::Event::Workspace { workspace } => {
                let oid = workspace.id();
                let order = state.ws_order_counter;
                state.ws_order_counter += 1;
                state.workspaces.insert(
                    oid,
                    WorkspaceEntry {
                        proxy: workspace,
                        ext_id: String::new(),
                        name: String::new(),
                        coordinates: Vec::new(),
                        active: false,
                        urgent: false,
                        hidden: false,
                        order,
                    },
                );
            }
            ext_workspace_manager_v1::Event::Done => {
                state.dirty = true;
            }
            ext_workspace_manager_v1::Event::Finished => {
                state.workspace_mgr = None;
            }
            _ => {}
        }
    }

    event_created_child!(WlrootsApp, ExtWorkspaceManagerV1, [
        ext_workspace_manager_v1::EVT_WORKSPACE_GROUP_OPCODE => (ExtWorkspaceGroupHandleV1, ()),
        ext_workspace_manager_v1::EVT_WORKSPACE_OPCODE => (ExtWorkspaceHandleV1, ()),
    ]);
}

impl Dispatch<ExtWorkspaceGroupHandleV1, ()> for WlrootsApp {
    fn event(
        state: &mut Self,
        proxy: &ExtWorkspaceGroupHandleV1,
        event: ext_workspace_group_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let oid = proxy.id();
        match event {
            ext_workspace_group_handle_v1::Event::OutputEnter { output } => {
                if let Some(&g) = state.output_proxy_to_global.get(&output.id())
                    && let Some(grp) = state.ws_groups.get_mut(&oid)
                    && !grp.outputs.contains(&g)
                {
                    grp.outputs.push(g);
                }
            }
            ext_workspace_group_handle_v1::Event::OutputLeave { output } => {
                if let Some(&g) = state.output_proxy_to_global.get(&output.id())
                    && let Some(grp) = state.ws_groups.get_mut(&oid)
                {
                    grp.outputs.retain(|x| *x != g);
                }
            }
            ext_workspace_group_handle_v1::Event::WorkspaceEnter { workspace } => {
                let wid = workspace.id().protocol_id();
                if let Some(grp) = state.ws_groups.get_mut(&oid)
                    && !grp.workspaces.contains(&wid)
                {
                    grp.workspaces.push(wid);
                }
            }
            ext_workspace_group_handle_v1::Event::WorkspaceLeave { workspace } => {
                let wid = workspace.id().protocol_id();
                if let Some(grp) = state.ws_groups.get_mut(&oid) {
                    grp.workspaces.retain(|x| *x != wid);
                }
            }
            ext_workspace_group_handle_v1::Event::Removed => {
                if let Some(grp) = state.ws_groups.remove(&oid) {
                    grp.proxy.destroy();
                }
                state.dirty = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<ExtWorkspaceHandleV1, ()> for WlrootsApp {
    fn event(
        state: &mut Self,
        proxy: &ExtWorkspaceHandleV1,
        event: ext_workspace_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let oid = proxy.id();
        match event {
            ext_workspace_handle_v1::Event::Id { id } => {
                if let Some(w) = state.workspaces.get_mut(&oid) {
                    w.ext_id = id;
                }
            }
            ext_workspace_handle_v1::Event::Name { name } => {
                if let Some(w) = state.workspaces.get_mut(&oid) {
                    w.name = name;
                }
            }
            ext_workspace_handle_v1::Event::Coordinates { coordinates } => {
                if let Some(w) = state.workspaces.get_mut(&oid) {
                    w.coordinates = coordinates
                        .chunks_exact(4)
                        .map(|c| i32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
                        .collect();
                }
            }
            ext_workspace_handle_v1::Event::State { state: st } => {
                if let Some(w) = state.workspaces.get_mut(&oid) {
                    let bits = match st {
                        WEnum::Value(v) => v.bits(),
                        WEnum::Unknown(raw) => raw,
                    };
                    w.active = (bits & ext_workspace_handle_v1::State::Active.bits()) != 0;
                    w.urgent = (bits & ext_workspace_handle_v1::State::Urgent.bits()) != 0;
                    w.hidden = (bits & ext_workspace_handle_v1::State::Hidden.bits()) != 0;
                }
            }
            ext_workspace_handle_v1::Event::Removed => {
                state.workspaces.remove(&oid);
                proxy.destroy();
                state.dirty = true;
            }
            _ => {}
        }
    }
}

/// Spawn a generic wlroots Wayland backend (`zwlr_foreign_toplevel_manager_v1` + optional
/// `ext_workspace_manager_v1`) that publishes the same `UmbrielState` struct over `watch`.
pub fn spawn_wlroots() -> WlrootsHandle {
    let (tx, rx) = watch::channel(UmbrielState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<WlrootsCommand>();

    std::thread::Builder::new()
        .name("wlroots-compositor".into())
        .spawn(move || {
            loop {
                run_wlroots_session(&tx, &mut cmd_rx);
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        })
        .ok();

    WlrootsHandle {
        state_rx: rx,
        cmd_tx,
    }
}

fn run_wlroots_session(
    tx: &watch::Sender<UmbrielState>,
    cmd_rx: &mut mpsc::UnboundedReceiver<WlrootsCommand>,
) {
    let Ok(conn) = Connection::connect_to_env() else {
        debug!("wlroots: Wayland display unavailable");
        return;
    };
    let mut queue = conn.new_event_queue::<WlrootsApp>();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());

    let mut app = WlrootsApp::new();
    if queue.roundtrip(&mut app).is_err() {
        return;
    }
    if queue.roundtrip(&mut app).is_err() {
        return;
    }
    if app.dirty {
        app.dirty = false;
        let _ = tx.send(app.build_state());
    }

    let mut last_state = app.build_state();
    let _ = tx.send(last_state.clone());

    loop {
        let mut flushed = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            app.handle_command(cmd);
            flushed = true;
        }
        if flushed {
            let _ = conn.flush();
        }

        if queue.dispatch_pending(&mut app).is_err() {
            warn!("wlroots: event queue dispatch error");
            return;
        }
        let _ = conn.flush();

        if let Some(guard) = queue.prepare_read() {
            let fd = guard.connection_fd().as_raw_fd();
            let mut pfd = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let rc = unsafe { libc::poll(&mut pfd, 1, 25) };
            if rc > 0 {
                if guard.read().is_err() {
                    return;
                }
                if queue.dispatch_pending(&mut app).is_err() {
                    return;
                }
            } else if rc < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() != std::io::ErrorKind::Interrupted {
                    return;
                }
            }
        }

        if app.dirty {
            app.dirty = false;
            let next = app.build_state();
            if next != last_state {
                last_state = next.clone();
                let _ = tx.send(next);
            }
        }
    }
}
