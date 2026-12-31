use crate::config::{PluginsConfig, ShellConfig};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

pub const PLUGIN_API_VERSION: u32 = 1;
pub const MIN_INTERVAL_SEC: u64 = 5;
pub const MAX_BACKOFF_SEC: u64 = 300;
pub const MAX_IPC_REPLY_BYTES: usize = 16000;
pub const MAX_CONSECUTIVE_FAILURES: u32 = 5;
pub const MAX_PLUGIN_LOGS: usize = 100;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistroPackageSpec {
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub fedora: Option<String>,
    #[serde(default)]
    pub debian: Option<String>,
    #[serde(default)]
    pub opensuse: Option<String>,
    #[serde(default)]
    pub manual: Option<String>,
    #[serde(default, alias = "manual_url")]
    pub manual_url: Option<String>,
}

fn default_api_version() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default, alias = "icon_tint")]
    pub icon_tint: Option<bool>,
    #[serde(default = "default_api_version", alias = "api_version")]
    pub api_version: u32,
    #[serde(default, alias = "plugin_api_minver")]
    pub plugin_api_minver: Option<u32>,
    #[serde(default)]
    pub slots: PluginSlots,
    #[serde(default)]
    pub data_source: Option<DataSourceSpec>,
    #[serde(default)]
    pub ipc: Vec<IpcCommandSpec>,
    #[serde(default, alias = "requires_bins")]
    pub requires_bins: Vec<String>,
    #[serde(default)]
    pub requires: HashMap<String, DistroPackageSpec>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub config_schema: HashMap<String, ConfigFieldSchema>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSlots {
    #[serde(default)]
    pub bar: Vec<BarSlotSpec>,
    #[serde(default)]
    pub widgets: Vec<WidgetSlotSpec>,
    #[serde(default, alias = "qs_tile", alias = "qs_tiles")]
    pub qs_tiles: Vec<QsTileSlotSpec>,
    #[serde(default)]
    pub launcher: Vec<LauncherSlotSpec>,
    #[serde(default)]
    pub settings: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QsTileSlotSpec {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_qs_style")]
    pub style: String, // "toggle" | "menu"
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default, alias = "menu_entry")]
    pub menu_entry: Option<String>,
    #[serde(default, alias = "on_toggle")]
    pub on_toggle: Vec<String>,
    #[serde(default)]
    pub data_source: Option<DataSourceSpec>,
}

fn default_qs_style() -> String {
    "toggle".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSlotSpec {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub command: Vec<String>,
    #[serde(default = "default_timeout_sec")]
    pub timeout_sec: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarSlotSpec {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub popup_entry: Option<String>,
    #[serde(default = "default_bar_template")]
    pub template: String,
    #[serde(default = "default_bar_section")]
    pub default_section: String,
    #[serde(default)]
    pub on_click: Vec<String>,
    #[serde(default, alias = "on_right_click")]
    pub on_right_click: Vec<String>,
    #[serde(default, alias = "on_middle_click")]
    pub on_middle_click: Vec<String>,
    #[serde(default, alias = "on_scroll_up")]
    pub on_scroll_up: Vec<String>,
    #[serde(default, alias = "on_scroll_down")]
    pub on_scroll_down: Vec<String>,
    #[serde(default)]
    pub data_source: Option<DataSourceSpec>,
}

fn default_bar_template() -> String {
    "pill".to_string()
}

fn default_bar_section() -> String {
    "right".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSlotSpec {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default = "default_widget_template")]
    pub template: String,
    #[serde(default = "default_widget_width")]
    pub width: i32,
    #[serde(default = "default_widget_height")]
    pub height: i32,
    #[serde(default)]
    pub on_click: Vec<String>,
    #[serde(default, alias = "on_right_click")]
    pub on_right_click: Vec<String>,
    #[serde(default, alias = "on_middle_click")]
    pub on_middle_click: Vec<String>,
    #[serde(default, alias = "on_scroll_up")]
    pub on_scroll_up: Vec<String>,
    #[serde(default, alias = "on_scroll_down")]
    pub on_scroll_down: Vec<String>,
    #[serde(default)]
    pub data_source: Option<DataSourceSpec>,
}

fn default_widget_template() -> String {
    "card".to_string()
}

fn default_widget_width() -> i32 {
    244
}

fn default_widget_height() -> i32 {
    136
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSourceSpec {
    pub command: Vec<String>,
    #[serde(default = "default_data_mode")]
    pub mode: String, // "oneshot" | "stream"
    #[serde(default = "default_interval_sec")]
    pub interval_sec: u64,
    #[serde(default = "default_timeout_sec")]
    pub timeout_sec: u64,
}

fn default_data_mode() -> String {
    "oneshot".to_string()
}

fn default_interval_sec() -> u64 {
    60
}

fn default_timeout_sec() -> u64 {
    10
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcCommandSpec {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub command: Vec<String>,
    #[serde(default = "default_timeout_sec")]
    pub timeout_sec: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFieldSchema {
    #[serde(rename = "type")]
    pub field_type: String,
    #[serde(default)]
    pub values: Vec<String>,
    #[serde(default)]
    pub default: Option<Value>,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct PluginRecord {
    pub id: String,
    pub dir: PathBuf,
    pub status: String, // "ok" | "disabled" | "invalid" | "incompatible"
    pub error: String,
    pub enabled: bool,
    pub manifest: Option<PluginManifest>,
    /// Resolved icon path (when `manifest.icon` is a relative path inside the plugin dir).
    pub icon_path: Option<PathBuf>,
    /// Resolved absolute paths for slot entry / popup QML files.
    pub entry_paths: HashMap<String, PathBuf>,
}

#[derive(Debug, Clone, Default)]
struct RunnerState {
    data: Value,
    error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct RunnerKey {
    plugin_id: String,
    /// `"shared"` for plugin-level `dataSource`, or `"bar:<slotId>"` / `"widget:<slotId>"` for slot override.
    slot_key: String,
}

struct ActiveRunner {
    spec: DataSourceSpec,
    plugin_dir: PathBuf,
    instance_id: Option<String>,
    task: JoinHandle<()>,
}

pub enum IpcOutcome {
    Reply(String),
    EmitQml,
}

struct PluginInner {
    records: Vec<PluginRecord>,
    runner_states: HashMap<RunnerKey, RunnerState>,
    runners: HashMap<RunnerKey, ActiveRunner>,
    /// Last known plugins config, used to inject EXPD_PLUGIN_CONFIG_JSON into runners/commands.
    plugins_cfg: PluginsConfig,
    /// Per-plugin ring buffer of recent stderr / error log lines.
    logs: HashMap<String, VecDeque<String>>,
    /// Per-plugin cache-busting counter incremented on selective reload.
    plugin_reload_seqs: HashMap<String, u64>,
    reload_seq: u64,
    master_enabled: bool,
}

pub struct PluginManager {
    rt: Handle,
    emit: Arc<dyn Fn(&Value) + Send + Sync>,
    inner: Arc<Mutex<PluginInner>>,
}

pub fn plugins_dir() -> PathBuf {
    ShellConfig::config_dir().join("plugins")
}

pub fn plugin_cache_dir(id: &str) -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expd")
        .join("plugins")
        .join(id)
}

pub fn plugin_data_dir(id: &str) -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expd")
        .join("plugins")
        .join(id)
}

pub fn read_plugin_storage(id: &str) -> Map<String, Value> {
    let path = plugin_data_dir(id).join("storage.json");
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

pub fn write_plugin_storage_key(id: &str, key: &str, value: Value) -> Result<Map<String, Value>, String> {
    if !is_valid_id(id) || key.is_empty() {
        return Err("invalid plugin id or storage key".into());
    }
    let dir = plugin_data_dir(id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut map = read_plugin_storage(id);
    if value.is_null() {
        map.remove(key);
    } else {
        map.insert(key.to_string(), value);
    }
    let serialized = serde_json::to_string_pretty(&Value::Object(map.clone()))
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("storage.json"), serialized).map_err(|e| e.to_string())?;
    Ok(map)
}

pub async fn http_request(
    method: &str,
    url: &str,
    body: Option<String>,
    headers: Vec<(String, String)>,
    timeout_sec: u64,
) -> (bool, i32, String, String) {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_sec.clamp(1, 30)))
        .user_agent("expd-plugin-http")
        .build()
    {
        Ok(c) => c,
        Err(e) => return (false, 0, String::new(), e.to_string()),
    };
    let mut req = match method {
        "POST" => client.post(url),
        "PUT" => client.put(url),
        "DELETE" => client.delete(url),
        _ => client.get(url),
    };
    for (k, v) in headers {
        req = req.header(k, v);
    }
    if let Some(b) = body {
        req = req.body(b);
    }
    match req.send().await {
        Ok(resp) => {
            let status = resp.status().as_u16() as i32;
            let ok = resp.status().is_success();
            let text = resp.text().await.unwrap_or_default();
            (ok, status, text, String::new())
        }
        Err(e) => (false, 0, String::new(), e.to_string()),
    }
}

pub fn clear_all_caches() {
    let base = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expd");
    let _ = std::fs::remove_dir_all(base.join("plugins"));
    let _ = std::fs::remove_dir_all(base.join("plugin-catalogs"));
}

fn is_valid_segment(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

pub fn is_valid_id(s: &str) -> bool {
    if let Some((author, codename)) = s.split_once('/') {
        !codename.contains('/') && is_valid_segment(author) && is_valid_segment(codename)
    } else {
        is_valid_segment(s)
    }
}

/// Parses `"plugin:<pluginId>:<slotId>"` into `(&pluginId, &slotId)`.
pub fn parse_slot_ref(s: &str) -> Option<(&str, &str)> {
    let rest = s.strip_prefix("plugin:")?;
    let (pid, sid) = rest.split_once(':')?;
    if sid.contains(':') || !is_valid_id(pid) || !is_valid_segment(sid) {
        return None;
    }
    Some((pid, sid))
}

fn looks_like_rel_or_abs_path(s: &str) -> bool {
    s.starts_with('.') || s.contains('/') || Path::new(s).is_absolute()
}

fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Computes exponential backoff capped at `MAX_BACKOFF_SEC`.
pub fn next_backoff_sec(base_interval_sec: u64, consecutive_failures: u32) -> u64 {
    let base = base_interval_sec.max(MIN_INTERVAL_SEC);
    if consecutive_failures == 0 {
        return base;
    }
    let shift = consecutive_failures.min(6);
    let mult = 1u64 << shift;
    base.saturating_mul(mult).min(MAX_BACKOFF_SEC)
}

fn resolve_contained_path(plugin_dir: &Path, rel: &str, must_exist: bool) -> Result<PathBuf, String> {
    if rel.trim().is_empty() {
        return Err("path cannot be empty".to_string());
    }
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return Err(format!("path must be relative: {rel}"));
    }
    for comp in rel_path.components() {
        if matches!(comp, Component::ParentDir | Component::RootDir | Component::Prefix(_)) {
            return Err(format!("path escapes plugin directory: {rel}"));
        }
    }
    let canon_root = plugin_dir
        .canonicalize()
        .map_err(|e| format!("cannot canonicalize plugin dir: {e}"))?;
    let joined = canon_root.join(rel_path);
    if must_exist || joined.exists() {
        let canon_target = joined
            .canonicalize()
            .map_err(|e| format!("missing or unreadable path '{rel}': {e}"))?;
        if !canon_target.starts_with(&canon_root) {
            return Err(format!("symlink escapes plugin directory: {rel}"));
        }
        Ok(canon_target)
    } else {
        Ok(joined)
    }
}

fn validate_command(plugin_dir: &Path, cmd: &[String], label: &str) -> Result<(), String> {
    let Some(first) = cmd.first() else {
        return Err(format!("{label}.command cannot be empty"));
    };
    if first.trim().is_empty() {
        return Err(format!("{label}.command[0] cannot be empty"));
    }
    if looks_like_rel_or_abs_path(first) {
        let _ = resolve_contained_path(plugin_dir, first, true)?;
    }
    Ok(())
}

fn validate_data_source(plugin_dir: &Path, ds: &DataSourceSpec, label: &str) -> Result<(), String> {
    if !matches!(ds.mode.as_str(), "oneshot" | "stream") {
        return Err(format!(
            "{label}.mode must be 'oneshot' or 'stream' (got '{}')",
            ds.mode
        ));
    }
    validate_command(plugin_dir, &ds.command, label)
}

fn load_single_plugin(dir: &Path, enabled_set: &HashSet<String>) -> Option<PluginRecord> {
    let folder_name = dir.file_name()?.to_str()?.to_string();
    let toml_path = dir.join("plugin.toml");
    let json_path = dir.join("manifest.json");
    let (manifest_path, is_toml) = if toml_path.is_file() {
        (toml_path, true)
    } else if json_path.is_file() {
        (json_path, false)
    } else {
        return None;
    };
    let manifest_label = if is_toml { "plugin.toml" } else { "manifest.json" };
    let enabled_by_folder = enabled_set.contains(&folder_name);

    let raw = match std::fs::read_to_string(&manifest_path) {
        Ok(r) => r,
        Err(err) => {
            return Some(PluginRecord {
                id: folder_name,
                dir: dir.to_path_buf(),
                status: "invalid".into(),
                error: format!("cannot read {manifest_label}: {err}"),
                enabled: enabled_by_folder,
                manifest: None,
                icon_path: None,
                entry_paths: HashMap::new(),
            });
        }
    };

    let parsed: Result<PluginManifest, String> = if is_toml {
        toml::from_str(&raw).map_err(|e| e.to_string())
    } else {
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    };
    let manifest: PluginManifest = match parsed {
        Ok(m) => m,
        Err(err) => {
            return Some(PluginRecord {
                id: folder_name,
                dir: dir.to_path_buf(),
                status: "invalid".into(),
                error: format!("invalid {manifest_label}: {err}"),
                enabled: enabled_by_folder,
                manifest: None,
                icon_path: None,
                entry_paths: HashMap::new(),
            });
        }
    };
    let enabled = enabled_set.contains(&manifest.id) || enabled_by_folder;

    let min_ver = manifest.plugin_api_minver.unwrap_or(manifest.api_version);
    if min_ver == 0 || min_ver > PLUGIN_API_VERSION {
        let err = format!(
            "unsupported plugin_api_minver {min_ver} (max supported {PLUGIN_API_VERSION})"
        );
        return Some(PluginRecord {
            id: manifest.id.clone(),
            dir: dir.to_path_buf(),
            status: "incompatible".into(),
            error: err,
            enabled,
            manifest: Some(manifest),
            icon_path: None,
            entry_paths: HashMap::new(),
        });
    }

    if !is_valid_id(&manifest.id) {
        let err = format!("invalid plugin id '{}'", manifest.id);
        return Some(PluginRecord {
            id: folder_name,
            dir: dir.to_path_buf(),
            status: "invalid".into(),
            error: err,
            enabled,
            manifest: None,
            icon_path: None,
            entry_paths: HashMap::new(),
        });
    }

    let folder_matches = manifest.id == folder_name
        || manifest
            .id
            .split_once('/')
            .is_some_and(|(author, codename)| {
                codename == folder_name || format!("{author}-{codename}") == folder_name
            });
    if !folder_matches {
        let err = format!(
            "manifest id '{}' does not match folder name '{folder_name}'",
            manifest.id
        );
        return Some(PluginRecord {
            id: folder_name,
            dir: dir.to_path_buf(),
            status: "invalid".into(),
            error: err,
            enabled,
            manifest: None,
            icon_path: None,
            entry_paths: HashMap::new(),
        });
    }

    if manifest.slots.bar.is_empty()
        && manifest.slots.widgets.is_empty()
        && manifest.slots.qs_tiles.is_empty()
        && manifest.slots.launcher.is_empty()
        && manifest.slots.settings.is_none()
    {
        return Some(invalid_record(
            dir,
            manifest,
            enabled,
            "manifest must declare at least one slot".into(),
        ));
    }

    let mut icon_path = None;
    if let Some(icon) = &manifest.icon
        && looks_like_rel_or_abs_path(icon)
    {
        match resolve_contained_path(dir, icon, true) {
            Ok(p) => icon_path = Some(p),
            Err(err) => {
                let msg = format!("icon: {err}");
                return Some(invalid_record(dir, manifest, enabled, msg));
            }
        }
    }

    if let Some(ds) = &manifest.data_source
        && let Err(err) = validate_data_source(dir, ds, "dataSource")
    {
        return Some(invalid_record(dir, manifest, enabled, err));
    }

    let mut ipc_names = HashSet::new();
    for cmd in &manifest.ipc {
        if !is_valid_id(&cmd.name) {
            let msg = format!("invalid ipc command name '{}'", cmd.name);
            return Some(invalid_record(dir, manifest, enabled, msg));
        }
        if !ipc_names.insert(cmd.name.clone()) {
            let msg = format!("duplicate ipc command name '{}'", cmd.name);
            return Some(invalid_record(dir, manifest, enabled, msg));
        }
        if !cmd.command.is_empty()
            && let Err(err) = validate_command(dir, &cmd.command, &format!("ipc.{}", cmd.name))
        {
            return Some(invalid_record(dir, manifest, enabled, err));
        }
    }

    let mut entry_paths = HashMap::new();
    let mut bar_ids = HashSet::new();
    for slot in &manifest.slots.bar {
        if !is_valid_id(&slot.id) {
            let msg = format!("invalid bar slot id '{}'", slot.id);
            return Some(invalid_record(dir, manifest, enabled, msg));
        }
        if !bar_ids.insert(slot.id.clone()) {
            let msg = format!("duplicate bar slot id '{}'", slot.id);
            return Some(invalid_record(dir, manifest, enabled, msg));
        }
        if let Some(entry) = &slot.entry {
            match resolve_contained_path(dir, entry, true) {
                Ok(p) => {
                    entry_paths.insert(format!("bar:{}", slot.id), p);
                }
                Err(err) => {
                    let msg = format!("bar.{}: {err}", slot.id);
                    return Some(invalid_record(dir, manifest, enabled, msg));
                }
            }
        }
        if let Some(popup) = &slot.popup_entry {
            match resolve_contained_path(dir, popup, true) {
                Ok(p) => {
                    entry_paths.insert(format!("popup:{}", slot.id), p);
                }
                Err(err) => {
                    let msg = format!("bar.{}.popupEntry: {err}", slot.id);
                    return Some(invalid_record(dir, manifest, enabled, msg));
                }
            }
        }
        if !slot.on_click.is_empty()
            && let Err(err) = validate_command(dir, &slot.on_click, &format!("bar.{}.onClick", slot.id))
        {
            return Some(invalid_record(dir, manifest, enabled, err));
        }
        if let Some(ds) = &slot.data_source
            && let Err(err) = validate_data_source(dir, ds, &format!("bar.{}.dataSource", slot.id))
        {
            return Some(invalid_record(dir, manifest, enabled, err));
        }
    }

    let mut widget_ids = HashSet::new();
    for slot in &manifest.slots.widgets {
        if !is_valid_id(&slot.id) {
            let msg = format!("invalid widget slot id '{}'", slot.id);
            return Some(invalid_record(dir, manifest, enabled, msg));
        }
        if !widget_ids.insert(slot.id.clone()) {
            let msg = format!("duplicate widget slot id '{}'", slot.id);
            return Some(invalid_record(dir, manifest, enabled, msg));
        }
        if let Some(entry) = &slot.entry {
            match resolve_contained_path(dir, entry, true) {
                Ok(p) => {
                    entry_paths.insert(format!("widget:{}", slot.id), p);
                }
                Err(err) => {
                    let msg = format!("widgets.{}: {err}", slot.id);
                    return Some(invalid_record(dir, manifest, enabled, msg));
                }
            }
        }
        if !slot.on_click.is_empty()
            && let Err(err) = validate_command(dir, &slot.on_click, &format!("widgets.{}.onClick", slot.id))
        {
            return Some(invalid_record(dir, manifest, enabled, err));
        }
        if let Some(ds) = &slot.data_source
            && let Err(err) = validate_data_source(dir, ds, &format!("widgets.{}.dataSource", slot.id))
        {
            return Some(invalid_record(dir, manifest, enabled, err));
        }
    }

    let mut qs_ids = HashSet::new();
    for slot in &manifest.slots.qs_tiles {
        if !is_valid_id(&slot.id) {
            let msg = format!("invalid qsTile slot id '{}'", slot.id);
            return Some(invalid_record(dir, manifest, enabled, msg));
        }
        if !qs_ids.insert(slot.id.clone()) {
            let msg = format!("duplicate qsTile slot id '{}'", slot.id);
            return Some(invalid_record(dir, manifest, enabled, msg));
        }
        if let Some(entry) = &slot.entry {
            match resolve_contained_path(dir, entry, true) {
                Ok(p) => {
                    entry_paths.insert(format!("qs:{}", slot.id), p);
                }
                Err(err) => {
                    let msg = format!("qsTiles.{}: {err}", slot.id);
                    return Some(invalid_record(dir, manifest, enabled, msg));
                }
            }
        }
        if let Some(menu_entry) = &slot.menu_entry {
            match resolve_contained_path(dir, menu_entry, true) {
                Ok(p) => {
                    entry_paths.insert(format!("qs_menu:{}", slot.id), p);
                }
                Err(err) => {
                    let msg = format!("qsTiles.{}.menuEntry: {err}", slot.id);
                    return Some(invalid_record(dir, manifest, enabled, msg));
                }
            }
        }
        if let Some(icon) = &slot.icon
            && looks_like_rel_or_abs_path(icon)
        {
            match resolve_contained_path(dir, icon, true) {
                Ok(p) => {
                    entry_paths.insert(format!("qs_icon:{}", slot.id), p);
                }
                Err(err) => {
                    let msg = format!("qsTiles.{}.icon: {err}", slot.id);
                    return Some(invalid_record(dir, manifest, enabled, msg));
                }
            }
        }
        if !slot.on_toggle.is_empty()
            && let Err(err) = validate_command(dir, &slot.on_toggle, &format!("qsTiles.{}.onToggle", slot.id))
        {
            return Some(invalid_record(dir, manifest, enabled, err));
        }
        if let Some(ds) = &slot.data_source
            && let Err(err) = validate_data_source(dir, ds, &format!("qsTiles.{}.dataSource", slot.id))
        {
            return Some(invalid_record(dir, manifest, enabled, err));
        }
    }

    if let Some(settings_path) = &manifest.slots.settings {
        match resolve_contained_path(dir, settings_path, true) {
            Ok(p) => {
                entry_paths.insert("settings".to_string(), p);
            }
            Err(err) => {
                let msg = format!("slots.settings: {err}");
                return Some(invalid_record(dir, manifest, enabled, msg));
            }
        }
    }

    let status = if enabled { "ok" } else { "disabled" };
    Some(PluginRecord {
        id: manifest.id.clone(),
        dir: dir.to_path_buf(),
        status: status.into(),
        error: String::new(),
        enabled,
        manifest: Some(manifest),
        icon_path,
        entry_paths,
    })
}

fn invalid_record(dir: &Path, manifest: PluginManifest, enabled: bool, error: String) -> PluginRecord {
    PluginRecord {
        id: manifest.id.clone(),
        dir: dir.to_path_buf(),
        status: "invalid".into(),
        error,
        enabled,
        manifest: Some(manifest),
        icon_path: None,
        entry_paths: HashMap::new(),
    }
}

/// Validates a plugin directory standalone (used by `expd plugin validate <path>`).
pub fn validate_plugin_dir(path: &Path) -> Result<String, String> {
    if !path.is_dir() {
        return Err(format!("not a directory: {}", path.display()));
    }
    let Some(rec) = load_single_plugin(path, &HashSet::new()) else {
        return Err(format!("missing manifest.json in {}", path.display()));
    };
    if rec.status == "invalid" || rec.status == "incompatible" {
        return Err(format!("invalid ({}): {}", rec.status, rec.error));
    }
    let m = rec.manifest.as_ref().ok_or("missing parsed manifest")?;
    let bars: Vec<&str> = m.slots.bar.iter().map(|s| s.id.as_str()).collect();
    let widgets: Vec<&str> = m.slots.widgets.iter().map(|s| s.id.as_str()).collect();
    let qs_tiles: Vec<&str> = m.slots.qs_tiles.iter().map(|s| s.id.as_str()).collect();
    let ipcs: Vec<&str> = m.ipc.iter().map(|c| c.name.as_str()).collect();
    let mode = m
        .data_source
        .as_ref()
        .map(|d| d.mode.as_str())
        .unwrap_or("none");
    let mut extras = String::new();
    if !qs_tiles.is_empty() {
        extras.push_str(&format!(" qs=[{}]", qs_tiles.join(",")));
    }
    if m.slots.settings.is_some() {
        extras.push_str(" settings=yes");
    }
    Ok(format!(
        "ok: {} v{} (api={}) bar=[{}] widgets=[{}]{extras} ipc=[{}] dataMode={}",
        m.id,
        m.version,
        m.api_version,
        bars.join(","),
        widgets.join(","),
        ipcs.join(","),
        mode
    ))
}

pub fn discover_plugins(cfg: &PluginsConfig) -> Vec<PluginRecord> {
    discover_plugins_in(&plugins_dir(), cfg)
}

pub fn discover_plugins_in(root: &Path, cfg: &PluginsConfig) -> Vec<PluginRecord> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let enabled_set: HashSet<String> = cfg.enabled.iter().cloned().collect();
    let mut records = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Some(rec) = load_single_plugin(&path, &enabled_set) {
            records.push(rec);
        }
    }
    records.sort_by(|a, b| a.id.cmp(&b.id));
    records
}

fn toml_to_json(v: &toml::Value) -> Value {
    match v {
        toml::Value::String(s) => Value::String(s.clone()),
        toml::Value::Integer(i) => Value::Number((*i).into()),
        toml::Value::Float(f) => serde_json::Number::from_f64(*f)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        toml::Value::Boolean(b) => Value::Bool(*b),
        toml::Value::Datetime(d) => Value::String(d.to_string()),
        toml::Value::Array(arr) => Value::Array(arr.iter().map(toml_to_json).collect()),
        toml::Value::Table(map) => {
            let mut out = Map::new();
            for (k, val) in map {
                out.insert(k.clone(), toml_to_json(val));
            }
            Value::Object(out)
        }
    }
}

pub fn json_to_toml(v: &Value) -> Option<toml::Value> {
    match v {
        Value::Null => None,
        Value::Bool(b) => Some(toml::Value::Boolean(*b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(toml::Value::Integer(i))
            } else {
                n.as_f64().map(toml::Value::Float)
            }
        }
        Value::String(s) => Some(toml::Value::String(s.clone())),
        Value::Array(arr) => Some(toml::Value::Array(
            arr.iter().filter_map(json_to_toml).collect(),
        )),
        Value::Object(obj) => {
            let mut tbl = toml::map::Map::new();
            for (k, val) in obj {
                if let Some(tv) = json_to_toml(val) {
                    tbl.insert(k.clone(), tv);
                }
            }
            Some(toml::Value::Table(tbl))
        }
    }
}

pub fn merged_plugin_config(
    manifest: Option<&PluginManifest>,
    cfg: &PluginsConfig,
    plugin_id: &str,
    instance_id: Option<&str>,
) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(m) = manifest {
        for (k, schema) in &m.config_schema {
            if let Some(def) = &schema.default {
                out.insert(k.clone(), def.clone());
            }
        }
    }
    if let Some(global) = cfg.settings.get(plugin_id) {
        for (k, v) in global {
            out.insert(k.clone(), toml_to_json(v));
        }
    }
    if let Some(inst) = instance_id
        && let Some(overrides) = cfg.instances.get(inst)
    {
        for (k, v) in overrides {
            out.insert(k.clone(), toml_to_json(v));
        }
    }
    out
}

pub fn plugins_config_json(cfg: &PluginsConfig) -> Value {
    let mut settings = Map::new();
    for (pid, map) in &cfg.settings {
        let mut inner = Map::new();
        for (k, v) in map {
            inner.insert(k.clone(), toml_to_json(v));
        }
        settings.insert(pid.clone(), Value::Object(inner));
    }
    let mut instances = Map::new();
    for (iid, map) in &cfg.instances {
        let mut inner = Map::new();
        for (k, v) in map {
            inner.insert(k.clone(), toml_to_json(v));
        }
        instances.insert(iid.clone(), Value::Object(inner));
    }
    json!({
        "enabled": cfg.enabled,
        "settings": settings,
        "instances": instances,
    })
}

fn push_plugin_log(inner: &mut PluginInner, plugin_id: &str, line: impl Into<String>) {
    let msg = line.into();
    if msg.trim().is_empty() {
        return;
    }
    let buf = inner.logs.entry(plugin_id.to_string()).or_default();
    if buf.len() >= MAX_PLUGIN_LOGS {
        buf.pop_front();
    }
    buf.push_back(msg);
}

fn config_json_for_inner(
    inner: &PluginInner,
    plugin_id: &str,
    instance_id: Option<&str>,
) -> String {
    let manifest = inner
        .records
        .iter()
        .find(|r| r.id == plugin_id)
        .and_then(|r| r.manifest.as_ref());
    let merged = merged_plugin_config(manifest, &inner.plugins_cfg, plugin_id, instance_id);
    Value::Object(merged).to_string()
}

fn configure_plugin_env(
    cmd: &mut Command,
    plugin_id: &str,
    plugin_dir: &Path,
    instance_id: Option<&str>,
    config_json: Option<&str>,
) {
    cmd.current_dir(plugin_dir)
        .env("EXPD_PLUGIN_ID", plugin_id)
        .env("EXPD_PLUGIN_DIR", plugin_dir)
        .env("EXPD_PLUGIN_CACHE_DIR", plugin_cache_dir(plugin_id))
        .env("EXPD_PLUGIN_DATA_DIR", plugin_data_dir(plugin_id));
    if let Some(inst) = instance_id {
        cmd.env("EXPD_PLUGIN_INSTANCE_ID", inst);
    }
    if let Some(cfg) = config_json {
        cmd.env("EXPD_PLUGIN_CONFIG_JSON", cfg);
    }
}

fn resolve_command_program(plugin_dir: &Path, program: &str) -> Result<String, String> {
    if looks_like_rel_or_abs_path(program) {
        Ok(resolve_contained_path(plugin_dir, program, true)?
            .to_string_lossy()
            .to_string())
    } else {
        Ok(program.to_string())
    }
}

async fn run_one_shot_raw(
    plugin_id: String,
    plugin_dir: PathBuf,
    command: Vec<String>,
    extra_args: Vec<String>,
    timeout_sec: u64,
    instance_id: Option<String>,
    config_json: Option<String>,
) -> Result<String, String> {
    let Some(program) = command.first() else {
        return Err("empty command".into());
    };
    let resolved_prog = resolve_command_program(&plugin_dir, program)?;

    let mut cmd = Command::new(&resolved_prog);
    if command.len() > 1 {
        cmd.args(&command[1..]);
    }
    if !extra_args.is_empty() {
        cmd.args(&extra_args);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    configure_plugin_env(
        &mut cmd,
        &plugin_id,
        &plugin_dir,
        instance_id.as_deref(),
        config_json.as_deref(),
    );

    let timeout = Duration::from_secs(timeout_sec.max(1));
    let output = match tokio::time::timeout(timeout, cmd.output()).await {
        Ok(Ok(out)) => out,
        Ok(Err(err)) => return Err(format!("spawn failed: {err}")),
        Err(_) => return Err(format!("timed out after {}s", timeout.as_secs())),
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let err = if stderr.is_empty() {
            format!("exit status {}", output.status)
        } else {
            truncate_utf8(&stderr, 240).to_string()
        };
        return Err(err);
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

async fn run_one_shot(
    plugin_id: String,
    plugin_dir: PathBuf,
    spec: DataSourceSpec,
    instance_id: Option<String>,
    config_json: Option<String>,
) -> RunnerState {
    match run_one_shot_raw(
        plugin_id,
        plugin_dir,
        spec.command,
        Vec::new(),
        spec.timeout_sec,
        instance_id,
        config_json,
    )
    .await
    {
        Ok(stdout) => match serde_json::from_str::<Value>(&stdout) {
            Ok(val) if val.is_object() => RunnerState {
                data: val,
                error: String::new(),
            },
            Ok(_) => RunnerState {
                data: Value::Null,
                error: "stdout JSON must be an object".into(),
            },
            Err(err) => RunnerState {
                data: Value::Null,
                error: format!("invalid JSON stdout: {err}"),
            },
        },
        Err(error) => RunnerState {
            data: Value::Null,
            error,
        },
    }
}

fn spawn_runner_task(
    rt: &Handle,
    inner: Arc<Mutex<PluginInner>>,
    emit: Arc<dyn Fn(&Value) + Send + Sync>,
    key: RunnerKey,
    dir: PathBuf,
    spec: DataSourceSpec,
    inst: Option<String>,
) -> JoinHandle<()> {
    if spec.mode == "stream" {
        return rt.spawn(async move {
            let mut failures: u32 = 0;
            loop {
                let Some(program) = spec.command.first() else {
                    break;
                };
                let resolved = match resolve_command_program(&dir, program) {
                    Ok(p) => p,
                    Err(e) => {
                        let snap = {
                            let mut g = inner.lock().unwrap_or_else(|x| x.into_inner());
                            g.runner_states.entry(key.clone()).or_default().error = e;
                            build_snapshot(&g)
                        };
                        (emit)(&snap);
                        failures = failures.saturating_add(1);
                        let wait = next_backoff_sec(spec.interval_sec, failures);
                        tokio::time::sleep(Duration::from_secs(wait)).await;
                        continue;
                    }
                };
                let mut cmd = Command::new(&resolved);
                if spec.command.len() > 1 {
                    cmd.args(&spec.command[1..]);
                }
                cmd.stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .kill_on_drop(true);
                let cfg_json = {
                    let g = inner.lock().unwrap_or_else(|x| x.into_inner());
                    config_json_for_inner(&g, &key.plugin_id, inst.as_deref())
                };
                configure_plugin_env(
                    &mut cmd,
                    &key.plugin_id,
                    &dir,
                    inst.as_deref(),
                    Some(&cfg_json),
                );

                match cmd.spawn() {
                    Ok(mut child) => {
                        if let Some(stdout) = child.stdout.take() {
                            let mut lines = BufReader::new(stdout).lines();
                            while let Ok(Some(line)) = lines.next_line().await {
                                let trimmed = line.trim();
                                if trimmed.is_empty() {
                                    continue;
                                }
                                let snap = {
                                    let mut g = inner.lock().unwrap_or_else(|x| x.into_inner());
                                    let entry = g.runner_states.entry(key.clone()).or_default();
                                    match serde_json::from_str::<Value>(trimmed) {
                                        Ok(v) if v.is_object() => {
                                            entry.data = v;
                                            entry.error.clear();
                                            failures = 0;
                                        }
                                        Ok(_) => {
                                            entry.error = "stream JSON line must be an object".into();
                                        }
                                        Err(e) => {
                                            entry.error = format!("invalid stream JSON: {e}");
                                        }
                                    }
                                    build_snapshot(&g)
                                };
                                (emit)(&snap);
                            }
                        }
                        let _ = child.wait().await;
                        failures = failures.saturating_add(1);
                    }
                    Err(e) => {
                        let snap = {
                            let mut g = inner.lock().unwrap_or_else(|x| x.into_inner());
                            g.runner_states.entry(key.clone()).or_default().error =
                                format!("stream spawn failed: {e}");
                            build_snapshot(&g)
                        };
                        (emit)(&snap);
                        failures = failures.saturating_add(1);
                    }
                }
                let wait = next_backoff_sec(spec.interval_sec, failures);
                tokio::time::sleep(Duration::from_secs(wait)).await;
            }
        });
    }

    // Interval one-shot runner with 5s floor and exponential failure backoff (max 300s)
    rt.spawn(async move {
        let mut failures: u32 = 0;
        loop {
            let cfg_json = {
                let g = inner.lock().unwrap_or_else(|e| e.into_inner());
                config_json_for_inner(&g, &key.plugin_id, inst.as_deref())
            };
            let result = run_one_shot(
                key.plugin_id.clone(),
                dir.clone(),
                spec.clone(),
                inst.clone(),
                Some(cfg_json),
            )
            .await;
            let ok = result.error.is_empty();
            let snap = {
                let mut g = inner.lock().unwrap_or_else(|e| e.into_inner());
                if !ok {
                    push_plugin_log(
                        &mut g,
                        &key.plugin_id,
                        format!("[{}] {}", key.slot_key, result.error),
                    );
                }
                let entry = g.runner_states.entry(key.clone()).or_default();
                if ok {
                    entry.data = result.data;
                    entry.error.clear();
                } else {
                    entry.error = result.error;
                }
                build_snapshot(&g)
            };
            (emit)(&snap);

            if ok {
                failures = 0;
            } else {
                failures = failures.saturating_add(1);
                if failures >= MAX_CONSECUTIVE_FAILURES {
                    let snap = {
                        let mut g = inner.lock().unwrap_or_else(|e| e.into_inner());
                        push_plugin_log(
                            &mut g,
                            &key.plugin_id,
                            format!(
                                "[{}] paused after {} consecutive failures (refresh or reload to retry)",
                                key.slot_key, failures
                            ),
                        );
                        let entry = g.runner_states.entry(key.clone()).or_default();
                        if !entry.error.contains("paused") {
                            entry.error = format!("{} (paused — click Refresh to retry)", entry.error);
                        }
                        build_snapshot(&g)
                    };
                    (emit)(&snap);
                    break;
                }
            }
            let delay_sec = next_backoff_sec(spec.interval_sec, failures);
            tokio::time::sleep(Duration::from_secs(delay_sec)).await;
        }
    })
}

fn desired_runners(
    records: &[PluginRecord],
    shell_cfg: &ShellConfig,
) -> HashMap<RunnerKey, (PathBuf, DataSourceSpec, Option<String>)> {
    let mut out = HashMap::new();
    if !shell_cfg.features.plugins {
        return out;
    }
    let by_id: HashMap<&str, &PluginRecord> = records
        .iter()
        .filter(|r| r.status == "ok")
        .map(|r| (r.id.as_str(), r))
        .collect();

    let mut register = |pid: &str, kind: &str, sid: &str, inst: Option<String>| {
        let Some(rec) = by_id.get(pid) else { return };
        let Some(manifest) = &rec.manifest else { return };
        let (slot_ds, has_slot) = if kind == "bar" {
            let found = manifest.slots.bar.iter().find(|s| s.id == sid);
            (found.and_then(|s| s.data_source.as_ref()), found.is_some())
        } else if kind == "qs" {
            let found = manifest.slots.qs_tiles.iter().find(|s| s.id == sid);
            (found.and_then(|s| s.data_source.as_ref()), found.is_some())
        } else {
            let found = manifest.slots.widgets.iter().find(|s| s.id == sid);
            (found.and_then(|s| s.data_source.as_ref()), found.is_some())
        };
        if !has_slot {
            return;
        }
        let (slot_key, ds) = if let Some(ds) = slot_ds {
            if kind == "widget" {
                match &inst {
                    Some(uid) if !uid.is_empty() => (format!("widget:{sid}:{uid}"), ds),
                    _ => (format!("widget:{sid}"), ds),
                }
            } else {
                (format!("{kind}:{sid}"), ds)
            }
        } else if let Some(ds) = &manifest.data_source {
            ("shared".to_string(), ds)
        } else {
            return;
        };
        let key = RunnerKey {
            plugin_id: pid.to_string(),
            slot_key,
        };
        out.entry(key)
            .or_insert_with(|| (rec.dir.clone(), ds.clone(), inst));
    };

    for item in shell_cfg
        .bar
        .top_bar_left
        .iter()
        .chain(shell_cfg.bar.top_bar_center.iter())
        .chain(shell_cfg.bar.top_bar_right.iter())
    {
        if let Some((pid, sid)) = parse_slot_ref(item) {
            register(pid, "bar", sid, Some(item.clone()));
        }
    }

    for item in &shell_cfg.bar.qs_tiles {
        if let Some((pid, sid)) = parse_slot_ref(item) {
            register(pid, "qs", sid, Some(item.clone()));
        }
    }

    if shell_cfg.desktop.widgets_visible {
        for w in &shell_cfg.desktop.widgets {
            if let Some((pid, sid)) = parse_slot_ref(&w.widget_type) {
                register(pid, "widget", sid, Some(w.uid.clone()));
            }
        }
    }

    out
}

fn build_snapshot(inner: &PluginInner) -> Value {
    if !inner.master_enabled {
        return json!({
            "masterEnabled": false,
            "reloadSeq": inner.reload_seq,
            "items": {},
        });
    }
    let mut plugins_map = Map::new();
    for rec in &inner.records {
        let mut bar_slots = Vec::new();
        let mut widget_slots = Vec::new();
        let mut ipc_list = Vec::new();
        let mut shared_data = Value::Object(Map::new());
        let mut shared_error = String::new();

        let shared_key = RunnerKey {
            plugin_id: rec.id.clone(),
            slot_key: "shared".into(),
        };
        if let Some(st) = inner.runner_states.get(&shared_key) {
            if st.data.is_object() {
                shared_data = st.data.clone();
            }
            shared_error = st.error.clone();
        }

        if let Some(m) = &rec.manifest {
            for s in &m.slots.bar {
                let skey = format!("bar:{}", s.id);
                let pkey = format!("popup:{}", s.id);
                let entry_url = rec
                    .entry_paths
                    .get(&skey)
                    .map(|p| format!("file://{}", p.to_string_lossy()))
                    .unwrap_or_default();
                let popup_url = rec
                    .entry_paths
                    .get(&pkey)
                    .map(|p| format!("file://{}", p.to_string_lossy()))
                    .unwrap_or_default();
                let rkey = RunnerKey {
                    plugin_id: rec.id.clone(),
                    slot_key: if s.data_source.is_some() {
                        skey
                    } else {
                        "shared".into()
                    },
                };
                let (data, error) = inner
                    .runner_states
                    .get(&rkey)
                    .map(|st| {
                        (
                            if st.data.is_object() {
                                st.data.clone()
                            } else {
                                Value::Object(Map::new())
                            },
                            st.error.clone(),
                        )
                    })
                    .unwrap_or_else(|| (Value::Object(Map::new()), String::new()));

                bar_slots.push(json!({
                    "id": s.id,
                    "name": if s.name.is_empty() { &s.id } else { &s.name },
                    "entryUrl": entry_url,
                    "popupUrl": popup_url,
                    "template": s.template,
                    "defaultSection": s.default_section,
                    "onClick": s.on_click,
                    "onRightClick": s.on_right_click,
                    "onMiddleClick": s.on_middle_click,
                    "onScrollUp": s.on_scroll_up,
                    "onScrollDown": s.on_scroll_down,
                    "data": data,
                    "error": error,
                }));
            }

            for s in &m.slots.widgets {
                let skey = format!("widget:{}", s.id);
                let skey_prefix = format!("widget:{}:", s.id);
                let entry_url = rec
                    .entry_paths
                    .get(&skey)
                    .map(|p| format!("file://{}", p.to_string_lossy()))
                    .unwrap_or_default();

                let mut instance_data = Map::new();
                let mut instance_errors = Map::new();
                let mut fallback_data = Value::Object(Map::new());
                let mut fallback_error = String::new();

                if s.data_source.is_some() {
                    for (rk, st) in &inner.runner_states {
                        if rk.plugin_id != rec.id {
                            continue;
                        }
                        if let Some(uid) = rk.slot_key.strip_prefix(&skey_prefix) {
                            let d = if st.data.is_object() {
                                st.data.clone()
                            } else {
                                Value::Object(Map::new())
                            };
                            if fallback_data.as_object().is_none_or(|o| o.is_empty()) && !d.as_object().is_none_or(|o| o.is_empty()) {
                                fallback_data = d.clone();
                            }
                            if fallback_error.is_empty() && !st.error.is_empty() {
                                fallback_error = st.error.clone();
                            }
                            instance_data.insert(uid.to_string(), d);
                            if !st.error.is_empty() {
                                instance_errors.insert(uid.to_string(), Value::String(st.error.clone()));
                            }
                        } else if rk.slot_key == skey {
                            if st.data.is_object() {
                                fallback_data = st.data.clone();
                            }
                            fallback_error = st.error.clone();
                        }
                    }
                } else {
                    fallback_data = shared_data.clone();
                    fallback_error = shared_error.clone();
                }

                widget_slots.push(json!({
                    "id": s.id,
                    "name": if s.name.is_empty() { &s.id } else { &s.name },
                    "entryUrl": entry_url,
                    "template": s.template,
                    "width": s.width.clamp(80, 1200),
                    "height": s.height.clamp(60, 900),
                    "onClick": s.on_click,
                    "data": fallback_data,
                    "error": fallback_error,
                    "instanceData": instance_data,
                    "instanceErrors": instance_errors,
                }));
            }

            for c in &m.ipc {
                ipc_list.push(json!({
                    "name": c.name,
                    "description": c.description,
                    "hasCommand": !c.command.is_empty(),
                }));
            }
        }

        let icon_spec = rec
            .icon_path
            .as_ref()
            .map(|p| format!("file://{}", p.to_string_lossy()))
            .or_else(|| {
                rec.manifest
                    .as_ref()
                    .and_then(|m| m.icon.clone())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_default();

        let icon_tint = rec
            .manifest
            .as_ref()
            .and_then(|m| m.icon_tint)
            .unwrap_or(true);

        let (name, version, description, author, api_version, plugin_api_minver, requires_bins, capabilities, config_schema) =
            if let Some(m) = &rec.manifest {
                (
                    m.name.clone(),
                    m.version.clone(),
                    m.description.clone(),
                    m.author.clone(),
                    m.api_version,
                    m.plugin_api_minver.unwrap_or(m.api_version),
                    m.requires_bins.clone(),
                    m.capabilities.clone(),
                    serde_json::to_value(&m.config_schema).unwrap_or_else(|_| json!({})),
                )
            } else {
                (
                    rec.id.clone(),
                    String::new(),
                    String::new(),
                    String::new(),
                    0,
                    0,
                    Vec::new(),
                    Vec::new(),
                    json!({}),
                )
            };

        let settings_url = rec
            .entry_paths
            .get("settings")
            .map(|p| format!("file://{}", p.to_string_lossy()))
            .unwrap_or_default();

        let p_seq = inner.plugin_reload_seqs.get(&rec.id).copied().unwrap_or(0);
        let logs: Vec<String> = inner
            .logs
            .get(&rec.id)
            .map(|q| q.iter().cloned().collect())
            .unwrap_or_default();
        let storage = read_plugin_storage(&rec.id);
        let qs_tiles: Vec<Value> = rec
            .manifest
            .as_ref()
            .map(|m| {
                m.slots
                    .qs_tiles
                    .iter()
                    .map(|t| {
                        let entry_url = rec
                            .entry_paths
                            .get(&format!("qs:{}", t.id))
                            .map(|p| format!("file://{}", p.to_string_lossy()))
                            .unwrap_or_default();
                        let menu_entry_url = rec
                            .entry_paths
                            .get(&format!("qs_menu:{}", t.id))
                            .map(|p| format!("file://{}", p.to_string_lossy()))
                            .unwrap_or_default();
                        let icon_url = rec
                            .entry_paths
                            .get(&format!("qs_icon:{}", t.id))
                            .map(|p| format!("file://{}", p.to_string_lossy()))
                            .or_else(|| t.icon.clone().filter(|s| !s.is_empty()))
                            .unwrap_or_else(|| icon_spec.clone());
                        let rkey = RunnerKey {
                            plugin_id: rec.id.clone(),
                            slot_key: if t.data_source.is_some() {
                                format!("qs:{}", t.id)
                            } else {
                                "shared".into()
                            },
                        };
                        let (tile_data, tile_error) = inner
                            .runner_states
                            .get(&rkey)
                            .map(|st| {
                                (
                                    if st.data.is_object() {
                                        st.data.clone()
                                    } else {
                                        Value::Object(Map::new())
                                    },
                                    st.error.clone(),
                                )
                            })
                            .unwrap_or_else(|| (Value::Object(Map::new()), String::new()));
                        json!({
                            "id": t.id,
                            "name": if t.name.is_empty() { &t.id } else { &t.name },
                            "style": t.style,
                            "icon": icon_url,
                            "entryUrl": entry_url,
                            "menuEntryUrl": menu_entry_url,
                            "onToggle": t.on_toggle,
                            "data": tile_data,
                            "error": tile_error,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let launcher_slots: Vec<Value> = rec
            .manifest
            .as_ref()
            .map(|m| {
                m.slots
                    .launcher
                    .iter()
                    .map(|l| {
                        json!({
                            "id": l.id,
                            "name": if l.name.is_empty() { &l.id } else { &l.name },
                            "prefix": l.prefix,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        plugins_map.insert(
            rec.id.clone(),
            json!({
                "id": rec.id,
                "name": name,
                "version": version,
                "description": description,
                "author": author,
                "icon": icon_spec,
                "iconTint": icon_tint,
                "apiVersion": api_version,
                "pluginApiMinver": plugin_api_minver,
                "status": rec.status,
                "error": rec.error,
                "enabled": rec.enabled,
                "reloadSeq": p_seq,
                "dir": rec.dir.to_string_lossy(),
                "cacheDir": plugin_cache_dir(&rec.id).to_string_lossy(),
                "dataDir": plugin_data_dir(&rec.id).to_string_lossy(),
                "requiresBins": requires_bins,
                "capabilities": capabilities,
                "settingsUrl": settings_url,
                "configSchema": config_schema,
                "ipc": ipc_list,
                "data": shared_data,
                "dataError": shared_error,
                "logs": logs,
                "storage": storage,
                "barSlots": bar_slots,
                "widgetSlots": widget_slots,
                "qsTiles": qs_tiles,
                "launcherSlots": launcher_slots,
            }),
        );
    }

    json!({
        "masterEnabled": true,
        "reloadSeq": inner.reload_seq,
        "items": plugins_map,
    })
}

impl PluginManager {
    pub fn spawn(
        rt: &Handle,
        initial_cfg: &ShellConfig,
        emit: impl Fn(&Value) + Send + Sync + 'static,
    ) -> Arc<Self> {
        let records = if initial_cfg.features.plugins {
            discover_plugins(&initial_cfg.plugins)
        } else {
            Vec::new()
        };
        let mgr = Arc::new(Self {
            rt: rt.clone(),
            emit: Arc::new(emit),
            inner: Arc::new(Mutex::new(PluginInner {
                records,
                runner_states: HashMap::new(),
                runners: HashMap::new(),
                plugins_cfg: initial_cfg.plugins.clone(),
                logs: HashMap::new(),
                plugin_reload_seqs: HashMap::new(),
                reload_seq: 0,
                master_enabled: initial_cfg.features.plugins,
            })),
        });
        if initial_cfg.features.plugins {
            mgr.sync_runners(initial_cfg);
        }
        mgr
    }

    pub fn set_master_enabled(&self, on: bool, shell_cfg: &ShellConfig) -> Value {
        let changed = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.master_enabled == on {
                false
            } else {
                guard.master_enabled = on;
                if !on {
                    for (_, runner) in guard.runners.drain() {
                        runner.task.abort();
                    }
                    guard.runner_states.clear();
                } else {
                    guard.records = discover_plugins(&shell_cfg.plugins);
                    guard.plugins_cfg = shell_cfg.plugins.clone();
                }
                true
            }
        };
        if changed && on {
            self.sync_runners(shell_cfg);
        }
        let snap = self.snapshot();
        (self.emit)(&snap);
        snap
    }

    pub fn snapshot(&self) -> Value {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        build_snapshot(&guard)
    }

    pub fn reload(&self, shell_cfg: &ShellConfig) -> Value {
        let records = discover_plugins(&shell_cfg.plugins);
        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.reload_seq = guard.reload_seq.wrapping_add(1);
            for rec in &records {
                let entry = guard.plugin_reload_seqs.entry(rec.id.clone()).or_insert(0);
                *entry = entry.wrapping_add(1);
            }
            guard.records = records;
            for (_, runner) in guard.runners.drain() {
                runner.task.abort();
            }
        }
        self.sync_runners(shell_cfg);
        self.snapshot()
    }

    /// Selective single-plugin reload: re-reads only `plugin_id`'s manifest and restarts its runners.
    pub fn reload_one(&self, plugin_id: &str, shell_cfg: &ShellConfig) -> Result<Value, String> {
        if !is_valid_id(plugin_id) {
            return Err(format!("invalid plugin id '{plugin_id}'"));
        }
        let dir = plugins_dir().join(plugin_id);
        let enabled_set: HashSet<String> = shell_cfg.plugins.enabled.iter().cloned().collect();
        let next_rec = load_single_plugin(&dir, &enabled_set);

        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.records.retain(|r| r.id != plugin_id);
            if let Some(rec) = next_rec {
                guard.records.push(rec);
                guard.records.sort_by(|a, b| a.id.cmp(&b.id));
            }
            let seq = guard
                .plugin_reload_seqs
                .entry(plugin_id.to_string())
                .or_insert(0);
            *seq = seq.wrapping_add(1);

            let stale: Vec<RunnerKey> = guard
                .runners
                .keys()
                .filter(|k| k.plugin_id == plugin_id)
                .cloned()
                .collect();
            for k in stale {
                if let Some(r) = guard.runners.remove(&k) {
                    r.task.abort();
                }
            }
        }
        self.sync_runners(shell_cfg);
        Ok(self.snapshot())
    }

    pub fn sync_runners(&self, shell_cfg: &ShellConfig) {
        let desired = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.plugins_cfg = shell_cfg.plugins.clone();
            desired_runners(&guard.records, shell_cfg)
        };

        let snap = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());

            let stale: Vec<RunnerKey> = guard
                .runners
                .iter()
                .filter(|(k, r)| match desired.get(*k) {
                    Some((dir, spec, _)) => &r.plugin_dir != dir || &r.spec != spec,
                    None => true,
                })
                .map(|(k, _)| k.clone())
                .collect();
            for k in stale {
                if let Some(r) = guard.runners.remove(&k) {
                    r.task.abort();
                }
            }

            let mut to_spawn = Vec::new();
            for (key, (dir, spec, inst)) in desired {
                if !guard.runners.contains_key(&key) {
                    to_spawn.push((key, dir, spec, inst));
                }
            }

            for (key, dir, spec, inst) in to_spawn {
                let task = spawn_runner_task(
                    &self.rt,
                    Arc::clone(&self.inner),
                    Arc::clone(&self.emit),
                    key.clone(),
                    dir.clone(),
                    spec.clone(),
                    inst.clone(),
                );
                guard.runners.insert(
                    key,
                    ActiveRunner {
                        spec,
                        plugin_dir: dir,
                        instance_id: inst,
                        task,
                    },
                );
            }

            build_snapshot(&guard)
        };
        (self.emit)(&snap);
    }

    /// Updates cached plugin config and refreshes/restarts active runners for `plugin_id`.
    pub fn on_config_changed(&self, plugin_id: &str, shell_cfg: &ShellConfig) {
        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.plugins_cfg = shell_cfg.plugins.clone();
            // Restart stream runners for this plugin so they pick up the new EXPD_PLUGIN_CONFIG_JSON.
            let stream_keys: Vec<RunnerKey> = guard
                .runners
                .iter()
                .filter(|(k, r)| k.plugin_id == plugin_id && r.spec.mode == "stream")
                .map(|(k, _)| k.clone())
                .collect();
            for k in stream_keys {
                if let Some(r) = guard.runners.remove(&k) {
                    r.task.abort();
                }
            }
        }
        self.sync_runners(shell_cfg);
        let _ = self.refresh(plugin_id, None);
    }

    pub fn logs_for_plugin(&self, plugin_id: &str) -> Vec<String> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .logs
            .get(plugin_id)
            .map(|q| q.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Starts a debounced inotify watcher on `~/.config/expd/plugins/` that auto-reloads plugins on file changes.
    pub fn start_hot_reload_watcher(
        self: &Arc<Self>,
        cfg: Arc<Mutex<ShellConfig>>,
        on_reloaded: impl Fn(&Value) + Send + Sync + 'static,
    ) {
        use notify::{Config as NotifyConfig, RecursiveMode, Watcher};
        use std::time::Instant;
        let dir = plugins_dir();
        let _ = std::fs::create_dir_all(&dir);
        let pm = Arc::clone(self);
        let on_reloaded = Arc::new(on_reloaded);
        let rt = self.rt.clone();

        std::thread::Builder::new()
            .name("expd-plugin-watch".into())
            .spawn(move || {
                let (tx, rx) = std::sync::mpsc::channel::<notify::Result<notify::Event>>();
                let Ok(mut watcher) = notify::RecommendedWatcher::new(tx, NotifyConfig::default()) else {
                    return;
                };
                if watcher.watch(&dir, RecursiveMode::Recursive).is_err() {
                    return;
                }
                while let Ok(res) = rx.recv() {
                    let Ok(ev) = res else {
                        continue;
                    };
                    if !is_plugin_content_event(&ev) {
                        continue;
                    }
                    // Debounce bursty editor writes (350ms), ignoring open/read/metadata noise.
                    let start = Instant::now();
                    let max_deadline = start + Duration::from_secs(2);
                    let mut deadline = (start + Duration::from_millis(350)).min(max_deadline);
                    loop {
                        let now = Instant::now();
                        if now >= deadline {
                            break;
                        }
                        match rx.recv_timeout(deadline - now) {
                            Ok(Ok(next_ev)) => {
                                if is_plugin_content_event(&next_ev) {
                                    deadline =
                                        (Instant::now() + Duration::from_millis(350)).min(max_deadline);
                                }
                            }
                            Ok(Err(_)) => {}
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    let snap_cfg = cfg.lock().ok().map(|c| c.clone());
                    if let Some(c) = snap_cfg
                        && c.features.plugins
                    {
                        let pm_c = Arc::clone(&pm);
                        let cb = Arc::clone(&on_reloaded);
                        rt.spawn(async move {
                            let snap = pm_c.reload(&c);
                            (cb)(&snap);
                        });
                    }
                }
            })
            .ok();
    }

    pub fn refresh(&self, plugin_id: &str, slot_id: Option<&str>) -> Result<(), String> {
        let targets: Vec<(RunnerKey, PathBuf, DataSourceSpec, Option<String>, String)> = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(rec) = guard.records.iter().find(|r| r.id == plugin_id) else {
                return Err(format!("plugin not found: {plugin_id}"));
            };
            if rec.status != "ok" {
                return Err(format!("plugin '{plugin_id}' is {}", rec.status));
            }
            guard
                .runners
                .iter()
                .filter(|(k, _)| {
                    if k.plugin_id != plugin_id {
                        return false;
                    }
                    match slot_id {
                        None => true,
                        Some(sid) => {
                            k.slot_key == "shared"
                                || k.slot_key == format!("bar:{sid}")
                                || k.slot_key == format!("qs:{sid}")
                                || k.slot_key == format!("widget:{sid}")
                                || k.slot_key.starts_with(&format!("widget:{sid}:"))
                        }
                    }
                })
                .map(|(k, r)| {
                    let cfg_json = config_json_for_inner(&guard, &k.plugin_id, r.instance_id.as_deref());
                    (
                        k.clone(),
                        r.plugin_dir.clone(),
                        r.spec.clone(),
                        r.instance_id.clone(),
                        cfg_json,
                    )
                })
                .collect()
        };

        if targets.is_empty() {
            return Err(format!("no active dataSource for plugin '{plugin_id}'"));
        }

        for (key, dir, spec, inst, cfg_json) in targets {
            let inner_c = Arc::clone(&self.inner);
            let emit_c = Arc::clone(&self.emit);
            self.rt.spawn(async move {
                let result = run_one_shot(key.plugin_id.clone(), dir, spec, inst, Some(cfg_json)).await;
                let snap = {
                    let mut g = inner_c.lock().unwrap_or_else(|e| e.into_inner());
                    if !result.error.is_empty() {
                        push_plugin_log(&mut g, &key.plugin_id, format!("[{}] {}", key.slot_key, result.error));
                    }
                    let entry = g.runner_states.entry(key).or_default();
                    if result.error.is_empty() {
                        entry.data = result.data;
                        entry.error.clear();
                    } else {
                        entry.error = result.error;
                    }
                    build_snapshot(&g)
                };
                (emit_c)(&snap);
            });
        }
        Ok(())
    }

    pub async fn call_ipc(
        &self,
        plugin_id: &str,
        cmd_name: &str,
        args: Vec<String>,
    ) -> Result<IpcOutcome, String> {
        let (dir, cmd_spec) = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(rec) = guard.records.iter().find(|r| r.id == plugin_id) else {
                return Err(format!("plugin not found: {plugin_id}"));
            };
            if rec.status != "ok" {
                return Err(format!("plugin '{plugin_id}' is {}", rec.status));
            }
            let Some(m) = &rec.manifest else {
                return Err(format!("plugin '{plugin_id}' has no manifest"));
            };
            let Some(spec) = m.ipc.iter().find(|c| c.name == cmd_name).cloned() else {
                return Err(format!("undeclared ipc command '{cmd_name}' on plugin '{plugin_id}'"));
            };
            (rec.dir.clone(), spec)
        };

        if cmd_spec.command.is_empty() {
            return Ok(IpcOutcome::EmitQml);
        }

        let cfg_json = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            config_json_for_inner(&guard, plugin_id, None)
        };
        let out = run_one_shot_raw(
            plugin_id.to_string(),
            dir,
            cmd_spec.command,
            args,
            cmd_spec.timeout_sec,
            None,
            Some(cfg_json),
        )
        .await?;
        Ok(IpcOutcome::Reply(truncate_utf8(&out, MAX_IPC_REPLY_BYTES).to_string()))
    }

    /// Runs an argv array scoped to an optional plugin (expands relative program path + sets EXPD_PLUGIN_* env).
    /// When `on_done` is provided, awaits completion off-thread and invokes it with `(ok, exit_code, stdout, stderr)`.
    pub fn run_for_plugin(
        &self,
        plugin_id: Option<&str>,
        instance_id: Option<&str>,
        args: &[String],
        on_done: Option<Box<dyn FnOnce(bool, i32, String, String) + Send>>,
    ) {
        let Some(prog) = args.first() else {
            if let Some(cb) = on_done {
                cb(false, -1, String::new(), "empty command".into());
            }
            return;
        };
        if prog.trim().is_empty() {
            if let Some(cb) = on_done {
                cb(false, -1, String::new(), "empty command".into());
            }
            return;
        }
        let (dir, cfg_json) = plugin_id
            .map(|pid| {
                let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                let d = guard
                    .records
                    .iter()
                    .find(|r| r.id == pid && r.status == "ok")
                    .map(|r| r.dir.clone());
                let cj = config_json_for_inner(&guard, pid, instance_id);
                (d, Some(cj))
            })
            .unwrap_or((None, None));
        let resolved_prog = if let Some(d) = &dir {
            match resolve_command_program(d, prog) {
                Ok(p) => p,
                Err(e) => {
                    if let Some(cb) = on_done {
                        cb(false, -1, String::new(), e);
                    }
                    return;
                }
            }
        } else {
            prog.clone()
        };

        let rest_args: Vec<String> = args[1..].to_vec();
        let pid_owned = plugin_id.map(str::to_string);
        let inst_owned = instance_id.map(str::to_string);
        let inner_c = Arc::clone(&self.inner);

        self.rt.spawn(async move {
            let mut cmd = Command::new(&resolved_prog);
            cmd.args(&rest_args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true);
            if let (Some(pid), Some(d)) = (&pid_owned, &dir) {
                configure_plugin_env(&mut cmd, pid, d, inst_owned.as_deref(), cfg_json.as_deref());
            }
            let (ok, code, stdout, stderr) = match cmd.output().await {
                Ok(out) => (
                    out.status.success(),
                    out.status.code().unwrap_or(-1),
                    truncate_utf8(String::from_utf8_lossy(&out.stdout).trim(), 8000).to_string(),
                    truncate_utf8(String::from_utf8_lossy(&out.stderr).trim(), 2000).to_string(),
                ),
                Err(e) => (false, -1, String::new(), format!("spawn failed: {e}")),
            };
            if !ok && let Some(pid) = &pid_owned {
                let mut g = inner_c.lock().unwrap_or_else(|e| e.into_inner());
                let msg = if stderr.is_empty() {
                    format!("[run] exit code {code}")
                } else {
                    format!("[run] {stderr}")
                };
                push_plugin_log(&mut g, pid, msg);
            }
            if let Some(cb) = on_done {
                cb(ok, code, stdout, stderr);
            }
        });
    }

    pub fn format_list(&self) -> String {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.records.is_empty() {
            return "no plugins found".to_string();
        }
        let mut lines = Vec::new();
        for rec in &guard.records {
            let ver = rec
                .manifest
                .as_ref()
                .map(|m| m.version.as_str())
                .unwrap_or("-");
            let (bars, widgets, ipcs) = if let Some(m) = &rec.manifest {
                (
                    m.slots.bar.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(","),
                    m.slots.widgets.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(","),
                    m.ipc.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(","),
                )
            } else {
                (String::new(), String::new(), String::new())
            };
            let mut line = format!(
                "{} v{} [{}] bar=[{}] widgets=[{}] ipc=[{}]",
                rec.id, ver, rec.status, bars, widgets, ipcs
            );
            if !rec.error.is_empty() {
                line.push_str(&format!(" err=\"{}\"", rec.error));
            }
            lines.push(line);
        }
        lines.join("\n")
    }
}

/// Run a detached argv array without implicit shell interpolation.
pub fn run_detached_argv(args: &[String]) {
    let Some(prog) = args.first() else { return };
    if prog.trim().is_empty() {
        return;
    }
    let _ = std::process::Command::new(prog)
        .args(&args[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn is_plugin_content_event(ev: &notify::Event) -> bool {
    use notify::event::{AccessKind, AccessMode, EventKind, ModifyKind};
    let kind_ok = matches!(
        ev.kind,
        EventKind::Create(_)
            | EventKind::Remove(_)
            | EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Name(_) | ModifyKind::Any)
            | EventKind::Access(AccessKind::Close(AccessMode::Write))
    );
    if !kind_ok {
        return false;
    }
    if ev.paths.is_empty() {
        return true;
    }
    ev.paths.iter().any(|p| {
        let ignored_dir = p.components().any(|c| {
            let s = c.as_os_str();
            s == ".git" || s == "__pycache__"
        });
        if ignored_dir {
            return false;
        }
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        !(name.ends_with(".pyc") || name.ends_with('~') || name.ends_with(".swp"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ids_and_slot_refs() {
        assert!(is_valid_id("weather"));
        assert!(is_valid_id("my-plugin_2"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id("Weather"));
        assert!(!is_valid_id("../bad"));
        assert_eq!(parse_slot_ref("plugin:weather:current"), Some(("weather", "current")));
        assert_eq!(parse_slot_ref("plugin:weather:a:b"), None);
        assert_eq!(parse_slot_ref("clock"), None);
    }

    #[test]
    fn backoff_floors_and_caps() {
        assert_eq!(next_backoff_sec(1, 0), MIN_INTERVAL_SEC);
        assert_eq!(next_backoff_sec(10, 0), 10);
        assert_eq!(next_backoff_sec(10, 1), 20);
        assert_eq!(next_backoff_sec(10, 2), 40);
        assert_eq!(next_backoff_sec(60, 10), MAX_BACKOFF_SEC);
    }

    #[test]
    fn rejects_parent_dir_escape() {
        let dir = std::env::temp_dir().join(format!("expd-plugin-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ok_file = dir.join("item.qml");
        std::fs::write(&ok_file, "import QtQuick\nItem {}").unwrap();

        assert!(resolve_contained_path(&dir, "item.qml", true).is_ok());
        assert!(resolve_contained_path(&dir, "../etc/passwd", false).is_err());
        assert!(resolve_contained_path(&dir, "/etc/passwd", false).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validates_v11_manifest_fields() {
        let root = std::env::temp_dir().join(format!("expd-plugin-v11-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let p = root.join("weather");
        std::fs::create_dir_all(p.join("bar")).unwrap();
        std::fs::write(p.join("bar/Pill.qml"), "import QtQuick\nItem {}").unwrap();
        std::fs::write(p.join("bar/Popup.qml"), "import QtQuick\nItem {}").unwrap();
        std::fs::write(p.join("icon.svg"), "<svg/>").unwrap();
        std::fs::write(
            p.join("manifest.json"),
            r#"{
                "id": "weather",
                "name": "Weather",
                "version": "1.1.0",
                "icon": "icon.svg",
                "apiVersion": 1,
                "slots": {
                    "bar": [{
                        "id": "current",
                        "entry": "bar/Pill.qml",
                        "popupEntry": "bar/Popup.qml",
                        "onClick": ["echo", "hi"]
                    }]
                },
                "ipc": [
                    { "name": "refresh", "description": "Refresh" },
                    { "name": "ping", "command": ["echo", "pong"] }
                ]
            }"#,
        )
        .unwrap();

        let out = validate_plugin_dir(&p).expect("should validate cleanly");
        assert!(out.contains("bar=[current]"));
        assert!(out.contains("ipc=[refresh,ping]"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn merges_schema_global_and_instance_config() {
        let manifest: PluginManifest = serde_json::from_str(
            r#"{
                "id": "weather",
                "name": "Weather",
                "version": "0.1.0",
                "apiVersion": 1,
                "slots": { "bar": [{ "id": "current" }] },
                "configSchema": {
                    "unit": { "type": "enum", "values": ["C", "F"], "default": "C" },
                    "city": { "type": "string", "default": "Home" }
                }
            }"#,
        )
        .unwrap();
        let mut cfg = PluginsConfig::default();
        cfg.settings.insert(
            "weather".into(),
            HashMap::from([("city".into(), toml::Value::String("Monterrey".into()))]),
        );
        cfg.instances.insert(
            "w-tokyo".into(),
            HashMap::from([("city".into(), toml::Value::String("Tokyo".into()))]),
        );
        let merged = merged_plugin_config(Some(&manifest), &cfg, "weather", Some("w-tokyo"));
        assert_eq!(merged.get("unit").and_then(Value::as_str), Some("C"));
        assert_eq!(merged.get("city").and_then(Value::as_str), Some("Tokyo"));
    }

    #[test]
    fn discovers_multi_slot_and_rejects_bad_api_version() {
        let root = std::env::temp_dir().join(format!("expd-plugin-disc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let good = root.join("weather");
        let bad = root.join("old");
        std::fs::create_dir_all(good.join("bar")).unwrap();
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(good.join("bar/Current.qml"), "import QtQuick\nItem {}").unwrap();
        std::fs::write(
            good.join("manifest.json"),
            r#"{
                "id": "weather",
                "name": "Weather",
                "version": "0.1.0",
                "apiVersion": 1,
                "slots": {
                    "bar": [
                        { "id": "current", "entry": "bar/Current.qml" },
                        { "id": "alerts", "template": "pill" }
                    ],
                    "widgets": [
                        { "id": "compact", "width": 240, "height": 120 },
                        { "id": "forecast", "width": 280, "height": 200 }
                    ]
                }
            }"#,
        )
        .unwrap();
        std::fs::write(
            bad.join("manifest.json"),
            r#"{
                "id": "old",
                "name": "Old",
                "version": "0.1.0",
                "apiVersion": 99,
                "slots": { "bar": [{ "id": "x" }] }
            }"#,
        )
        .unwrap();

        let mut cfg = PluginsConfig::default();
        cfg.enabled.push("weather".into());
        let recs = discover_plugins_in(&root, &cfg);
        assert_eq!(recs.len(), 2);
        let w = recs.iter().find(|r| r.id == "weather").unwrap();
        assert_eq!(w.status, "ok");
        assert_eq!(w.manifest.as_ref().unwrap().slots.bar.len(), 2);
        assert_eq!(w.manifest.as_ref().unwrap().slots.widgets.len(), 2);
        let o = recs.iter().find(|r| r.id == "old").unwrap();
        assert_eq!(o.status, "incompatible");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn schedules_qs_tile_data_source_runners_and_exposes_per_tile_data() {
        let root = std::env::temp_dir().join(format!("expd-plugin-qs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let p = root.join("micdsp");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("Settings.qml"), "import QtQuick\nItem {}").unwrap();
        std::fs::write(p.join("QsMenu.qml"), "import QtQuick\nItem {}").unwrap();
        std::fs::write(
            p.join("manifest.json"),
            r#"{
                "id": "micdsp",
                "name": "Mic DSP",
                "version": "1.0.0",
                "apiVersion": 1,
                "dataSource": { "mode": "oneshot", "intervalSec": 10, "command": ["echo", "{\"shared\":true}"] },
                "slots": {
                    "settings": "Settings.qml",
                    "qsTiles": [
                        {
                            "id": "dsp",
                            "name": "Mic DSP",
                            "style": "menu",
                            "menuEntry": "QsMenu.qml",
                            "dataSource": { "mode": "oneshot", "intervalSec": 5, "command": ["echo", "{\"active\":true}"] }
                        },
                        {
                            "id": "bypass",
                            "name": "Bypass",
                            "style": "toggle"
                        }
                    ]
                }
            }"#,
        )
        .unwrap();

        let validation = validate_plugin_dir(&p).expect("manifest should validate");
        assert!(validation.contains("qs=[dsp,bypass]"));
        assert!(validation.contains("settings=yes"));

        let mut pcfg = PluginsConfig::default();
        pcfg.enabled.push("micdsp".into());
        let recs = discover_plugins_in(&root, &pcfg);
        let mut scfg = ShellConfig::default();
        scfg.bar.qs_tiles.push("plugin:micdsp:dsp".into());
        scfg.bar.qs_tiles.push("plugin:micdsp:bypass".into());

        let runners = desired_runners(&recs, &scfg);
        assert!(runners.contains_key(&RunnerKey {
            plugin_id: "micdsp".into(),
            slot_key: "qs:dsp".into(),
        }));
        assert!(runners.contains_key(&RunnerKey {
            plugin_id: "micdsp".into(),
            slot_key: "shared".into(),
        }));

        let mut inner = PluginInner {
            records: recs,
            runner_states: HashMap::new(),
            runners: HashMap::new(),
            plugins_cfg: pcfg,
            logs: HashMap::new(),
            plugin_reload_seqs: HashMap::new(),
            reload_seq: 0,
            master_enabled: true,
        };
        inner.runner_states.insert(
            RunnerKey {
                plugin_id: "micdsp".into(),
                slot_key: "qs:dsp".into(),
            },
            RunnerState {
                data: json!({ "active": true, "sublabel": "Gate -38 dB" }),
                error: String::new(),
            },
        );
        inner.runner_states.insert(
            RunnerKey {
                plugin_id: "micdsp".into(),
                slot_key: "shared".into(),
            },
            RunnerState {
                data: json!({ "active": false, "sublabel": "Shared" }),
                error: String::new(),
            },
        );

        let snap = build_snapshot(&inner);
        let tiles = snap["items"]["micdsp"]["qsTiles"].as_array().unwrap();
        let dsp = tiles.iter().find(|t| t["id"] == "dsp").unwrap();
        let bypass = tiles.iter().find(|t| t["id"] == "bypass").unwrap();
        assert_eq!(dsp["data"]["sublabel"], "Gate -38 dB");
        assert_eq!(bypass["data"]["sublabel"], "Shared");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn hot_reload_watcher_ignores_open_and_metadata_events() {
        use notify::event::{
            AccessKind, AccessMode, CreateKind, DataChange, EventKind, MetadataKind, RemoveKind,
        };
        use notify::Event;

        let make = |kind, path: &str| Event::new(kind).add_path(PathBuf::from(path));

        assert!(!is_plugin_content_event(&make(
            EventKind::Access(AccessKind::Open(AccessMode::Any)),
            "/tmp/plugins/audio-effects/settings/Settings.qml",
        )));
        assert!(!is_plugin_content_event(&make(
            EventKind::Access(AccessKind::Close(AccessMode::Read)),
            "/tmp/plugins/audio-effects/settings/Settings.qml",
        )));
        assert!(!is_plugin_content_event(&make(
            EventKind::Modify(notify::event::ModifyKind::Metadata(MetadataKind::Any)),
            "/tmp/plugins/audio-effects/manifest.json",
        )));
        assert!(is_plugin_content_event(&make(
            EventKind::Modify(notify::event::ModifyKind::Data(DataChange::Any)),
            "/tmp/plugins/audio-effects/settings/Settings.qml",
        )));
        assert!(is_plugin_content_event(&make(
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
            "/tmp/plugins/audio-effects/settings/Settings.qml",
        )));
        assert!(is_plugin_content_event(&make(
            EventKind::Create(CreateKind::File),
            "/tmp/plugins/audio-effects/foo.qml",
        )));
        assert!(is_plugin_content_event(&make(
            EventKind::Remove(RemoveKind::File),
            "/tmp/plugins/audio-effects/foo.qml",
        )));
        assert!(!is_plugin_content_event(&make(
            EventKind::Modify(notify::event::ModifyKind::Data(DataChange::Any)),
            "/tmp/plugins/audio-effects/.git/index",
        )));
        assert!(!is_plugin_content_event(&make(
            EventKind::Modify(notify::event::ModifyKind::Data(DataChange::Any)),
            "/tmp/plugins/audio-effects/__pycache__/foo.pyc",
        )));
    }
}
