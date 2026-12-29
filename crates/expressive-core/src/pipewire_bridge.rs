//! General-purpose native PipeWire bridge for `expd` plugins (`api.pipewire`).
//!
//! Runs a lightweight dedicated PipeWire `MainLoop` thread (following `audio_viz.rs`),
//! maintaining a live view of audio nodes and default metadata, performing zero-subprocess
//! real-time `SPA_PARAM_Props` reads/writes, mute/volume/default-node control, and
//! on-demand passive VU meter streams (0% CPU when no meters are subscribed).

use pipewire as pw;
use pw::metadata::Metadata;
use pw::node::Node;
use pw::properties::properties;
use pw::spa;
use pw::types::ObjectType;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PwNodeRef {
    Id(u32),
    Name(String),
}

impl PwNodeRef {
    pub fn from_json(val: &Value) -> Option<Self> {
        if let Some(id) = val.as_u64() {
            return Some(Self::Id(id as u32));
        }
        if let Some(s) = val.as_str() {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return None;
            }
            if let Ok(id) = trimmed.parse::<u32>() {
                return Some(Self::Id(id));
            }
            return Some(Self::Name(trimmed.to_string()));
        }
        None
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PwNodeInfo {
    pub id: u32,
    pub name: String,
    pub description: String,
    pub media_class: String,
    pub channels: u32,
    pub is_default: bool,
    pub is_filter_chain: bool,
    pub muted: bool,
    pub volume: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PwNodeParams {
    pub id: u32,
    pub name: String,
    pub muted: bool,
    pub volume: f32,
    pub params: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterReading {
    pub peak_db: f32,
    pub rms_db: f32,
    pub clipping: bool,
}

pub type MeterCallback = Arc<dyn Fn(&str, MeterReading) + Send + Sync>;

enum PwCmd {
    ListNodes {
        media_class: Option<String>,
        reply: oneshot::Sender<Result<Vec<PwNodeInfo>, String>>,
    },
    GetNodeParams {
        node_ref: PwNodeRef,
        reply: oneshot::Sender<Result<PwNodeParams, String>>,
    },
    SetNodeParams {
        node_ref: PwNodeRef,
        params: Map<String, Value>,
        reply: oneshot::Sender<Result<(), String>>,
    },
    SetDefaultNode {
        node_ref: PwNodeRef,
        reply: oneshot::Sender<Result<(), String>>,
    },
    SetMute {
        node_ref: PwNodeRef,
        muted: bool,
        reply: oneshot::Sender<Result<(), String>>,
    },
    SetVolume {
        node_ref: PwNodeRef,
        volume: f32,
        reply: oneshot::Sender<Result<(), String>>,
    },
    SubscribeMeter {
        sub_id: String,
        target_node: PwNodeRef,
        rate_hz: f32,
        reply: oneshot::Sender<Result<(), String>>,
    },
    UnsubscribeMeter {
        sub_id: String,
    },
}

pub struct PipeWireBridgeHandle {
    tx: pw::channel::Sender<PwCmd>,
}

impl PipeWireBridgeHandle {
    pub fn spawn(on_meter: impl Fn(&str, MeterReading) + Send + Sync + 'static) -> Arc<Self> {
        let (tx, rx) = pw::channel::channel::<PwCmd>();
        let cb: MeterCallback = Arc::new(on_meter);

        std::thread::Builder::new()
            .name("pw-plugin-bridge".into())
            .spawn(move || {
                if let Err(err) = run_bridge_loop(rx, cb) {
                    tracing::warn!("PipeWire plugin bridge exited: {err}");
                }
            })
            .ok();

        Arc::new(Self { tx })
    }

    pub async fn list_nodes(&self, media_class: Option<String>) -> Result<Vec<PwNodeInfo>, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(PwCmd::ListNodes { media_class, reply })
            .map_err(|_| "PipeWire bridge thread unavailable".to_string())?;
        tokio::time::timeout(Duration::from_secs(3), rx)
            .await
            .map_err(|_| "PipeWire listNodes timed out".to_string())?
            .map_err(|_| "PipeWire bridge dropped reply".to_string())?
    }

    pub async fn get_node_params(&self, node_ref: PwNodeRef) -> Result<PwNodeParams, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(PwCmd::GetNodeParams { node_ref, reply })
            .map_err(|_| "PipeWire bridge thread unavailable".to_string())?;
        tokio::time::timeout(Duration::from_secs(3), rx)
            .await
            .map_err(|_| "PipeWire getNodeParams timed out".to_string())?
            .map_err(|_| "PipeWire bridge dropped reply".to_string())?
    }

    pub async fn set_node_params(
        &self,
        node_ref: PwNodeRef,
        params: Map<String, Value>,
    ) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(PwCmd::SetNodeParams {
                node_ref,
                params,
                reply,
            })
            .map_err(|_| "PipeWire bridge thread unavailable".to_string())?;
        tokio::time::timeout(Duration::from_secs(3), rx)
            .await
            .map_err(|_| "PipeWire setNodeParams timed out".to_string())?
            .map_err(|_| "PipeWire bridge dropped reply".to_string())?
    }

    pub async fn set_default_node(&self, node_ref: PwNodeRef) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(PwCmd::SetDefaultNode { node_ref, reply })
            .map_err(|_| "PipeWire bridge thread unavailable".to_string())?;
        tokio::time::timeout(Duration::from_secs(3), rx)
            .await
            .map_err(|_| "PipeWire setDefaultNode timed out".to_string())?
            .map_err(|_| "PipeWire bridge dropped reply".to_string())?
    }

    pub async fn set_mute(&self, node_ref: PwNodeRef, muted: bool) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(PwCmd::SetMute {
                node_ref,
                muted,
                reply,
            })
            .map_err(|_| "PipeWire bridge thread unavailable".to_string())?;
        tokio::time::timeout(Duration::from_secs(3), rx)
            .await
            .map_err(|_| "PipeWire setMute timed out".to_string())?
            .map_err(|_| "PipeWire bridge dropped reply".to_string())?
    }

    pub async fn set_volume(&self, node_ref: PwNodeRef, volume: f32) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(PwCmd::SetVolume {
                node_ref,
                volume,
                reply,
            })
            .map_err(|_| "PipeWire bridge thread unavailable".to_string())?;
        tokio::time::timeout(Duration::from_secs(3), rx)
            .await
            .map_err(|_| "PipeWire setVolume timed out".to_string())?
            .map_err(|_| "PipeWire bridge dropped reply".to_string())?
    }

    pub async fn subscribe_meter(
        &self,
        sub_id: String,
        target_node: PwNodeRef,
        rate_hz: f32,
    ) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(PwCmd::SubscribeMeter {
                sub_id,
                target_node,
                rate_hz,
                reply,
            })
            .map_err(|_| "PipeWire bridge thread unavailable".to_string())?;
        tokio::time::timeout(Duration::from_secs(3), rx)
            .await
            .map_err(|_| "PipeWire subscribeMeter timed out".to_string())?
            .map_err(|_| "PipeWire bridge dropped reply".to_string())?
    }

    pub fn unsubscribe_meter(&self, sub_id: String) {
        let _ = self.tx.send(PwCmd::UnsubscribeMeter { sub_id });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParamKind {
    Float,
    Int,
    Bool,
    String,
}

struct TrackedNode {
    id: u32,
    name: String,
    description: String,
    media_class: String,
    channels: u32,
    is_filter_chain: bool,
    muted: bool,
    volume: f32,
    params: Map<String, Value>,
    param_types: HashMap<String, ParamKind>,
    proxy: Node,
    _listener: pw::node::NodeListener,
}

struct TrackedMetadata {
    id: u32,
    proxy: Metadata,
    _listener: pw::metadata::MetadataListener,
}

struct ActiveMeter {
    _stream: pw::stream::StreamRc,
    _listener: pw::stream::StreamListener<MeterState>,
}

struct MeterState {
    sub_id: String,
    interval: Duration,
    last_emit: Instant,
    peak: f32,
    sum_sq: f64,
    count: u64,
    cb: MeterCallback,
}

fn sanitize_meter_rate_hz(rate_hz: f32) -> f32 {
    if !rate_hz.is_finite() {
        30.0
    } else {
        rate_hz.clamp(1.0, 60.0)
    }
}

fn sanitize_volume(volume: f32) -> Result<f32, String> {
    if !volume.is_finite() {
        return Err("volume must be a finite number".to_string());
    }
    Ok(volume.clamp(0.0, 1.5))
}

impl MeterState {
    fn new(sub_id: String, rate_hz: f32, cb: MeterCallback) -> Self {
        let hz = sanitize_meter_rate_hz(rate_hz);
        Self {
            sub_id,
            interval: Duration::from_secs_f64(1.0 / hz as f64),
            last_emit: Instant::now() - Duration::from_secs(1),
            peak: 0.0,
            sum_sq: 0.0,
            count: 0,
            cb,
        }
    }

    fn push_samples(&mut self, samples: &[f32]) {
        for &s in samples {
            let a = s.abs();
            if a > self.peak {
                self.peak = a;
            }
            self.sum_sq += (s as f64) * (s as f64);
            self.count += 1;
        }
        let now = Instant::now();
        if now.duration_since(self.last_emit) >= self.interval && self.count > 0 {
            let rms = (self.sum_sq / self.count as f64).sqrt() as f32;
            let peak_db = amp_to_db(self.peak);
            let rms_db = amp_to_db(rms);
            let clipping = self.peak >= 0.999;
            (self.cb)(
                &self.sub_id,
                MeterReading {
                    peak_db,
                    rms_db,
                    clipping,
                },
            );
            self.peak = 0.0;
            self.sum_sq = 0.0;
            self.count = 0;
            self.last_emit = now;
        }
    }
}

fn amp_to_db(amp: f32) -> f32 {
    if amp <= 1e-6 {
        -120.0
    } else {
        (20.0 * amp.log10()).clamp(-120.0, 6.0)
    }
}

struct PendingParamSync {
    seq: i32,
    node_id: u32,
    reply: oneshot::Sender<Result<PwNodeParams, String>>,
}

struct BridgeState {
    nodes: HashMap<u32, TrackedNode>,
    default_meta: Option<TrackedMetadata>,
    default_source: String,
    default_sink: String,
    configured_source: String,
    configured_sink: String,
    meters: HashMap<String, ActiveMeter>,
    pending_syncs: Vec<PendingParamSync>,
}

impl BridgeState {
    fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            default_meta: None,
            default_source: String::new(),
            default_sink: String::new(),
            configured_source: String::new(),
            configured_sink: String::new(),
            meters: HashMap::new(),
            pending_syncs: Vec::new(),
        }
    }

    fn effective_default_source(&self) -> &str {
        if !self.default_source.is_empty() {
            &self.default_source
        } else {
            &self.configured_source
        }
    }

    fn effective_default_sink(&self) -> &str {
        if !self.default_sink.is_empty() {
            &self.default_sink
        } else {
            &self.configured_sink
        }
    }

    fn resolve_node_id(&self, node_ref: &PwNodeRef) -> Option<u32> {
        match node_ref {
            PwNodeRef::Id(id) => self.nodes.contains_key(id).then_some(*id),
            PwNodeRef::Name(name) => {
                let target = if name == "@DEFAULT_AUDIO_SOURCE@" {
                    self.effective_default_source()
                } else if name == "@DEFAULT_AUDIO_SINK@" {
                    self.effective_default_sink()
                } else {
                    name.as_str()
                };
                if target.is_empty() {
                    return None;
                }
                self.nodes
                    .values()
                    .find(|n| n.name == target)
                    .map(|n| n.id)
            }
        }
    }
}

fn is_audio_media_class(mc: &str) -> bool {
    mc.starts_with("Audio/")
        || mc.starts_with("Stream/Input/Audio")
        || mc.starts_with("Stream/Output/Audio")
}

fn parse_metadata_name(raw: Option<&str>) -> String {
    let Some(s) = raw else {
        return String::new();
    };
    if let Ok(v) = serde_json::from_str::<Value>(s)
        && let Some(name) = v.get("name").and_then(Value::as_str)
    {
        return name.to_string();
    }
    s.trim().trim_matches('"').to_string()
}

fn apply_props_pod(node: &mut TrackedNode, pod: &spa::pod::Pod) {
    let Ok((_, value)) =
        spa::pod::deserialize::PodDeserializer::deserialize_from::<spa::pod::Value>(pod.as_bytes())
    else {
        return;
    };
    let spa::pod::Value::Object(obj) = value else {
        return;
    };
    let mut saw_channel_volumes = false;
    let mut fallback_volume: Option<f32> = None;

    for prop in obj.properties {
        match prop.key {
            k if k == spa::sys::SPA_PROP_mute => {
                if let spa::pod::Value::Bool(m) = prop.value {
                    node.muted = m;
                }
            }
            k if k == spa::sys::SPA_PROP_volume => {
                if let spa::pod::Value::Float(v) = prop.value {
                    fallback_volume = Some(v.max(0.0).cbrt());
                }
            }
            k if k == spa::sys::SPA_PROP_channelVolumes => {
                if let spa::pod::Value::ValueArray(spa::pod::ValueArray::Float(vols)) = prop.value
                    && !vols.is_empty()
                {
                    let avg = vols.iter().copied().sum::<f32>() / vols.len() as f32;
                    node.volume = avg.max(0.0).cbrt();
                    saw_channel_volumes = true;
                    if node.channels == 0 {
                        node.channels = vols.len() as u32;
                    }
                }
            }
            k if k == spa::sys::SPA_PROP_params => {
                if let spa::pod::Value::Struct(items) = prop.value {
                    let mut iter = items.into_iter();
                    while let (Some(k_val), Some(v_val)) = (iter.next(), iter.next()) {
                        let spa::pod::Value::String(key) = k_val else {
                            continue;
                        };
                        match v_val {
                            spa::pod::Value::Float(f) => {
                                if let Some(n) = serde_json::Number::from_f64(f as f64) {
                                    node.params.insert(key.clone(), Value::Number(n));
                                    node.param_types.insert(key, ParamKind::Float);
                                }
                            }
                            spa::pod::Value::Double(d) => {
                                if let Some(n) = serde_json::Number::from_f64(d) {
                                    node.params.insert(key.clone(), Value::Number(n));
                                    node.param_types.insert(key, ParamKind::Float);
                                }
                            }
                            spa::pod::Value::Int(i) => {
                                node.params.insert(key.clone(), json!(i));
                                node.param_types.insert(key, ParamKind::Int);
                            }
                            spa::pod::Value::Long(l) => {
                                node.params.insert(key.clone(), json!(l));
                                node.param_types.insert(key, ParamKind::Int);
                            }
                            spa::pod::Value::Bool(b) => {
                                node.params.insert(key.clone(), Value::Bool(b));
                                node.param_types.insert(key, ParamKind::Bool);
                            }
                            spa::pod::Value::String(s) => {
                                node.params.insert(key.clone(), Value::String(s));
                                node.param_types.insert(key, ParamKind::String);
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if !saw_channel_volumes
        && let Some(v) = fallback_volume
    {
        node.volume = v;
    }
}

fn serialize_props_pod(properties: Vec<spa::pod::Property>) -> Result<Vec<u8>, String> {
    let obj = spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamProps.as_raw(),
        id: spa::param::ParamType::Props.as_raw(),
        properties,
    };
    spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(obj),
    )
    .map(|(cur, _)| cur.into_inner())
    .map_err(|e| format!("failed to serialize SPA Props pod: {e:?}"))
}

fn build_params_struct(
    params: &Map<String, Value>,
    known_types: &HashMap<String, ParamKind>,
) -> Vec<spa::pod::Value> {
    let mut items = Vec::with_capacity(params.len() * 2);
    for (k, v) in params {
        let hint = known_types.get(k).copied();
        let spa_val = match v {
            Value::Bool(b) => match hint {
                Some(ParamKind::Float) => spa::pod::Value::Float(if *b { 1.0 } else { 0.0 }),
                Some(ParamKind::Int) => spa::pod::Value::Int(if *b { 1 } else { 0 }),
                _ => spa::pod::Value::Bool(*b),
            },
            Value::Number(n) => match hint {
                Some(ParamKind::Int) => spa::pod::Value::Int(n.as_i64().unwrap_or(0) as i32),
                Some(ParamKind::Bool) => {
                    spa::pod::Value::Bool(n.as_f64().unwrap_or(0.0) != 0.0)
                }
                // Filter-chain DSP controls (builtin + LV2) always use f32 floats in SPA_PROP_params.
                _ => spa::pod::Value::Float(n.as_f64().unwrap_or(0.0) as f32),
            },
            Value::String(s) => spa::pod::Value::String(s.clone()),
            _ => continue,
        };
        items.push(spa::pod::Value::String(k.clone()));
        items.push(spa_val);
    }
    items
}

fn create_meter_stream(
    core: &pw::core::CoreRc,
    sub_id: &str,
    target_name: &str,
    is_sink: bool,
    rate_hz: f32,
    cb: MeterCallback,
) -> Result<ActiveMeter, String> {
    let stream_name = format!("expd-meter-{sub_id}");
    let mut props = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CATEGORY => "Capture",
        *pw::keys::MEDIA_ROLE => "DSP",
        *pw::keys::NODE_NAME => stream_name.as_str(),
        *pw::keys::NODE_DESCRIPTION => "expd VU Meter",
        *pw::keys::NODE_PASSIVE => "true",
        *pw::keys::TARGET_OBJECT => target_name,
    };
    if is_sink {
        props.insert(*pw::keys::STREAM_CAPTURE_SINK, "true");
    }

    let stream = pw::stream::StreamRc::new(core.clone(), &stream_name, props)
        .map_err(|e| format!("failed to create meter stream: {e}"))?;
    let meter_state = MeterState::new(sub_id.to_string(), rate_hz, cb);

    let listener = stream
        .add_local_listener_with_user_data(meter_state)
        .process(|stream, st| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let datas = buffer.datas_mut();
            if datas.is_empty() {
                return;
            }
            let data = &mut datas[0];
            let chunk = data.chunk();
            let offset = chunk.offset() as usize;
            let size = chunk.size() as usize;
            if size < 4 {
                return;
            }
            if let Some(slice) = data.data() {
                let end = (offset + size).min(slice.len());
                if end <= offset {
                    return;
                }
                let valid = &slice[offset..end];
                let mut stack_buf = [0.0f32; 512];
                let mut idx = 0;
                for c in valid.chunks_exact(4) {
                    stack_buf[idx] = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                    idx += 1;
                    if idx == stack_buf.len() {
                        st.push_samples(&stack_buf[..idx]);
                        idx = 0;
                    }
                }
                if idx > 0 {
                    st.push_samples(&stack_buf[..idx]);
                }
            }
        })
        .register()
        .map_err(|e| format!("failed to register meter stream listener: {e}"))?;

    let mut audio_info = spa::param::audio::AudioInfoRaw::new();
    audio_info.set_format(spa::param::audio::AudioFormat::F32LE);
    audio_info.set_channels(1);

    let obj = spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamFormat.as_raw(),
        id: spa::param::ParamType::EnumFormat.as_raw(),
        properties: audio_info.into(),
    };
    let values: Vec<u8> = spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(obj),
    )
    .map_err(|e| format!("failed to serialize meter format pod: {e:?}"))?
    .0
    .into_inner();

    let mut params = [spa::pod::Pod::from_bytes(&values)
        .ok_or_else(|| "invalid meter format pod bytes".to_string())?];

    stream
        .connect(
            spa::utils::Direction::Input,
            None,
            pw::stream::StreamFlags::AUTOCONNECT
                | pw::stream::StreamFlags::MAP_BUFFERS
                | pw::stream::StreamFlags::RT_PROCESS,
            &mut params,
        )
        .map_err(|e| format!("failed to connect meter stream: {e}"))?;

    Ok(ActiveMeter {
        _stream: stream,
        _listener: listener,
    })
}

fn run_bridge_loop(rx: pw::channel::Receiver<PwCmd>, meter_cb: MeterCallback) -> anyhow::Result<()> {
    pw::init();

    let mainloop = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&mainloop, None)?;
    let core = context.connect_rc(None)?;
    let registry = core.get_registry_rc()?;
    let state = Rc::new(RefCell::new(BridgeState::new()));

    // Handle core sync completions (used by get_node_params to ensure fresh Props) and log errors.
    let state_core = Rc::clone(&state);
    let _core_listener = core
        .add_listener_local()
        .done(move |_id, seq| {
            let mut st = state_core.borrow_mut();
            let raw_seq = seq.raw();
            let mut remaining = Vec::new();
            let drained: Vec<PendingParamSync> = st.pending_syncs.drain(..).collect();
            for pending in drained {
                if pending.seq == raw_seq {
                    let res = st
                        .nodes
                        .get(&pending.node_id)
                        .map(|n| PwNodeParams {
                            id: n.id,
                            name: n.name.clone(),
                            muted: n.muted,
                            volume: n.volume,
                            params: n.params.clone(),
                        })
                        .ok_or_else(|| format!("node {} disappeared", pending.node_id));
                    let _ = pending.reply.send(res);
                } else {
                    remaining.push(pending);
                }
            }
            st.pending_syncs = remaining;
        })
        .error(|id, seq, res, message| {
            tracing::debug!("PipeWire bridge core error id={id} seq={seq} res={res}: {message}");
        })
        .register();

    // Registry listener: track audio Nodes and the "default" Metadata object.
    let reg_add = registry.clone();
    let state_add = Rc::clone(&state);
    let state_rem = Rc::clone(&state);
    let _reg_listener = registry
        .add_listener_local()
        .global(move |global| {
            let Some(props) = global.props else {
                return;
            };
            match global.type_ {
                ObjectType::Node => {
                    let media_class = props.get("media.class").unwrap_or("").to_string();
                    if !is_audio_media_class(&media_class) {
                        return;
                    }
                    let Ok(node_proxy) = reg_add.bind::<Node, _>(global) else {
                        return;
                    };
                    let node_id = global.id;
                    let name = props.get("node.name").unwrap_or("").to_string();
                    let description = props
                        .get("node.description")
                        .or_else(|| props.get("node.nick"))
                        .or_else(|| props.get("media.name"))
                        .unwrap_or(&name)
                        .to_string();
                    let channels = props
                        .get("audio.channels")
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(0);
                    let group = props
                        .get("node.link-group")
                        .or_else(|| props.get("node.group"))
                        .unwrap_or("");
                    let is_filter_chain = group.starts_with("filter-chain-")
                        || props.get("node.virtual") == Some("true");

                    let st_param = Rc::clone(&state_add);
                    let st_info = Rc::clone(&state_add);
                    let listener = node_proxy
                        .add_listener_local()
                        .info(move |info| {
                            if let Some(p) = info.props() {
                                let mut st = st_info.borrow_mut();
                                if let Some(n) = st.nodes.get_mut(&node_id) {
                                    if let Some(desc) = p
                                        .get("node.description")
                                        .or_else(|| p.get("node.nick"))
                                        .or_else(|| p.get("media.name"))
                                    {
                                        n.description = desc.to_string();
                                    }
                                    if let Some(ch) =
                                        p.get("audio.channels").and_then(|s| s.parse::<u32>().ok())
                                    {
                                        n.channels = ch;
                                    }
                                }
                            }
                        })
                        .param(move |_seq, param_type, _index, _next, pod| {
                            if param_type != spa::param::ParamType::Props {
                                return;
                            }
                            let Some(pod) = pod else {
                                return;
                            };
                            let mut st = st_param.borrow_mut();
                            if let Some(n) = st.nodes.get_mut(&node_id) {
                                apply_props_pod(n, pod);
                            }
                        })
                        .register();

                    node_proxy.subscribe_params(&[spa::param::ParamType::Props]);
                    node_proxy.enum_params(0, Some(spa::param::ParamType::Props), 0, u32::MAX);

                    state_add.borrow_mut().nodes.insert(
                        node_id,
                        TrackedNode {
                            id: node_id,
                            name,
                            description,
                            media_class,
                            channels,
                            is_filter_chain,
                            muted: false,
                            volume: 1.0,
                            params: Map::new(),
                            param_types: HashMap::new(),
                            proxy: node_proxy,
                            _listener: listener,
                        },
                    );
                }
                ObjectType::Metadata => {
                    if props.get("metadata.name") != Some("default") {
                        return;
                    }
                    let Ok(meta_proxy) = reg_add.bind::<Metadata, _>(global) else {
                        return;
                    };
                    let st_meta = Rc::clone(&state_add);
                    let listener = meta_proxy
                        .add_listener_local()
                        .property(move |subject, key, _type, value| {
                            if subject != 0 {
                                return 0;
                            }
                            let Some(k) = key else {
                                return 0;
                            };
                            let mut st = st_meta.borrow_mut();
                            match k {
                                "default.audio.source" => {
                                    st.default_source = parse_metadata_name(value);
                                }
                                "default.audio.sink" => {
                                    st.default_sink = parse_metadata_name(value);
                                }
                                "default.configured.audio.source" => {
                                    st.configured_source = parse_metadata_name(value);
                                }
                                "default.configured.audio.sink" => {
                                    st.configured_sink = parse_metadata_name(value);
                                }
                                _ => {}
                            }
                            0
                        })
                        .register();
                    state_add.borrow_mut().default_meta = Some(TrackedMetadata {
                        id: global.id,
                        proxy: meta_proxy,
                        _listener: listener,
                    });
                }
                _ => {}
            }
        })
        .global_remove(move |id| {
            let mut st = state_rem.borrow_mut();
            st.nodes.remove(&id);
            if st.default_meta.as_ref().is_some_and(|m| m.id == id) {
                st.default_meta = None;
            }
        })
        .register();

    // Command channel attached to the PipeWire MainLoop.
    let state_cmd = Rc::clone(&state);
    let core_cmd = core.clone();
    let _rx_attached = rx.attach(mainloop.loop_(), move |cmd| match cmd {
        PwCmd::ListNodes { media_class, reply } => {
            let st = state_cmd.borrow();
            let def_src = st.effective_default_source().to_string();
            let def_sink = st.effective_default_sink().to_string();
            let filters: Vec<&str> = media_class
                .as_deref()
                .map(|s| {
                    s.split(',')
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .collect()
                })
                .unwrap_or_default();

            let mut out: Vec<PwNodeInfo> = st
                .nodes
                .values()
                .filter(|n| {
                    if filters.is_empty() {
                        true
                    } else {
                        filters.iter().any(|f| n.media_class == *f)
                    }
                })
                .map(|n| {
                    let is_default = (n.media_class.starts_with("Audio/Source")
                        && !def_src.is_empty()
                        && n.name == def_src)
                        || (n.media_class.starts_with("Audio/Sink")
                            && !def_sink.is_empty()
                            && n.name == def_sink);
                    PwNodeInfo {
                        id: n.id,
                        name: n.name.clone(),
                        description: n.description.clone(),
                        media_class: n.media_class.clone(),
                        channels: n.channels,
                        is_default,
                        is_filter_chain: n.is_filter_chain,
                        muted: n.muted,
                        volume: n.volume,
                    }
                })
                .collect();
            out.sort_by(|a, b| {
                b.is_default
                    .cmp(&a.is_default)
                    .then_with(|| a.description.cmp(&b.description))
                    .then_with(|| a.id.cmp(&b.id))
            });
            let _ = reply.send(Ok(out));
        }
        PwCmd::GetNodeParams { node_ref, reply } => {
            let mut st = state_cmd.borrow_mut();
            let Some(node_id) = st.resolve_node_id(&node_ref) else {
                let _ = reply.send(Err(format!("PipeWire node not found: {node_ref:?}")));
                return;
            };
            if let Some(node) = st.nodes.get(&node_id) {
                node.proxy
                    .enum_params(0, Some(spa::param::ParamType::Props), 0, u32::MAX);
                match core_cmd.sync(0) {
                    Ok(seq) => {
                        st.pending_syncs.push(PendingParamSync {
                            seq: seq.raw(),
                            node_id,
                            reply,
                        });
                    }
                    Err(e) => {
                        let _ = reply.send(Err(format!("core.sync failed: {e}")));
                    }
                }
            } else {
                let _ = reply.send(Err("PipeWire node not found".to_string()));
            }
        }
        PwCmd::SetNodeParams {
            node_ref,
            params,
            reply,
        } => {
            let mut st = state_cmd.borrow_mut();
            let Some(node_id) = st.resolve_node_id(&node_ref) else {
                let _ = reply.send(Err(format!("PipeWire node not found: {node_ref:?}")));
                return;
            };
            let Some(node) = st.nodes.get_mut(&node_id) else {
                let _ = reply.send(Err("PipeWire node not found".to_string()));
                return;
            };
            let items = build_params_struct(&params, &node.param_types);
            if items.is_empty() {
                let _ = reply.send(Ok(()));
                return;
            }
            let props = vec![spa::pod::Property::new(
                spa::sys::SPA_PROP_params,
                spa::pod::Value::Struct(items),
            )];
            match serialize_props_pod(props) {
                Ok(bytes) => {
                    if let Some(pod) = spa::pod::Pod::from_bytes(&bytes) {
                        node.proxy.set_param(spa::param::ParamType::Props, 0, pod);
                        for (k, v) in params {
                            node.params.insert(k, v);
                        }
                        let _ = reply.send(Ok(()));
                    } else {
                        let _ = reply.send(Err("invalid Props pod bytes".to_string()));
                    }
                }
                Err(e) => {
                    let _ = reply.send(Err(e));
                }
            }
        }
        PwCmd::SetDefaultNode { node_ref, reply } => {
            let st = state_cmd.borrow();
            let Some(node_id) = st.resolve_node_id(&node_ref) else {
                let _ = reply.send(Err(format!("PipeWire node not found: {node_ref:?}")));
                return;
            };
            let Some(node) = st.nodes.get(&node_id) else {
                let _ = reply.send(Err("PipeWire node not found".to_string()));
                return;
            };
            let Some(meta) = &st.default_meta else {
                let _ = reply.send(Err("PipeWire 'default' metadata object unavailable".to_string()));
                return;
            };
            let (cfg_key, cur_key) = if node.media_class.starts_with("Audio/Source") {
                ("default.configured.audio.source", "default.audio.source")
            } else if node.media_class.starts_with("Audio/Sink") {
                ("default.configured.audio.sink", "default.audio.sink")
            } else {
                let _ = reply.send(Err(format!(
                    "node '{}' has mediaClass '{}', expected Audio/Source or Audio/Sink",
                    node.name, node.media_class
                )));
                return;
            };
            let json_val = json!({ "name": node.name }).to_string();
            meta.proxy
                .set_property(0, cfg_key, Some("Spa:String:JSON"), Some(&json_val));
            meta.proxy
                .set_property(0, cur_key, Some("Spa:String:JSON"), Some(&json_val));
            let _ = reply.send(Ok(()));
        }
        PwCmd::SetMute {
            node_ref,
            muted,
            reply,
        } => {
            let mut st = state_cmd.borrow_mut();
            let Some(node_id) = st.resolve_node_id(&node_ref) else {
                let _ = reply.send(Err(format!("PipeWire node not found: {node_ref:?}")));
                return;
            };
            let Some(node) = st.nodes.get_mut(&node_id) else {
                let _ = reply.send(Err("PipeWire node not found".to_string()));
                return;
            };
            let props = vec![spa::pod::Property::new(
                spa::sys::SPA_PROP_mute,
                spa::pod::Value::Bool(muted),
            )];
            match serialize_props_pod(props) {
                Ok(bytes) => {
                    if let Some(pod) = spa::pod::Pod::from_bytes(&bytes) {
                        node.proxy.set_param(spa::param::ParamType::Props, 0, pod);
                        node.muted = muted;
                        let _ = reply.send(Ok(()));
                    } else {
                        let _ = reply.send(Err("invalid mute pod bytes".to_string()));
                    }
                }
                Err(e) => {
                    let _ = reply.send(Err(e));
                }
            }
        }
        PwCmd::SetVolume {
            node_ref,
            volume,
            reply,
        } => {
            let mut st = state_cmd.borrow_mut();
            let Some(node_id) = st.resolve_node_id(&node_ref) else {
                let _ = reply.send(Err(format!("PipeWire node not found: {node_ref:?}")));
                return;
            };
            let Some(node) = st.nodes.get_mut(&node_id) else {
                let _ = reply.send(Err("PipeWire node not found".to_string()));
                return;
            };
            let clamped = match sanitize_volume(volume) {
                Ok(v) => v,
                Err(e) => {
                    let _ = reply.send(Err(e));
                    return;
                }
            };
            let linear = clamped.powi(3);
            let ch = node.channels.max(1) as usize;
            let props = vec![
                spa::pod::Property::new(
                    spa::sys::SPA_PROP_channelVolumes,
                    spa::pod::Value::ValueArray(spa::pod::ValueArray::Float(vec![linear; ch])),
                ),
                spa::pod::Property::new(
                    spa::sys::SPA_PROP_volume,
                    spa::pod::Value::Float(linear),
                ),
            ];
            match serialize_props_pod(props) {
                Ok(bytes) => {
                    if let Some(pod) = spa::pod::Pod::from_bytes(&bytes) {
                        node.proxy.set_param(spa::param::ParamType::Props, 0, pod);
                        node.volume = clamped;
                        let _ = reply.send(Ok(()));
                    } else {
                        let _ = reply.send(Err("invalid volume pod bytes".to_string()));
                    }
                }
                Err(e) => {
                    let _ = reply.send(Err(e));
                }
            }
        }
        PwCmd::SubscribeMeter {
            sub_id,
            target_node,
            rate_hz,
            reply,
        } => {
            let mut st = state_cmd.borrow_mut();
            // Always clean up an existing meter with the same sub_id before re-subscribing.
            st.meters.remove(&sub_id);

            let (target_name, is_sink) = if let Some(node_id) = st.resolve_node_id(&target_node)
                && let Some(node) = st.nodes.get(&node_id)
            {
                (
                    node.name.clone(),
                    node.media_class.starts_with("Audio/Sink"),
                )
            } else {
                match &target_node {
                    PwNodeRef::Name(s) => {
                        let resolved = if s == "@DEFAULT_AUDIO_SOURCE@" {
                            st.effective_default_source().to_string()
                        } else if s == "@DEFAULT_AUDIO_SINK@" {
                            st.effective_default_sink().to_string()
                        } else {
                            s.clone()
                        };
                        if resolved.is_empty() {
                            let _ = reply.send(Err("empty target node for meter".to_string()));
                            return;
                        }
                        let guess_sink = resolved.contains("output") || resolved.ends_with("sink");
                        (resolved, guess_sink)
                    }
                    PwNodeRef::Id(id) => {
                        let _ = reply.send(Err(format!("meter target node id {id} not found")));
                        return;
                    }
                }
            };

            match create_meter_stream(
                &core_cmd,
                &sub_id,
                &target_name,
                is_sink,
                rate_hz,
                Arc::clone(&meter_cb),
            ) {
                Ok(meter) => {
                    st.meters.insert(sub_id, meter);
                    let _ = reply.send(Ok(()));
                }
                Err(e) => {
                    let _ = reply.send(Err(e));
                }
            }
        }
        PwCmd::UnsubscribeMeter { sub_id } => {
            state_cmd.borrow_mut().meters.remove(&sub_id);
        }
    });

    mainloop.run();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_ref_parses_int_numeric_string_and_name() {
        assert!(matches!(
            PwNodeRef::from_json(&json!(42)),
            Some(PwNodeRef::Id(42))
        ));
        assert!(matches!(
            PwNodeRef::from_json(&json!("42")),
            Some(PwNodeRef::Id(42))
        ));
        assert!(matches!(
            PwNodeRef::from_json(&json!("expd_mic_processed_in")),
            Some(PwNodeRef::Name(ref s)) if s == "expd_mic_processed_in"
        ));
        assert!(PwNodeRef::from_json(&json!("   ")).is_none());
    }

    #[test]
    fn amp_to_db_bounds_and_reference() {
        assert!((amp_to_db(1.0) - 0.0).abs() < 1e-4);
        assert!((amp_to_db(0.5) - (-6.0206)).abs() < 0.01);
        assert!((amp_to_db(0.0) - (-120.0)).abs() < 1e-4);
    }

    #[test]
    fn props_pod_roundtrips_params_and_mute() {
        let mut params = Map::new();
        params.insert("gate:gt".into(), json!(0.007943));
        params.insert("gate:enabled".into(), json!(1));
        let items = build_params_struct(&params, &HashMap::new());
        let bytes = serialize_props_pod(vec![
            spa::pod::Property::new(spa::sys::SPA_PROP_mute, spa::pod::Value::Bool(true)),
            spa::pod::Property::new(spa::sys::SPA_PROP_params, spa::pod::Value::Struct(items)),
        ])
        .expect("serialize Props");
        let pod = spa::pod::Pod::from_bytes(&bytes).expect("valid pod");
        let (_, val) =
            spa::pod::deserialize::PodDeserializer::deserialize_from::<spa::pod::Value>(
                pod.as_bytes(),
            )
            .expect("deserialize Props");
        let spa::pod::Value::Object(obj) = val else {
            panic!("expected Object");
        };
        assert_eq!(obj.properties.len(), 2);
    }

    #[test]
    fn sanitizes_non_finite_meter_rate_and_volume() {
        assert_eq!(sanitize_meter_rate_hz(f32::NAN), 30.0);
        assert_eq!(sanitize_meter_rate_hz(f32::INFINITY), 30.0);
        assert_eq!(sanitize_meter_rate_hz(f32::NEG_INFINITY), 30.0);
        assert_eq!(sanitize_meter_rate_hz(0.0), 1.0);
        assert_eq!(sanitize_meter_rate_hz(240.0), 60.0);

        let cb: MeterCallback = Arc::new(|_, _| {});
        let ms = MeterState::new("nan-safe".into(), f32::NAN, cb);
        assert!((ms.interval.as_secs_f64() - (1.0 / 30.0)).abs() < 1e-6);

        assert!(sanitize_volume(f32::NAN).is_err());
        assert!(sanitize_volume(f32::INFINITY).is_err());
        assert_eq!(sanitize_volume(-0.5).unwrap(), 0.0);
        assert_eq!(sanitize_volume(2.5).unwrap(), 1.5);
        assert_eq!(sanitize_volume(0.75).unwrap(), 0.75);
    }

    #[test]
    #[ignore = "connects to live PipeWire daemon and verifies live Props + VU meter lifecycle"]
    fn live_pipewire_bridge_params_and_meter_lifecycle() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let readings = Arc::new(std::sync::Mutex::new(Vec::<(String, MeterReading)>::new()));
        let readings_cb = Arc::clone(&readings);
        let bridge = PipeWireBridgeHandle::spawn(move |sub_id, r| {
            if let Ok(mut g) = readings_cb.lock() {
                g.push((sub_id.to_string(), r));
            }
        });

        rt.block_on(async move {
            // Wait briefly for initial PipeWire registry enumeration
            tokio::time::sleep(Duration::from_millis(300)).await;

            let nodes = bridge.list_nodes(None).await.expect("list_nodes");
            assert!(!nodes.is_empty(), "expected live PipeWire audio nodes");

            // Optional filter-chain param mutation test when EXPD_TEST_PW_NODE is provided.
            if let Ok(target_node) = std::env::var("EXPD_TEST_PW_NODE")
                && !target_node.trim().is_empty()
            {
                let before = bridge
                    .get_node_params(PwNodeRef::Name(target_node.clone()))
                    .await
                    .expect("get_node_params before");
                if let Some(orig_gt) = before.params.get("gate:gt").and_then(Value::as_f64) {
                    let mut patch = Map::new();
                    patch.insert("gate:gt".into(), json!(0.015849));
                    bridge
                        .set_node_params(PwNodeRef::Name(target_node.clone()), patch)
                        .await
                        .expect("set_node_params live");
                    tokio::time::sleep(Duration::from_millis(100)).await;

                    let mid = bridge
                        .get_node_params(PwNodeRef::Name(target_node.clone()))
                        .await
                        .expect("get_node_params mid");
                    let mid_gt = mid
                        .params
                        .get("gate:gt")
                        .and_then(Value::as_f64)
                        .expect("gate:gt mid");
                    assert!(
                        (mid_gt - 0.015849).abs() < 0.0005,
                        "expected live gate:gt ~0.015849, got {mid_gt}"
                    );

                    let mut restore = Map::new();
                    restore.insert("gate:gt".into(), json!(orig_gt));
                    bridge
                        .set_node_params(PwNodeRef::Name(target_node), restore)
                        .await
                        .expect("restore gate:gt");
                }
            } else if let Some(first_src) = nodes
                .iter()
                .find(|n| n.media_class.starts_with("Audio/Source"))
            {
                let _ = bridge
                    .get_node_params(PwNodeRef::Id(first_src.id))
                    .await
                    .expect("get_node_params on default/first source");
            }

            // Subscribe passive VU meter on default audio source, verify attach & clean removal.
            bridge
                .subscribe_meter(
                    "verify_vu".into(),
                    PwNodeRef::Name("@DEFAULT_AUDIO_SOURCE@".into()),
                    30.0,
                )
                .await
                .expect("subscribe_meter");
            tokio::time::sleep(Duration::from_millis(350)).await;

            let nodes_during = bridge.list_nodes(None).await.expect("list_nodes during meter");
            assert!(
                nodes_during.iter().any(|n| n.name == "expd-meter-verify_vu"),
                "expected expd-meter-verify_vu node while subscribed"
            );

            bridge.unsubscribe_meter("verify_vu".into());
            tokio::time::sleep(Duration::from_millis(250)).await;

            let nodes_after = bridge.list_nodes(None).await.expect("list_nodes after unsubscribe");
            assert!(
                !nodes_after.iter().any(|n| n.name == "expd-meter-verify_vu"),
                "expected expd-meter-verify_vu node to disappear after unsubscribe"
            );
            let _ = readings.lock().unwrap().len();
        });
    }
}
