use crate::config::{PluginsConfig, ShellConfig};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::process::Command;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

pub const PLUGIN_API_VERSION: u32 = 1;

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
    pub api_version: u32,
    #[serde(default)]
    pub slots: PluginSlots,
    #[serde(default)]
    pub data_source: Option<DataSourceSpec>,
    #[serde(default)]
    pub permissions: Vec<String>,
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
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarSlotSpec {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default = "default_bar_template")]
    pub template: String,
    #[serde(default = "default_bar_section")]
    pub default_section: String,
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
    #[serde(default = "default_interval_sec")]
    pub interval_sec: u64,
    #[serde(default = "default_timeout_sec")]
    pub timeout_sec: u64,
}

fn default_interval_sec() -> u64 {
    60
}

fn default_timeout_sec() -> u64 {
    10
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
}

#[derive(Debug, Clone)]
pub struct PluginRecord {
    pub id: String,
    pub dir: PathBuf,
    pub status: String, // "ok" | "disabled" | "invalid" | "incompatible"
    pub error: String,
    pub enabled: bool,
    pub manifest: Option<PluginManifest>,
    /// Resolved absolute paths for slot entry QML files, keyed by `"bar:<slotId>"` / `"widget:<slotId>"`.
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

struct PluginInner {
    records: Vec<PluginRecord>,
    runner_states: HashMap<RunnerKey, RunnerState>,
    runners: HashMap<RunnerKey, ActiveRunner>,
    /// Cache-busting counter incremented on reload so QML can refresh loaders.
    reload_seq: u64,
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

pub fn is_valid_id(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Parses `"plugin:<pluginId>:<slotId>"` into `(&pluginId, &slotId)`.
pub fn parse_slot_ref(s: &str) -> Option<(&str, &str)> {
    let rest = s.strip_prefix("plugin:")?;
    let (pid, sid) = rest.split_once(':')?;
    if sid.contains(':') || !is_valid_id(pid) || !is_valid_id(sid) {
        return None;
    }
    Some((pid, sid))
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

fn validate_command(plugin_dir: &Path, cmd: &[String]) -> Result<(), String> {
    let Some(first) = cmd.first() else {
        return Err("dataSource.command cannot be empty".to_string());
    };
    if first.trim().is_empty() {
        return Err("dataSource.command[0] cannot be empty".to_string());
    }
    let looks_like_path = first.starts_with('.') || first.contains('/') || Path::new(first).is_absolute();
    if looks_like_path {
        let _ = resolve_contained_path(plugin_dir, first, true)?;
    }
    Ok(())
}

fn load_single_plugin(dir: &Path, enabled_set: &HashSet<String>) -> Option<PluginRecord> {
    let folder_name = dir.file_name()?.to_str()?.to_string();
    let manifest_path = dir.join("manifest.json");
    if !manifest_path.is_file() {
        return None;
    }
    let enabled = enabled_set.contains(&folder_name);

    let raw = match std::fs::read_to_string(&manifest_path) {
        Ok(r) => r,
        Err(err) => {
            return Some(PluginRecord {
                id: folder_name,
                dir: dir.to_path_buf(),
                status: "invalid".into(),
                error: format!("cannot read manifest.json: {err}"),
                enabled,
                manifest: None,
                entry_paths: HashMap::new(),
            });
        }
    };

    let manifest: PluginManifest = match serde_json::from_str(&raw) {
        Ok(m) => m,
        Err(err) => {
            return Some(PluginRecord {
                id: folder_name,
                dir: dir.to_path_buf(),
                status: "invalid".into(),
                error: format!("invalid manifest.json: {err}"),
                enabled,
                manifest: None,
                entry_paths: HashMap::new(),
            });
        }
    };

    if manifest.api_version != PLUGIN_API_VERSION {
        return Some(PluginRecord {
            id: manifest.id.clone(),
            dir: dir.to_path_buf(),
            status: "incompatible".into(),
            error: format!(
                "unsupported apiVersion {} (expected {PLUGIN_API_VERSION})",
                manifest.api_version
            ),
            enabled,
            manifest: Some(manifest),
            entry_paths: HashMap::new(),
        });
    }

    if !is_valid_id(&manifest.id) {
        return Some(PluginRecord {
            id: folder_name,
            dir: dir.to_path_buf(),
            status: "invalid".into(),
            error: format!("invalid plugin id '{}'", manifest.id),
            enabled,
            manifest: None,
            entry_paths: HashMap::new(),
        });
    }

    if manifest.id != folder_name {
        return Some(PluginRecord {
            id: folder_name.clone(),
            dir: dir.to_path_buf(),
            status: "invalid".into(),
            error: format!(
                "manifest id '{}' does not match folder name '{folder_name}'",
                manifest.id
            ),
            enabled,
            manifest: None,
            entry_paths: HashMap::new(),
        });
    }

    if manifest.slots.bar.is_empty() && manifest.slots.widgets.is_empty() {
        return Some(PluginRecord {
            id: manifest.id.clone(),
            dir: dir.to_path_buf(),
            status: "invalid".into(),
            error: "manifest must declare at least one bar or widget slot".into(),
            enabled,
            manifest: Some(manifest),
            entry_paths: HashMap::new(),
        });
    }

    if let Some(ds) = &manifest.data_source
        && let Err(err) = validate_command(dir, &ds.command)
    {
        return Some(PluginRecord {
            id: manifest.id.clone(),
            dir: dir.to_path_buf(),
            status: "invalid".into(),
            error: err,
            enabled,
            manifest: Some(manifest),
            entry_paths: HashMap::new(),
        });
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
        if let Some(ds) = &slot.data_source
            && let Err(err) = validate_command(dir, &ds.command)
        {
            let msg = format!("bar.{}: {err}", slot.id);
            return Some(invalid_record(dir, manifest, enabled, msg));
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
        if let Some(ds) = &slot.data_source
            && let Err(err) = validate_command(dir, &ds.command)
        {
            let msg = format!("widgets.{}: {err}", slot.id);
            return Some(invalid_record(dir, manifest, enabled, msg));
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
        entry_paths: HashMap::new(),
    }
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

async fn run_one_shot(
    plugin_id: String,
    plugin_dir: PathBuf,
    spec: DataSourceSpec,
    instance_id: Option<String>,
) -> RunnerState {
    let Some(program) = spec.command.first() else {
        return RunnerState {
            data: Value::Null,
            error: "empty command".into(),
        };
    };
    let resolved_prog = if program.starts_with('.') || program.contains('/') {
        match resolve_contained_path(&plugin_dir, program, true) {
            Ok(p) => p.to_string_lossy().to_string(),
            Err(e) => {
                return RunnerState {
                    data: Value::Null,
                    error: e,
                };
            }
        }
    } else {
        program.clone()
    };

    let mut cmd = Command::new(&resolved_prog);
    if spec.command.len() > 1 {
        cmd.args(&spec.command[1..]);
    }
    cmd.current_dir(&plugin_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .env("EXPD_PLUGIN_ID", &plugin_id)
        .env("EXPD_PLUGIN_DIR", &plugin_dir)
        .env("EXPD_PLUGIN_CACHE_DIR", plugin_cache_dir(&plugin_id))
        .env("EXPD_PLUGIN_DATA_DIR", plugin_data_dir(&plugin_id));
    if let Some(inst) = &instance_id {
        cmd.env("EXPD_PLUGIN_INSTANCE_ID", inst);
    }

    let timeout = Duration::from_secs(spec.timeout_sec.max(1));
    let output = match tokio::time::timeout(timeout, cmd.output()).await {
        Ok(Ok(out)) => out,
        Ok(Err(err)) => {
            return RunnerState {
                data: Value::Null,
                error: format!("spawn failed: {err}"),
            };
        }
        Err(_) => {
            return RunnerState {
                data: Value::Null,
                error: format!("timed out after {}s", timeout.as_secs()),
            };
        }
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let err = if stderr.is_empty() {
            format!("exit status {}", output.status)
        } else {
            stderr.chars().take(240).collect()
        };
        return RunnerState {
            data: Value::Null,
            error: err,
        };
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    match serde_json::from_str::<Value>(stdout.trim()) {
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
    }
}

fn desired_runners(
    records: &[PluginRecord],
    shell_cfg: &ShellConfig,
) -> HashMap<RunnerKey, (PathBuf, DataSourceSpec, Option<String>)> {
    let mut out = HashMap::new();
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
        } else {
            let found = manifest.slots.widgets.iter().find(|s| s.id == sid);
            (found.and_then(|s| s.data_source.as_ref()), found.is_some())
        };
        if !has_slot {
            return;
        }
        let (slot_key, ds) = if let Some(ds) = slot_ds {
            (format!("{kind}:{sid}"), ds)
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
    let mut plugins_map = Map::new();
    for rec in &inner.records {
        let mut bar_slots = Vec::new();
        let mut widget_slots = Vec::new();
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
                let entry_url = rec
                    .entry_paths
                    .get(&skey)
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
                    "template": s.template,
                    "defaultSection": s.default_section,
                    "data": data,
                    "error": error,
                }));
            }

            for s in &m.slots.widgets {
                let skey = format!("widget:{}", s.id);
                let entry_url = rec
                    .entry_paths
                    .get(&skey)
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

                widget_slots.push(json!({
                    "id": s.id,
                    "name": if s.name.is_empty() { &s.id } else { &s.name },
                    "entryUrl": entry_url,
                    "template": s.template,
                    "width": s.width.clamp(80, 1200),
                    "height": s.height.clamp(60, 900),
                    "data": data,
                    "error": error,
                }));
            }
        }

        let (name, version, description, author, api_version, permissions, config_schema) =
            if let Some(m) = &rec.manifest {
                (
                    m.name.clone(),
                    m.version.clone(),
                    m.description.clone(),
                    m.author.clone(),
                    m.api_version,
                    m.permissions.clone(),
                    serde_json::to_value(&m.config_schema).unwrap_or_else(|_| json!({})),
                )
            } else {
                (
                    rec.id.clone(),
                    String::new(),
                    String::new(),
                    String::new(),
                    0,
                    Vec::new(),
                    json!({}),
                )
            };

        plugins_map.insert(
            rec.id.clone(),
            json!({
                "id": rec.id,
                "name": name,
                "version": version,
                "description": description,
                "author": author,
                "apiVersion": api_version,
                "status": rec.status,
                "error": rec.error,
                "enabled": rec.enabled,
                "dir": rec.dir.to_string_lossy(),
                "cacheDir": plugin_cache_dir(&rec.id).to_string_lossy(),
                "dataDir": plugin_data_dir(&rec.id).to_string_lossy(),
                "permissions": permissions,
                "configSchema": config_schema,
                "data": shared_data,
                "dataError": shared_error,
                "barSlots": bar_slots,
                "widgetSlots": widget_slots,
            }),
        );
    }

    json!({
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
        let records = discover_plugins(&initial_cfg.plugins);
        let mgr = Arc::new(Self {
            rt: rt.clone(),
            emit: Arc::new(emit),
            inner: Arc::new(Mutex::new(PluginInner {
                records,
                runner_states: HashMap::new(),
                runners: HashMap::new(),
                reload_seq: 0,
            })),
        });
        mgr.sync_runners(initial_cfg);
        mgr
    }

    pub fn snapshot(&self) -> Value {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        build_snapshot(&guard)
    }

    pub fn reload(&self, shell_cfg: &ShellConfig) -> Value {
        let records = discover_plugins(&shell_cfg.plugins);
        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.records = records;
            guard.reload_seq = guard.reload_seq.wrapping_add(1);
            // Stop existing runners so updated commands/intervals take effect immediately
            for (_, runner) in guard.runners.drain() {
                runner.task.abort();
            }
        }
        self.sync_runners(shell_cfg);
        self.snapshot()
    }

    pub fn sync_runners(&self, shell_cfg: &ShellConfig) {
        let desired = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            desired_runners(&guard.records, shell_cfg)
        };

        let mut to_spawn = Vec::new();
        let snap = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());

            // Remove stale or changed runners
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

            // Spawn missing runners
            for (key, (dir, spec, inst)) in desired {
                if !guard.runners.contains_key(&key) {
                    to_spawn.push((key, dir, spec, inst));
                }
            }

            for (key, dir, spec, inst) in to_spawn {
                let inner_c = Arc::clone(&self.inner);
                let emit_c = Arc::clone(&self.emit);
                let k_c = key.clone();
                let dir_c = dir.clone();
                let spec_c = spec.clone();
                let inst_c = inst.clone();
                let interval = Duration::from_secs(spec.interval_sec.max(1));
                let task = self.rt.spawn(async move {
                    let mut tick = tokio::time::interval(interval);
                    loop {
                        tick.tick().await;
                        let result = run_one_shot(
                            k_c.plugin_id.clone(),
                            dir_c.clone(),
                            spec_c.clone(),
                            inst_c.clone(),
                        )
                        .await;
                        let snap = {
                            let mut g = inner_c.lock().unwrap_or_else(|e| e.into_inner());
                            let entry = g.runner_states.entry(k_c.clone()).or_default();
                            if result.error.is_empty() {
                                entry.data = result.data;
                                entry.error.clear();
                            } else {
                                // Keep last valid data on failure; surface latest error
                                entry.error = result.error;
                            }
                            build_snapshot(&g)
                        };
                        (emit_c)(&snap);
                    }
                });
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

    pub fn refresh(&self, plugin_id: &str, slot_id: Option<&str>) -> Result<(), String> {
        let targets: Vec<(RunnerKey, PathBuf, DataSourceSpec, Option<String>)> = {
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
                                || k.slot_key == format!("widget:{sid}")
                        }
                    }
                })
                .map(|(k, r)| (k.clone(), r.plugin_dir.clone(), r.spec.clone(), r.instance_id.clone()))
                .collect()
        };

        if targets.is_empty() {
            return Err(format!("no active dataSource for plugin '{plugin_id}'"));
        }

        for (key, dir, spec, inst) in targets {
            let inner_c = Arc::clone(&self.inner);
            let emit_c = Arc::clone(&self.emit);
            self.rt.spawn(async move {
                let result = run_one_shot(key.plugin_id.clone(), dir, spec, inst).await;
                let snap = {
                    let mut g = inner_c.lock().unwrap_or_else(|e| e.into_inner());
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
            let (bars, widgets) = if let Some(m) = &rec.manifest {
                (
                    m.slots
                        .bar
                        .iter()
                        .map(|s| s.id.as_str())
                        .collect::<Vec<_>>()
                        .join(","),
                    m.slots
                        .widgets
                        .iter()
                        .map(|s| s.id.as_str())
                        .collect::<Vec<_>>()
                        .join(","),
                )
            } else {
                (String::new(), String::new())
            };
            let mut line = format!("{} v{} [{}] bar=[{}] widgets=[{}]", rec.id, ver, rec.status, bars, widgets);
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
}
