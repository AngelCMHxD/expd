use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tracing::{debug, info, warn};
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, event_created_child};
use wayland_protocols_wlr::output_management::v1::client::{
    zwlr_output_configuration_head_v1::{self, ZwlrOutputConfigurationHeadV1},
    zwlr_output_configuration_v1::{self, ZwlrOutputConfigurationV1},
    zwlr_output_head_v1::{self, ZwlrOutputHeadV1},
    zwlr_output_manager_v1::{self, ZwlrOutputManagerV1},
    zwlr_output_mode_v1::{self, ZwlrOutputModeV1},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutputModeInfo {
    pub width: i32,
    pub height: i32,
    pub refresh_mhz: i32,
    pub preferred: bool,
    pub current: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutputHeadInfo {
    pub name: String,
    pub config_name: String,
    pub description: String,
    pub make: String,
    pub model: String,
    pub serial: String,
    pub enabled: bool,
    pub width: i32,
    pub height: i32,
    pub refresh_mhz: i32,
    pub logical_w: i32,
    pub logical_h: i32,
    pub pos_x: i32,
    pub pos_y: i32,
    pub scale: f64,
    pub transform: String,
    pub adaptive_sync: bool,
    pub mode: String,
    pub modes: Vec<OutputModeInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplaysState {
    pub available: bool,
    pub outputs: Vec<OutputHeadInfo>,
    pub kanshi_running: bool,
    pub persist_enabled: bool,
    pub pending_confirm: bool,
    pub confirm_seconds: u32,
    pub status_msg: String,
    pub error_msg: String,
}

impl Default for DisplaysState {
    fn default() -> Self {
        Self {
            available: false,
            outputs: Vec::new(),
            kanshi_running: false,
            persist_enabled: true,
            pending_confirm: false,
            confirm_seconds: 0,
            status_msg: String::new(),
            error_msg: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedOutputEntry {
    pub enabled: bool,
    pub width: i32,
    pub height: i32,
    pub refresh_mhz: i32,
    pub pos_x: i32,
    pub pos_y: i32,
    pub scale: f64,
    pub transform: String,
    pub adaptive_sync: bool,
}

impl Default for SavedOutputEntry {
    fn default() -> Self {
        Self {
            enabled: true,
            width: 0,
            height: 0,
            refresh_mhz: 0,
            pos_x: 0,
            pos_y: 0,
            scale: 1.0,
            transform: "normal".into(),
            adaptive_sync: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedOutputsConfig {
    pub persist_enabled: bool,
    pub outputs: HashMap<String, SavedOutputEntry>,
}

impl Default for SavedOutputsConfig {
    fn default() -> Self {
        Self {
            persist_enabled: true,
            outputs: HashMap::new(),
        }
    }
}

impl SavedOutputsConfig {
    pub fn path() -> PathBuf {
        crate::config::ShellConfig::config_dir().join("outputs.toml")
    }

    pub fn load_or_default() -> Self {
        let p = Self::path();
        std::fs::read_to_string(&p)
            .ok()
            .and_then(|s| toml::from_str::<Self>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let dir = crate::config::ShellConfig::config_dir();
        std::fs::create_dir_all(&dir)?;
        let content = toml::to_string_pretty(self)?;
        std::fs::write(Self::path(), content)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct OutputPatch {
    pub config_name: String,
    pub enabled: Option<bool>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub refresh_mhz: Option<i32>,
    pub scale: Option<f64>,
    pub transform: Option<String>,
    pub adaptive_sync: Option<bool>,
}

#[derive(Debug, Clone)]
pub enum DisplayCommand {
    ApplyPositions(Vec<(String, i32, i32)>),
    ApplyOutput(OutputPatch),
    Confirm,
    Revert,
    SetPersist(bool),
    Refresh,
}

pub struct DisplaysHandle {
    pub state_rx: watch::Receiver<DisplaysState>,
    cmd_tx: mpsc::UnboundedSender<DisplayCommand>,
}

impl DisplaysHandle {
    pub fn apply_positions(&self, positions: Vec<(String, i32, i32)>) {
        let _ = self.cmd_tx.send(DisplayCommand::ApplyPositions(positions));
    }
    pub fn apply_output(&self, patch: OutputPatch) {
        let _ = self.cmd_tx.send(DisplayCommand::ApplyOutput(patch));
    }
    pub fn confirm(&self) {
        let _ = self.cmd_tx.send(DisplayCommand::Confirm);
    }
    pub fn revert(&self) {
        let _ = self.cmd_tx.send(DisplayCommand::Revert);
    }
    pub fn set_persist(&self, enabled: bool) {
        let _ = self.cmd_tx.send(DisplayCommand::SetPersist(enabled));
    }
    pub fn refresh(&self) {
        let _ = self.cmd_tx.send(DisplayCommand::Refresh);
    }
}

pub fn is_kanshi_running() -> bool {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return false;
    };
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(s) = fname.to_str() else {
            continue;
        };
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm"))
            && comm.trim() == "kanshi"
        {
            return true;
        }
    }
    false
}

fn format_mode_label(w: i32, h: i32, refresh_mhz: i32) -> String {
    if refresh_mhz <= 0 {
        return format!("{w}x{h}");
    }
    let hz = refresh_mhz as f64 / 1000.0;
    if (hz - hz.round()).abs() < 0.05 {
        format!("{w}x{h}@{}Hz", hz.round() as i32)
    } else {
        format!("{w}x{h}@{hz:.2}Hz")
    }
}

fn transform_to_str(t: wl_output::Transform) -> &'static str {
    match t {
        wl_output::Transform::Normal => "normal",
        wl_output::Transform::_90 => "90",
        wl_output::Transform::_180 => "180",
        wl_output::Transform::_270 => "270",
        wl_output::Transform::Flipped => "flipped",
        wl_output::Transform::Flipped90 => "flipped-90",
        wl_output::Transform::Flipped180 => "flipped-180",
        wl_output::Transform::Flipped270 => "flipped-270",
        _ => "normal",
    }
}

fn str_to_transform(s: &str) -> wl_output::Transform {
    match s {
        "90" => wl_output::Transform::_90,
        "180" => wl_output::Transform::_180,
        "270" => wl_output::Transform::_270,
        "flipped" => wl_output::Transform::Flipped,
        "flipped-90" => wl_output::Transform::Flipped90,
        "flipped-180" => wl_output::Transform::Flipped180,
        "flipped-270" => wl_output::Transform::Flipped270,
        _ => wl_output::Transform::Normal,
    }
}

fn is_rotated_90(transform: &str) -> bool {
    matches!(transform, "90" | "270" | "flipped-90" | "flipped-270")
}

#[derive(Clone)]
struct DesiredHeadSpec {
    config_key: String,
    name: String,
    enabled: bool,
    width: i32,
    height: i32,
    refresh_mhz: i32,
    pos_x: i32,
    pos_y: i32,
    scale: f64,
    transform: String,
    adaptive_sync: bool,
}

struct ModeEntry {
    proxy: ZwlrOutputModeV1,
    width: i32,
    height: i32,
    refresh_mhz: i32,
    preferred: bool,
}

struct HeadEntry {
    proxy: ZwlrOutputHeadV1,
    name: String,
    description: String,
    make: String,
    model: String,
    serial: String,
    enabled: bool,
    current_mode_id: Option<wayland_client::backend::ObjectId>,
    pos_x: i32,
    pos_y: i32,
    scale: f64,
    transform: String,
    adaptive_sync: bool,
    modes: Vec<wayland_client::backend::ObjectId>,
}

impl HeadEntry {
    fn stable_key(&self) -> String {
        let mk = self.make.trim();
        let md = self.model.trim();
        let sn = self.serial.trim();
        if !mk.is_empty() && !md.is_empty() && !sn.is_empty() {
            return format!("{mk} {md} {sn}");
        }
        if !self.description.trim().is_empty() {
            return self.description.trim().to_string();
        }
        self.name.clone()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfigApplyKind {
    UserChange,
    AutoPersist,
    Revert,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfigPhase {
    Testing,
    Applying,
}

struct PendingConfigOp {
    proxy: ZwlrOutputConfigurationV1,
    kind: ConfigApplyKind,
    phase: ConfigPhase,
    previous_snapshot: Vec<DesiredHeadSpec>,
    applied_snapshot: Vec<DesiredHeadSpec>,
}

struct OutputApp {
    manager: Option<ZwlrOutputManagerV1>,
    manager_version: u32,
    serial: u32,
    has_done: bool,
    heads: HashMap<wayland_client::backend::ObjectId, HeadEntry>,
    head_order: Vec<wayland_client::backend::ObjectId>,
    modes: HashMap<wayland_client::backend::ObjectId, ModeEntry>,
    in_flight: Option<PendingConfigOp>,
    // 15-second confirmation countdown state
    confirm_deadline: Option<Instant>,
    revert_snapshot: Option<Vec<DesiredHeadSpec>>,
    confirmed_snapshot: Option<Vec<DesiredHeadSpec>>,
    // Persistence
    allow_auto_persist: bool,
    saved: SavedOutputsConfig,
    last_head_signature: Vec<String>,
    kanshi_running: bool,
    status_msg: String,
    error_msg: String,
    dirty: bool,
}

impl OutputApp {
    fn new(allow_auto_persist: bool) -> Self {
        Self {
            manager: None,
            manager_version: 0,
            serial: 0,
            has_done: false,
            heads: HashMap::new(),
            head_order: Vec::new(),
            modes: HashMap::new(),
            in_flight: None,
            confirm_deadline: None,
            revert_snapshot: None,
            confirmed_snapshot: None,
            allow_auto_persist,
            saved: SavedOutputsConfig::load_or_default(),
            last_head_signature: Vec::new(),
            kanshi_running: is_kanshi_running(),
            status_msg: String::new(),
            error_msg: String::new(),
            dirty: false,
        }
    }

    fn snapshot_current(&self) -> Vec<DesiredHeadSpec> {
        let mut out = Vec::new();
        for oid in &self.head_order {
            let Some(h) = self.heads.get(oid) else {
                continue;
            };
            let (w, ht, r) = h
                .current_mode_id
                .as_ref()
                .and_then(|mid| self.modes.get(mid))
                .map(|m| (m.width, m.height, m.refresh_mhz))
                .unwrap_or((0, 0, 0));
            out.push(DesiredHeadSpec {
                config_key: h.stable_key(),
                name: h.name.clone(),
                enabled: h.enabled,
                width: w,
                height: ht,
                refresh_mhz: r,
                pos_x: h.pos_x,
                pos_y: h.pos_y,
                scale: if h.scale > 0.05 { h.scale } else { 1.0 },
                transform: h.transform.clone(),
                adaptive_sync: h.adaptive_sync,
            });
        }
        out
    }

    fn build_state(&self) -> DisplaysState {
        let mut outputs = Vec::new();
        for oid in &self.head_order {
            let Some(h) = self.heads.get(oid) else {
                continue;
            };
            let mut mode_list: Vec<OutputModeInfo> = h
                .modes
                .iter()
                .filter_map(|mid| {
                    let m = self.modes.get(mid)?;
                    let current = h.current_mode_id.as_ref() == Some(mid);
                    Some(OutputModeInfo {
                        width: m.width,
                        height: m.height,
                        refresh_mhz: m.refresh_mhz,
                        preferred: m.preferred,
                        current,
                        label: format_mode_label(m.width, m.height, m.refresh_mhz),
                    })
                })
                .collect();
            mode_list.sort_by(|a, b| {
                b.width
                    .cmp(&a.width)
                    .then_with(|| b.height.cmp(&a.height))
                    .then_with(|| b.refresh_mhz.cmp(&a.refresh_mhz))
            });

            let cur_mode = mode_list
                .iter()
                .find(|m| m.current)
                .or_else(|| mode_list.iter().find(|m| m.preferred))
                .or_else(|| mode_list.first());
            let (cw, ch, cr, clabel) = cur_mode
                .map(|m| (m.width, m.height, m.refresh_mhz, m.label.clone()))
                .unwrap_or((1920, 1080, 60000, String::new()));

            let scale = if h.scale > 0.05 { h.scale } else { 1.0 };
            let (raw_w, raw_h) = if is_rotated_90(&h.transform) {
                (ch, cw)
            } else {
                (cw, ch)
            };
            let logical_w = ((raw_w as f64) / scale).round().max(1.0) as i32;
            let logical_h = ((raw_h as f64) / scale).round().max(1.0) as i32;

            outputs.push(OutputHeadInfo {
                name: h.name.clone(),
                config_name: h.stable_key(),
                description: if h.description.is_empty() {
                    h.name.clone()
                } else {
                    h.description.clone()
                },
                make: h.make.clone(),
                model: h.model.clone(),
                serial: h.serial.clone(),
                enabled: h.enabled,
                width: cw,
                height: ch,
                refresh_mhz: cr,
                logical_w,
                logical_h,
                pos_x: h.pos_x,
                pos_y: h.pos_y,
                scale,
                transform: h.transform.clone(),
                adaptive_sync: h.adaptive_sync,
                mode: clabel,
                modes: mode_list,
            });
        }

        let (pending_confirm, confirm_seconds) = match self.confirm_deadline {
            Some(dl) => {
                let now = Instant::now();
                if dl > now {
                    (true, (dl - now).as_secs().min(99) as u32 + 1)
                } else {
                    (true, 0)
                }
            }
            None => (false, 0),
        };

        DisplaysState {
            available: self.manager.is_some() && self.has_done,
            outputs,
            kanshi_running: self.kanshi_running,
            persist_enabled: self.saved.persist_enabled,
            pending_confirm,
            confirm_seconds,
            status_msg: self.status_msg.clone(),
            error_msg: self.error_msg.clone(),
        }
    }

    fn find_saved_for(&self, head: &HeadEntry) -> Option<&SavedOutputEntry> {
        let key = head.stable_key();
        self.saved
            .outputs
            .get(&key)
            .or_else(|| {
                if !head.description.is_empty() {
                    self.saved.outputs.get(&head.description)
                } else {
                    None
                }
            })
            .or_else(|| self.saved.outputs.get(&head.name))
    }

    fn maybe_apply_persisted_on_hotplug(&mut self, qh: &QueueHandle<Self>) {
        if !self.allow_auto_persist || !self.saved.persist_enabled || self.in_flight.is_some() {
            return;
        }
        self.kanshi_running = is_kanshi_running();
        if self.kanshi_running {
            return;
        }
        let mut sig: Vec<String> = self
            .head_order
            .iter()
            .filter_map(|oid| self.heads.get(oid).map(|h| h.stable_key()))
            .collect();
        sig.sort();
        if sig.is_empty() || sig == self.last_head_signature {
            return;
        }
        self.last_head_signature = sig;

        let mut any_saved = false;
        let current = self.snapshot_current();
        let mut desired = current.clone();
        for spec in &mut desired {
            let head_opt = self
                .heads
                .values()
                .find(|h| h.stable_key() == spec.config_key || h.name == spec.name);
            if let Some(h) = head_opt
                && let Some(sv) = self.find_saved_for(h)
            {
                any_saved = true;
                spec.enabled = sv.enabled;
                if sv.width > 0 && sv.height > 0 {
                    spec.width = sv.width;
                    spec.height = sv.height;
                    spec.refresh_mhz = sv.refresh_mhz;
                }
                spec.pos_x = sv.pos_x;
                spec.pos_y = sv.pos_y;
                if sv.scale > 0.05 {
                    spec.scale = sv.scale;
                }
                if !sv.transform.is_empty() {
                    spec.transform = sv.transform.clone();
                }
                spec.adaptive_sync = sv.adaptive_sync;
            }
        }
        // Safety: never auto-disable all outputs
        if any_saved && desired.iter().any(|s| s.enabled) {
            let differs = desired.iter().zip(current.iter()).any(|(d, c)| {
                d.enabled != c.enabled
                    || d.width != c.width
                    || d.height != c.height
                    || d.refresh_mhz != c.refresh_mhz
                    || d.pos_x != c.pos_x
                    || d.pos_y != c.pos_y
                    || (d.scale - c.scale).abs() > 0.005
                    || d.transform != c.transform
                    || d.adaptive_sync != c.adaptive_sync
            });
            if differs {
                info!("outputs: applying persisted display configuration via wlr-output-management");
                self.submit_configuration(desired, ConfigApplyKind::AutoPersist, qh);
            }
        }
    }

    fn submit_configuration(
        &mut self,
        desired: Vec<DesiredHeadSpec>,
        kind: ConfigApplyKind,
        qh: &QueueHandle<Self>,
    ) {
        // Pre-validate user & persisted configurations with `test()` before `apply()` so
        // invalid modes/scales/VRR combinations are rejected without flashing monitors.
        // Reverts apply directly so recovery is immediate.
        let phase = if kind == ConfigApplyKind::Revert {
            ConfigPhase::Applying
        } else {
            ConfigPhase::Testing
        };
        self.submit_configuration_phase(desired, kind, phase, None, qh);
    }

    fn submit_configuration_phase(
        &mut self,
        desired: Vec<DesiredHeadSpec>,
        kind: ConfigApplyKind,
        phase: ConfigPhase,
        override_previous: Option<Vec<DesiredHeadSpec>>,
        qh: &QueueHandle<Self>,
    ) {
        let Some(mgr) = self.manager.as_ref() else {
            self.error_msg = "wlr-output-management unavailable".into();
            self.dirty = true;
            return;
        };
        if !desired.iter().any(|s| s.enabled) {
            self.error_msg = "Cannot disable the last active display".into();
            self.dirty = true;
            return;
        }
        if let Some(prev_op) = self.in_flight.take() {
            prev_op.proxy.destroy();
        }

        let prev_snapshot = override_previous.unwrap_or_else(|| self.snapshot_current());
        let cfg = mgr.create_configuration(self.serial, qh, ());

        for oid in &self.head_order {
            let Some(h) = self.heads.get(oid) else {
                continue;
            };
            let key = h.stable_key();
            let spec_opt = desired
                .iter()
                .find(|s| s.config_key == key || s.name == h.name);
            let enabled = spec_opt.map(|s| s.enabled).unwrap_or(h.enabled);
            if !enabled {
                cfg.disable_head(&h.proxy);
                continue;
            }
            let ch = cfg.enable_head(&h.proxy, qh, ());
            if let Some(s) = spec_opt {
                // Prefer exact matching zwlr_output_mode_v1 object
                let matched_mode = h.modes.iter().find_map(|mid| {
                    let m = self.modes.get(mid)?;
                    if m.width == s.width
                        && m.height == s.height
                        && (s.refresh_mhz <= 0 || (m.refresh_mhz - s.refresh_mhz).abs() <= 100)
                    {
                        Some(&m.proxy)
                    } else {
                        None
                    }
                });
                if let Some(mode_proxy) = matched_mode {
                    ch.set_mode(mode_proxy);
                } else if s.width > 0 && s.height > 0 {
                    ch.set_custom_mode(s.width, s.height, s.refresh_mhz.max(0));
                }
                ch.set_position(s.pos_x, s.pos_y);
                ch.set_scale(s.scale.clamp(0.25, 4.0));
                ch.set_transform(str_to_transform(&s.transform));
                if self.manager_version >= 4 {
                    let vrr = if s.adaptive_sync {
                        zwlr_output_head_v1::AdaptiveSyncState::Enabled
                    } else {
                        zwlr_output_head_v1::AdaptiveSyncState::Disabled
                    };
                    ch.set_adaptive_sync(vrr);
                }
            }
        }

        match phase {
            ConfigPhase::Testing => cfg.test(),
            ConfigPhase::Applying => cfg.apply(),
        }
        self.error_msg.clear();
        self.in_flight = Some(PendingConfigOp {
            proxy: cfg,
            kind,
            phase,
            previous_snapshot: prev_snapshot,
            applied_snapshot: desired,
        });
    }

    fn persist_snapshot(&mut self, specs: &[DesiredHeadSpec]) {
        for s in specs {
            if s.config_key.is_empty() {
                continue;
            }
            self.saved.outputs.insert(
                s.config_key.clone(),
                SavedOutputEntry {
                    enabled: s.enabled,
                    width: s.width,
                    height: s.height,
                    refresh_mhz: s.refresh_mhz,
                    pos_x: s.pos_x,
                    pos_y: s.pos_y,
                    scale: s.scale,
                    transform: s.transform.clone(),
                    adaptive_sync: s.adaptive_sync,
                },
            );
        }
        if let Err(err) = self.saved.save() {
            warn!("outputs: failed to save outputs.toml: {err}");
        }
    }

    fn handle_command(&mut self, cmd: DisplayCommand, qh: &QueueHandle<Self>) {
        match cmd {
            DisplayCommand::Refresh => {
                self.kanshi_running = is_kanshi_running();
                self.dirty = true;
            }
            DisplayCommand::SetPersist(en) => {
                self.saved.persist_enabled = en;
                let _ = self.saved.save();
                if en {
                    let cur = self.snapshot_current();
                    self.persist_snapshot(&cur);
                }
                self.dirty = true;
            }
            DisplayCommand::Confirm => {
                self.confirm_deadline = None;
                self.revert_snapshot = None;
                if let Some(specs) = self.confirmed_snapshot.take()
                    && self.saved.persist_enabled
                {
                    self.persist_snapshot(&specs);
                }
                self.status_msg = "Display settings saved".into();
                self.error_msg.clear();
                self.dirty = true;
            }
            DisplayCommand::Revert => {
                self.confirm_deadline = None;
                self.confirmed_snapshot = None;
                if let Some(prev) = self.revert_snapshot.take() {
                    self.status_msg = "Reverted display settings".into();
                    self.submit_configuration(prev, ConfigApplyKind::Revert, qh);
                }
                self.dirty = true;
            }
            DisplayCommand::ApplyPositions(positions) => {
                let mut desired = self.snapshot_current();
                let min_x = positions.iter().map(|(_, x, _)| *x).min().unwrap_or(0);
                let min_y = positions.iter().map(|(_, _, y)| *y).min().unwrap_or(0);
                for (cname, x, y) in positions {
                    if let Some(s) = desired
                        .iter_mut()
                        .find(|d| d.config_key == cname || d.name == cname)
                    {
                        s.pos_x = x - min_x;
                        s.pos_y = y - min_y;
                    }
                }
                self.submit_configuration(desired, ConfigApplyKind::UserChange, qh);
            }
            DisplayCommand::ApplyOutput(patch) => {
                let mut desired = self.snapshot_current();
                if let Some(s) = desired
                    .iter_mut()
                    .find(|d| d.config_key == patch.config_name || d.name == patch.config_name)
                {
                    if let Some(en) = patch.enabled {
                        s.enabled = en;
                    }
                    if let (Some(w), Some(h)) = (patch.width, patch.height) {
                        s.width = w;
                        s.height = h;
                        if let Some(r) = patch.refresh_mhz {
                            s.refresh_mhz = r;
                        }
                    }
                    if let Some(sc) = patch.scale {
                        s.scale = sc.clamp(0.25, 4.0);
                    }
                    if let Some(tr) = patch.transform {
                        s.transform = tr;
                    }
                    if let Some(vrr) = patch.adaptive_sync {
                        s.adaptive_sync = vrr;
                    }
                } else {
                    self.error_msg = format!("Display '{}' not found", patch.config_name);
                    self.dirty = true;
                    return;
                }
                self.submit_configuration(desired, ConfigApplyKind::UserChange, qh);
            }
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for OutputApp {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
            && interface == "zwlr_output_manager_v1"
            && state.manager.is_none()
        {
            let v = version.min(4);
            let mgr = registry.bind::<ZwlrOutputManagerV1, _, _>(name, v, qh, ());
            state.manager = Some(mgr);
            state.manager_version = v;
            info!("outputs: bound zwlr_output_manager_v1 (v{v})");
        }
    }
}

impl Dispatch<ZwlrOutputManagerV1, ()> for OutputApp {
    fn event(
        state: &mut Self,
        _: &ZwlrOutputManagerV1,
        event: zwlr_output_manager_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_output_manager_v1::Event::Head { head } => {
                let oid = head.id();
                state.head_order.push(oid.clone());
                state.heads.insert(
                    oid,
                    HeadEntry {
                        proxy: head,
                        name: String::new(),
                        description: String::new(),
                        make: String::new(),
                        model: String::new(),
                        serial: String::new(),
                        enabled: true,
                        current_mode_id: None,
                        pos_x: 0,
                        pos_y: 0,
                        scale: 1.0,
                        transform: "normal".into(),
                        adaptive_sync: false,
                        modes: Vec::new(),
                    },
                );
            }
            zwlr_output_manager_v1::Event::Done { serial } => {
                state.serial = serial;
                state.has_done = true;
                state.dirty = true;
                state.maybe_apply_persisted_on_hotplug(qh);
            }
            zwlr_output_manager_v1::Event::Finished => {
                state.manager = None;
                state.dirty = true;
            }
            _ => {}
        }
    }

    event_created_child!(OutputApp, ZwlrOutputManagerV1, [
        zwlr_output_manager_v1::EVT_HEAD_OPCODE => (ZwlrOutputHeadV1, ()),
    ]);
}

impl Dispatch<ZwlrOutputHeadV1, ()> for OutputApp {
    fn event(
        state: &mut Self,
        proxy: &ZwlrOutputHeadV1,
        event: zwlr_output_head_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let oid = proxy.id();
        match event {
            zwlr_output_head_v1::Event::Name { name } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.name = name;
                }
            }
            zwlr_output_head_v1::Event::Description { description } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.description = description;
                }
            }
            zwlr_output_head_v1::Event::Make { make } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.make = make;
                }
            }
            zwlr_output_head_v1::Event::Model { model } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.model = model;
                }
            }
            zwlr_output_head_v1::Event::SerialNumber { serial_number } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.serial = serial_number;
                }
            }
            zwlr_output_head_v1::Event::Mode { mode } => {
                let mid = mode.id();
                state.modes.insert(
                    mid.clone(),
                    ModeEntry {
                        proxy: mode,
                        width: 0,
                        height: 0,
                        refresh_mhz: 0,
                        preferred: false,
                    },
                );
                if let Some(h) = state.heads.get_mut(&oid)
                    && !h.modes.contains(&mid)
                {
                    h.modes.push(mid);
                }
            }
            zwlr_output_head_v1::Event::Enabled { enabled } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.enabled = enabled != 0;
                }
            }
            zwlr_output_head_v1::Event::CurrentMode { mode } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.current_mode_id = Some(mode.id());
                }
            }
            zwlr_output_head_v1::Event::Position { x, y } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.pos_x = x;
                    h.pos_y = y;
                }
            }
            zwlr_output_head_v1::Event::Transform { transform } => {
                if let Some(h) = state.heads.get_mut(&oid)
                    && let WEnum::Value(t) = transform
                {
                    h.transform = transform_to_str(t).to_string();
                }
            }
            zwlr_output_head_v1::Event::Scale { scale } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.scale = scale;
                }
            }
            zwlr_output_head_v1::Event::AdaptiveSync { state: st } => {
                if let Some(h) = state.heads.get_mut(&oid) {
                    h.adaptive_sync = matches!(
                        st,
                        WEnum::Value(zwlr_output_head_v1::AdaptiveSyncState::Enabled)
                    );
                }
            }
            zwlr_output_head_v1::Event::Finished => {
                if let Some(h) = state.heads.remove(&oid) {
                    for mid in &h.modes {
                        if let Some(m) = state.modes.remove(mid)
                            && state.manager_version >= 3
                        {
                            m.proxy.release();
                        }
                    }
                    if state.manager_version >= 3 {
                        h.proxy.release();
                    }
                }
                state.head_order.retain(|x| x != &oid);
                state.dirty = true;
            }
            _ => {}
        }
    }

    event_created_child!(OutputApp, ZwlrOutputHeadV1, [
        zwlr_output_head_v1::EVT_MODE_OPCODE => (ZwlrOutputModeV1, ()),
    ]);
}

impl Dispatch<ZwlrOutputModeV1, ()> for OutputApp {
    fn event(
        state: &mut Self,
        proxy: &ZwlrOutputModeV1,
        event: zwlr_output_mode_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let mid = proxy.id();
        match event {
            zwlr_output_mode_v1::Event::Size { width, height } => {
                if let Some(m) = state.modes.get_mut(&mid) {
                    m.width = width;
                    m.height = height;
                }
            }
            zwlr_output_mode_v1::Event::Refresh { refresh } => {
                if let Some(m) = state.modes.get_mut(&mid) {
                    m.refresh_mhz = refresh;
                }
            }
            zwlr_output_mode_v1::Event::Preferred => {
                if let Some(m) = state.modes.get_mut(&mid) {
                    m.preferred = true;
                }
            }
            zwlr_output_mode_v1::Event::Finished => {
                state.modes.remove(&mid);
                for h in state.heads.values_mut() {
                    h.modes.retain(|x| x != &mid);
                    if h.current_mode_id.as_ref() == Some(&mid) {
                        h.current_mode_id = None;
                    }
                }
                if state.manager_version >= 3 {
                    proxy.release();
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrOutputConfigurationV1, ()> for OutputApp {
    fn event(
        state: &mut Self,
        proxy: &ZwlrOutputConfigurationV1,
        event: zwlr_output_configuration_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let Some(op) = state.in_flight.take() else {
            proxy.destroy();
            return;
        };
        if op.proxy.id() != proxy.id() {
            state.in_flight = Some(op);
            proxy.destroy();
            return;
        }
        op.proxy.destroy();

        match event {
            zwlr_output_configuration_v1::Event::Succeeded => match op.phase {
                ConfigPhase::Testing => {
                    // Pre-validation passed! Now commit atomically with a fresh configuration object.
                    state.submit_configuration_phase(
                        op.applied_snapshot,
                        op.kind,
                        ConfigPhase::Applying,
                        Some(op.previous_snapshot),
                        qh,
                    );
                }
                ConfigPhase::Applying => match op.kind {
                    ConfigApplyKind::UserChange => {
                        // Keep the earliest pre-edit snapshot if user makes rapid consecutive edits
                        if state.revert_snapshot.is_none() {
                            state.revert_snapshot = Some(op.previous_snapshot);
                        }
                        state.confirmed_snapshot = Some(op.applied_snapshot);
                        state.confirm_deadline = Some(Instant::now() + Duration::from_secs(15));
                        state.status_msg = "Applied — keep changes?".into();
                        state.error_msg.clear();
                        state.dirty = true;
                    }
                    ConfigApplyKind::AutoPersist => {
                        info!("outputs: persisted display layout applied cleanly");
                        state.dirty = true;
                    }
                    ConfigApplyKind::Revert => {
                        state.status_msg = "Reverted to previous display settings".into();
                        state.error_msg.clear();
                        state.dirty = true;
                    }
                },
            },
            zwlr_output_configuration_v1::Event::Failed => {
                warn!("outputs: zwlr_output_configuration_v1 {:?} failed", matches!(op.phase, ConfigPhase::Testing));
                state.error_msg = match op.phase {
                    ConfigPhase::Testing => {
                        "Display configuration rejected by compositor (pre-validation failed)".into()
                    }
                    ConfigPhase::Applying => {
                        "Compositor failed to apply this display configuration".into()
                    }
                };
                state.dirty = true;
            }
            zwlr_output_configuration_v1::Event::Cancelled => {
                state.error_msg = "Display configuration changed concurrently; please retry".into();
                state.dirty = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrOutputConfigurationHeadV1, ()> for OutputApp {
    fn event(
        _: &mut Self,
        _: &ZwlrOutputConfigurationHeadV1,
        _: zwlr_output_configuration_head_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

pub fn spawn_outputs(is_umbriel: bool, side_by_side: bool) -> DisplaysHandle {
    let (tx, rx) = watch::channel(DisplaysState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<DisplayCommand>();
    let allow_auto_persist = !is_umbriel && !side_by_side;

    std::thread::Builder::new()
        .name("wlr-outputs".into())
        .spawn(move || {
            loop {
                run_outputs_session(&tx, &mut cmd_rx, allow_auto_persist);
                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .ok();

    DisplaysHandle {
        state_rx: rx,
        cmd_tx,
    }
}

fn run_outputs_session(
    tx: &watch::Sender<DisplaysState>,
    cmd_rx: &mut mpsc::UnboundedReceiver<DisplayCommand>,
    allow_auto_persist: bool,
) {
    let Ok(conn) = Connection::connect_to_env() else {
        debug!("outputs: Wayland display unavailable");
        return;
    };
    let mut queue = conn.new_event_queue::<OutputApp>();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());

    let mut app = OutputApp::new(allow_auto_persist);
    if queue.roundtrip(&mut app).is_err() {
        return;
    }
    if queue.roundtrip(&mut app).is_err() {
        return;
    }

    let mut last_state = app.build_state();
    let _ = tx.send(last_state.clone());
    let mut last_confirm_tick = Instant::now();

    loop {
        let mut flushed = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            app.handle_command(cmd, &qh);
            flushed = true;
        }

        // Check 15-second confirmation auto-revert countdown
        if let Some(deadline) = app.confirm_deadline {
            let now = Instant::now();
            if now >= deadline {
                app.confirm_deadline = None;
                app.confirmed_snapshot = None;
                if let Some(prev) = app.revert_snapshot.take() {
                    info!("outputs: confirmation timed out; auto-reverting display settings");
                    app.submit_configuration(prev, ConfigApplyKind::Revert, &qh);
                    flushed = true;
                }
                app.dirty = true;
            } else if now.duration_since(last_confirm_tick) >= Duration::from_millis(500) {
                last_confirm_tick = now;
                app.dirty = true;
            }
        }

        if flushed {
            let _ = conn.flush();
        }

        if queue.dispatch_pending(&mut app).is_err() {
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
            let rc = unsafe { libc::poll(&mut pfd, 1, 40) };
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
