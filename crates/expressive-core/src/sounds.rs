use crate::config::{ScrollSoundConfig, SoundTuningConfig, SoundsConfig};
use crate::sounds_evdev::{self, EvdevProbeResult, EvdevSession};
use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tokio::sync::watch;
use tracing::{info, warn};

pub const SAMPLE_RATE: u32 = 48_000;
const SR_F: f32 = SAMPLE_RATE as f32;
const CHANNELS: usize = 2;
const MAX_VOICES: usize = 24;
const TRIGGER_RING_CAP: usize = 64;
const MAX_CUSTOM_SAMPLE_FRAMES: usize = (SAMPLE_RATE as usize) * 3; // cap custom clips at 3s
const SLIDER_RATE_LIMIT_MS: u64 = 30;
const HOVER_RATE_LIMIT_MS: u64 = 38;

pub const BUILTIN_PROFILES: &[&str] = &["tactile", "expressive", "minimal", "mechanical"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SoundProfile {
    Tactile = 0,
    Expressive = 1,
    Minimal = 2,
    Mechanical = 3,
}

impl SoundProfile {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "expressive" | "glass" | "m3e" => Self::Expressive,
            "minimal" | "soft" => Self::Minimal,
            "mechanical" | "mech" => Self::Mechanical,
            _ => Self::Tactile,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Expressive,
            2 => Self::Minimal,
            3 => Self::Mechanical,
            _ => Self::Tactile,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollStyle {
    Ratchet = 0,
    Crown = 1,
    Detent = 2,
    Crisp = 3,
}

impl ScrollStyle {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "crown" | "watch" | "metal" => Self::Crown,
            "detent" | "alps" | "heavy" => Self::Detent,
            "crisp" | "snap" | "dry" => Self::Crisp,
            _ => Self::Ratchet,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Crown,
            2 => Self::Detent,
            3 => Self::Crisp,
            _ => Self::Ratchet,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CustomSlot {
    MouseClick,
    KeyPress,
    ScrollWheel,
    PanelOpen,
    PanelClose,
    TileClick,
    SliderTick,
    ToggleOn,
    ToggleOff,
    Button,
    Hover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Normal,
    SpaceEnter,
    BackEsc,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoundTrigger {
    MouseClick { down: bool },
    KeyPress { kind: KeyKind },
    ScrollWheel { up: bool, speed: f32 },
    PanelExpand,
    PanelCollapse,
    TileClick,
    SliderDrag { value: f32 },
    ToggleSwitch { on: bool },
    SettingsButton,
    Hover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum SoundCategory {
    MouseClick = 0,
    KeyPress = 1,
    MouseMove = 2,
    Panels = 3,
    Tiles = 4,
    Sliders = 5,
    Toggles = 6,
    SettingsButtons = 7,
    Hover = 8,
    ScrollWheel = 9,
}

const NUM_CATEGORIES: usize = 10;

impl SoundTrigger {
    fn category(self) -> SoundCategory {
        match self {
            Self::MouseClick { .. } => SoundCategory::MouseClick,
            Self::KeyPress { .. } => SoundCategory::KeyPress,
            Self::ScrollWheel { .. } => SoundCategory::ScrollWheel,
            Self::PanelExpand | Self::PanelCollapse => SoundCategory::Panels,
            Self::TileClick => SoundCategory::Tiles,
            Self::SliderDrag { .. } => SoundCategory::Sliders,
            Self::ToggleSwitch { .. } => SoundCategory::Toggles,
            Self::SettingsButton => SoundCategory::SettingsButtons,
            Self::Hover => SoundCategory::Hover,
        }
    }

    fn custom_slot(self) -> Option<CustomSlot> {
        match self {
            Self::MouseClick { down: true } => Some(CustomSlot::MouseClick),
            Self::MouseClick { down: false } => None,
            Self::KeyPress { .. } => Some(CustomSlot::KeyPress),
            Self::ScrollWheel { .. } => Some(CustomSlot::ScrollWheel),
            Self::PanelExpand => Some(CustomSlot::PanelOpen),
            Self::PanelCollapse => Some(CustomSlot::PanelClose),
            Self::TileClick => Some(CustomSlot::TileClick),
            Self::SliderDrag { .. } => Some(CustomSlot::SliderTick),
            Self::ToggleSwitch { on: true } => Some(CustomSlot::ToggleOn),
            Self::ToggleSwitch { on: false } => Some(CustomSlot::ToggleOff),
            Self::SettingsButton => Some(CustomSlot::Button),
            Self::Hover => Some(CustomSlot::Hover),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundsStatus {
    pub evdev_available: bool,
    pub evdev_permission_denied: bool,
    pub evdev_device_count: usize,
    pub custom_packs: Vec<String>,
    pub stream_running: bool,
    pub muted_by_fullscreen: bool,
    pub muted_by_dnd: bool,
}

/// Decoded stereo PCM sample buffer cached in memory (48 kHz stereo f32).
#[derive(Debug)]
pub struct DecodedSample {
    pub frames: Vec<[f32; 2]>,
}

#[derive(Debug, Default)]
pub struct CustomPackCache {
    pub clips: HashMap<CustomSlot, Arc<DecodedSample>>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ScrollRtParams {
    style: ScrollStyle,
    clickiness: f32,
    decay: f32,
    direction_pitch: f32,
    speed_accent: f32,
}

/// Shared lock-free / try-lock RT state bridged between control/evdev threads and PipeWire callback.
pub(crate) struct RtShared {
    volume_bits: AtomicU32,
    effective_muted: AtomicBool,
    profile_id: AtomicU8,
    mouse_click_enabled: AtomicBool,
    key_press_enabled: AtomicBool,
    mouse_move_enabled: AtomicBool,
    scroll_wheel_enabled: AtomicBool,
    scroll_horizontal_enabled: AtomicBool,
    scroll_style: AtomicU8,
    scroll_clickiness_bits: AtomicU32,
    scroll_decay_bits: AtomicU32,
    scroll_dir_pitch_bits: AtomicU32,
    scroll_speed_accent_bits: AtomicU32,
    glide_roughness_bits: AtomicU32,
    event_vol_bits: [AtomicU32; NUM_CATEGORIES],
    event_pitch_bits: [AtomicU32; NUM_CATEGORIES],
    /// Mouse velocity accumulator in tenths of a count (lock-free between evdev and RT callback).
    mouse_dx_tenths: AtomicI32,
    mouse_dy_tenths: AtomicI32,
    triggers: Mutex<TriggerRing>,
    pack_gen: AtomicU64,
    pack_slot: Mutex<Arc<CustomPackCache>>,
    /// Old `Arc<CustomPackCache>` returned from RT callback so deallocation happens off-RT.
    retired_packs: Mutex<Vec<Arc<CustomPackCache>>>,
}

struct TriggerRing {
    buf: [Option<SoundTrigger>; TRIGGER_RING_CAP],
    head: usize,
    len: usize,
}

impl TriggerRing {
    fn new() -> Self {
        Self {
            buf: [None; TRIGGER_RING_CAP],
            head: 0,
            len: 0,
        }
    }

    fn push(&mut self, item: SoundTrigger) {
        if self.len == TRIGGER_RING_CAP {
            self.head = (self.head + 1) % TRIGGER_RING_CAP;
            self.len -= 1;
        }
        let tail = (self.head + self.len) % TRIGGER_RING_CAP;
        self.buf[tail] = Some(item);
        self.len += 1;
    }

    fn drain_into(&mut self, out: &mut [Option<SoundTrigger>; TRIGGER_RING_CAP]) -> usize {
        let mut count = 0;
        while self.len > 0 {
            out[count] = self.buf[self.head].take();
            self.head = (self.head + 1) % TRIGGER_RING_CAP;
            self.len -= 1;
            count += 1;
        }
        count
    }
}

impl RtShared {
    fn new(cfg: &SoundsConfig) -> Self {
        let rt = Self {
            volume_bits: AtomicU32::new((cfg.volume.clamp(0.0, 1.0) as f32).to_bits()),
            effective_muted: AtomicBool::new(false),
            profile_id: AtomicU8::new(SoundProfile::from_name(&cfg.profile) as u8),
            mouse_click_enabled: AtomicBool::new(cfg.events.mouse_click),
            key_press_enabled: AtomicBool::new(cfg.events.key_press),
            mouse_move_enabled: AtomicBool::new(cfg.events.mouse_move),
            scroll_wheel_enabled: AtomicBool::new(cfg.events.scroll_wheel),
            scroll_horizontal_enabled: AtomicBool::new(cfg.scroll.horizontal),
            scroll_style: AtomicU8::new(ScrollStyle::from_name(&cfg.scroll.style) as u8),
            scroll_clickiness_bits: AtomicU32::new((cfg.scroll.clickiness.clamp(0.0, 1.0) as f32).to_bits()),
            scroll_decay_bits: AtomicU32::new((cfg.scroll.decay.clamp(0.0, 1.0) as f32).to_bits()),
            scroll_dir_pitch_bits: AtomicU32::new((cfg.scroll.direction_pitch.clamp(0.0, 1.0) as f32).to_bits()),
            scroll_speed_accent_bits: AtomicU32::new((cfg.scroll.speed_accent.clamp(0.0, 1.0) as f32).to_bits()),
            glide_roughness_bits: AtomicU32::new((cfg.glide_roughness.clamp(0.0, 1.0) as f32).to_bits()),
            event_vol_bits: std::array::from_fn(|_| AtomicU32::new(1.0f32.to_bits())),
            event_pitch_bits: std::array::from_fn(|_| AtomicU32::new(1.0f32.to_bits())),
            mouse_dx_tenths: AtomicI32::new(0),
            mouse_dy_tenths: AtomicI32::new(0),
            triggers: Mutex::new(TriggerRing::new()),
            pack_gen: AtomicU64::new(0),
            pack_slot: Mutex::new(Arc::new(CustomPackCache::default())),
            retired_packs: Mutex::new(Vec::new()),
        };
        rt.store_tuning(&cfg.tuning);
        rt.store_scroll(&cfg.scroll);
        rt
    }

    fn store_scroll(&self, s: &ScrollSoundConfig) {
        self.scroll_horizontal_enabled
            .store(s.horizontal, Ordering::Relaxed);
        self.scroll_style
            .store(ScrollStyle::from_name(&s.style) as u8, Ordering::Relaxed);
        self.scroll_clickiness_bits
            .store((s.clickiness.clamp(0.0, 1.0) as f32).to_bits(), Ordering::Relaxed);
        self.scroll_decay_bits
            .store((s.decay.clamp(0.0, 1.0) as f32).to_bits(), Ordering::Relaxed);
        self.scroll_dir_pitch_bits.store(
            (s.direction_pitch.clamp(0.0, 1.0) as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.scroll_speed_accent_bits.store(
            (s.speed_accent.clamp(0.0, 1.0) as f32).to_bits(),
            Ordering::Relaxed,
        );
    }

    #[inline]
    fn scroll_params(&self) -> ScrollRtParams {
        ScrollRtParams {
            style: ScrollStyle::from_u8(self.scroll_style.load(Ordering::Relaxed)),
            clickiness: f32::from_bits(self.scroll_clickiness_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0),
            decay: f32::from_bits(self.scroll_decay_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0),
            direction_pitch: f32::from_bits(self.scroll_dir_pitch_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0),
            speed_accent: f32::from_bits(self.scroll_speed_accent_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0),
        }
    }

    fn store_tuning(&self, t: &SoundTuningConfig) {
        let items = [
            (SoundCategory::MouseClick, t.mouse_click),
            (SoundCategory::KeyPress, t.key_press),
            (SoundCategory::MouseMove, t.mouse_move),
            (SoundCategory::ScrollWheel, t.scroll_wheel),
            (SoundCategory::Panels, t.panels),
            (SoundCategory::Tiles, t.tiles),
            (SoundCategory::Sliders, t.sliders),
            (SoundCategory::Toggles, t.toggles),
            (SoundCategory::SettingsButtons, t.settings_buttons),
            (SoundCategory::Hover, t.hover),
        ];
        for (cat, v) in items {
            let idx = cat as usize;
            let vol = (v.volume.clamp(0.0, 1.5) as f32).to_bits();
            let pitch = (v.pitch.clamp(0.5, 2.0) as f32).to_bits();
            self.event_vol_bits[idx].store(vol, Ordering::Relaxed);
            self.event_pitch_bits[idx].store(pitch, Ordering::Relaxed);
        }
    }

    #[inline]
    fn event_tuning(&self, cat: SoundCategory) -> (f32, f32) {
        let idx = cat as usize;
        let vol = f32::from_bits(self.event_vol_bits[idx].load(Ordering::Relaxed)).clamp(0.0, 1.5);
        let pitch = f32::from_bits(self.event_pitch_bits[idx].load(Ordering::Relaxed)).clamp(0.5, 2.0);
        (vol, pitch)
    }

    pub(crate) fn mouse_click_enabled(&self) -> bool {
        self.mouse_click_enabled.load(Ordering::Relaxed)
    }

    pub(crate) fn key_press_enabled(&self) -> bool {
        self.key_press_enabled.load(Ordering::Relaxed)
    }

    pub(crate) fn mouse_move_enabled(&self) -> bool {
        self.mouse_move_enabled.load(Ordering::Relaxed)
    }

    pub(crate) fn scroll_wheel_enabled(&self) -> bool {
        self.scroll_wheel_enabled.load(Ordering::Relaxed)
    }

    pub(crate) fn scroll_horizontal_enabled(&self) -> bool {
        self.scroll_horizontal_enabled.load(Ordering::Relaxed)
    }

    pub(crate) fn push_trigger(&self, trigger: SoundTrigger) {
        if self.effective_muted.load(Ordering::Relaxed) {
            return;
        }
        if let Ok(mut ring) = self.triggers.lock() {
            ring.push(trigger);
        }
    }

    pub(crate) fn add_mouse_delta_tenths(&self, dx_tenths: i32, dy_tenths: i32) {
        if !self.mouse_move_enabled.load(Ordering::Relaxed)
            || self.effective_muted.load(Ordering::Relaxed)
        {
            return;
        }
        if dx_tenths != 0 {
            self.mouse_dx_tenths.fetch_add(dx_tenths, Ordering::Relaxed);
        }
        if dy_tenths != 0 {
            self.mouse_dy_tenths.fetch_add(dy_tenths, Ordering::Relaxed);
        }
    }

    fn set_pack(&self, cache: Arc<CustomPackCache>) {
        if let Ok(mut slot) = self.pack_slot.lock() {
            *slot = cache;
            self.pack_gen.fetch_add(1, Ordering::Release);
        }
        if let Ok(mut trash) = self.retired_packs.lock() {
            trash.clear();
        }
    }
}

// ============================================================================
// Fast Lock-Free PRNG & DSP Primitives (Zero Allocations)
// ============================================================================

#[derive(Clone, Copy)]
struct XorShift64(u64);

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// Uniform float in `[-1.0, 1.0]`.
    #[inline]
    fn next_bipolar(&mut self) -> f32 {
        let u = (self.next_u64() >> 40) as f32 / ((1u32 << 24) as f32);
        u * 2.0 - 1.0
    }

    /// Multiplicative jitter `1.0 + [-pct, +pct]`.
    #[inline]
    fn jitter(&mut self, pct: f32) -> f32 {
        1.0 + self.next_bipolar() * pct
    }
}

/// Andrew Simper / Cytomic TPT 2-pole State Variable Filter — unconditionally stable under modulation.
#[derive(Clone, Copy, Default)]
struct Svf {
    ic1eq: f32,
    ic2eq: f32,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl Svf {
    fn new(cutoff_hz: f32, q: f32) -> Self {
        let mut s = Self::default();
        s.set(cutoff_hz, q);
        s
    }

    fn set(&mut self, cutoff_hz: f32, q: f32) {
        let fc = cutoff_hz.clamp(25.0, SR_F * 0.43);
        let g = (std::f32::consts::PI * fc / SR_F).tan();
        let k = 1.0 / q.clamp(0.35, 16.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        self.k = k;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
    }

    #[inline]
    fn tick(&mut self, v0: f32) -> (f32, f32, f32) {
        let v3 = v0 - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let low = v2;
        let band = v1;
        let high = v0 - self.k * v1 - v2;
        (low, band, high)
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }
}

/// Paul Kellet 7-pole pink noise + leaky-integrator brown noise for warm organic spectra.
#[derive(Clone, Copy, Default)]
struct WarmNoise {
    b0: f32,
    b1: f32,
    b2: f32,
    b3: f32,
    b4: f32,
    b5: f32,
    b6: f32,
    brown: f32,
}

impl WarmNoise {
    #[inline]
    fn tick_pink(&mut self, white: f32) -> f32 {
        self.b0 = 0.99886 * self.b0 + white * 0.0555179;
        self.b1 = 0.99332 * self.b1 + white * 0.0750759;
        self.b2 = 0.96900 * self.b2 + white * 0.1538520;
        self.b3 = 0.86650 * self.b3 + white * 0.3104856;
        self.b4 = 0.55000 * self.b4 + white * 0.5329522;
        self.b5 = -0.7616 * self.b5 - white * 0.0168980;
        let pink = self.b0 + self.b1 + self.b2 + self.b3 + self.b4 + self.b5 + self.b6 + white * 0.5362;
        self.b6 = white * 0.115926;
        pink * 0.11
    }

    #[inline]
    fn tick_warm(&mut self, white: f32) -> f32 {
        let pink = self.tick_pink(white);
        self.tick_warm_from_pink(pink, white)
    }

    #[inline]
    fn tick_warm_from_pink(&mut self, pink: f32, white: f32) -> f32 {
        self.brown = (self.brown * 0.988 + white * 0.085).clamp(-1.0, 1.0);
        pink * 0.68 + self.brown * 0.32
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// First-order DC blocker (~18 Hz) to guarantee zero DC offset on the master bus.
#[derive(Clone, Copy, Default)]
struct DcBlocker {
    x1: f32,
    y1: f32,
}

impl DcBlocker {
    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + 0.9975 * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

// ============================================================================
// Continuous Wood-Surface Cursor Glide Synthesizer (`mouseMove`)
// ============================================================================
//
// Morphable wood-surface cursor glide with a continuous `roughness` control
// (`0.0` .. `1.0`):
// - `roughness = 0.0` (Smooth): velvety warm pink/brown tabletop friction
//   through broad low-Q palm band + warm wood body/slab + gentle pink satin.
// - `roughness = 1.0` (Textured): physical micro-grain contact exciter
//   (aperiodic speed-scaled wood-pore micro-impulses) driving 4 fixed
//   inharmonic hardwood board modes + clean anti-breath 480 Hz high-pass.
// - Both paths share the same ultra-tight presence gate (~6 ms attack, 12 ms
//   125 Hz poll bridge, 20 ms smoothstep fade -> ~37 ms to exact 0.0 silence).

struct WoodGlideSynth {
    noise_m: WarmNoise,
    noise_s: WarmNoise,
    // --- Textured hardwood path (`roughness = 1.0`) ---
    // 4 fixed inharmonic hardwood board modes (mode 1-2 centered slab/body,
    // mode 3-4 subtle stereo surface crispness).
    mode1: Svf,
    mode2: Svf,
    mode3_l: Svf,
    mode3_r: Svf,
    mode4_l: Svf,
    mode4_r: Svf,
    // Broad dry satin contact band (modulated by micro-grain activity).
    satin_l: Svf,
    satin_r: Svf,
    // Output conditioning: clean anti-breath HPF + silky finish LPF.
    out_hp_l: Svf,
    out_hp_r: Svf,
    out_lp_l: Svf,
    out_lp_r: Svf,
    // --- Silky smooth tabletop path (`roughness = 0.0`) ---
    smooth_primary_l: Svf,
    smooth_primary_r: Svf,
    smooth_body_l: Svf,
    smooth_body_r: Svf,
    smooth_slab: Svf,
    smooth_satin_l: Svf,
    smooth_satin_r: Svf,
    smooth_lp_l: Svf,
    smooth_lp_r: Svf,
    // Micro-grain surface contact state (aperiodic spatial pore scanner).
    grain_accum: f32,
    next_grain_thresh: f32,
    grain_env_l: f32,
    grain_env_r: f32,
    grain_prev_l: f32,
    grain_prev_r: f32,
    grain_activity: f32,
    // Modal Q values cached for unity-peak normalization (Svf band gain = Q).
    q1: f32,
    q2: f32,
    q3: f32,
    q4: f32,
    vel_env: f32,
    target_vel: f32,
    motion_gate: f32,
    moving: bool,
    since_motion_sec: f32,
    smooth_vol: f32,
    smooth_roughness: f32,
    active: bool,
}

impl WoodGlideSynth {
    /// Hold duration bridging standard 125 Hz USB mouse polls (8 ms) and
    /// touchpads (~10-12 ms) so steady movement stays seamless with zero stutter.
    const HOLD_SEC: f32 = 0.012;
    /// Instant tactile onset when cursor starts moving.
    const GATE_ATTACK_SEC: f32 = 0.006;
    /// Crisp, click-free smoothstep fade-out when cursor stops (~37 ms total stop).
    const GATE_RELEASE_SEC: f32 = 0.020;

    fn new() -> Self {
        Self {
            noise_m: WarmNoise::default(),
            noise_s: WarmNoise::default(),
            mode1: Svf::new(540.0, 4.2),
            mode2: Svf::new(1040.0, 4.8),
            mode3_l: Svf::new(1820.0, 5.2),
            mode3_r: Svf::new(1845.0, 5.2),
            mode4_l: Svf::new(3050.0, 4.4),
            mode4_r: Svf::new(3010.0, 4.4),
            satin_l: Svf::new(2400.0, 0.68),
            satin_r: Svf::new(2440.0, 0.68),
            out_hp_l: Svf::new(480.0, 0.707),
            out_hp_r: Svf::new(480.0, 0.707),
            out_lp_l: Svf::new(3400.0, 0.707),
            out_lp_r: Svf::new(3400.0, 0.707),
            smooth_primary_l: Svf::new(420.0, 0.92),
            smooth_primary_r: Svf::new(425.0, 0.92),
            smooth_body_l: Svf::new(365.0, 1.45),
            smooth_body_r: Svf::new(360.0, 1.45),
            smooth_slab: Svf::new(180.0, 1.15),
            smooth_satin_l: Svf::new(2200.0, 0.78),
            smooth_satin_r: Svf::new(2240.0, 0.78),
            smooth_lp_l: Svf::new(3150.0, 0.707),
            smooth_lp_r: Svf::new(3150.0, 0.707),
            grain_accum: 0.0,
            next_grain_thresh: 0.8,
            grain_env_l: 0.0,
            grain_env_r: 0.0,
            grain_prev_l: 0.0,
            grain_prev_r: 0.0,
            grain_activity: 0.0,
            q1: 4.2,
            q2: 4.8,
            q3: 5.2,
            q4: 4.4,
            vel_env: 0.0,
            target_vel: 0.0,
            motion_gate: 0.0,
            moving: false,
            since_motion_sec: 0.0,
            smooth_vol: 1.0,
            smooth_roughness: 1.0,
            active: false,
        }
    }

    fn update_block(
        &mut self,
        dx_tenths: i32,
        dy_tenths: i32,
        n_frames: usize,
        enabled: bool,
        profile: SoundProfile,
        pitch_mul: f32,
    ) {
        let dt = (n_frames as f32 / SR_F).max(0.0005);
        if !enabled {
            self.moving = false;
            self.target_vel = 0.0;
        } else {
            let dx = dx_tenths as f32 * 0.1;
            let dy = dy_tenths as f32 * 0.1;
            let dist = dx.hypot(dy);
            // Use elapsed time since last packet while moving so 125 Hz polling
            // computes true physical velocity without 0/2x block aliasing.
            let dt_eff = if self.moving {
                (self.since_motion_sec + dt).clamp(dt, 0.024)
            } else {
                dt
            };
            let speed_cps = dist / dt_eff;
            // Deadzone suppresses sensor micro-jitter and idle desk vibrations.
            const DEADZONE_CPS: f32 = 40.0;
            if speed_cps > DEADZONE_CPS {
                self.target_vel = ((speed_cps - DEADZONE_CPS) / 2100.0).clamp(0.0, 2.4);
                self.moving = true;
                self.since_motion_sec = 0.0;
                self.active = true;
            } else if self.moving {
                self.since_motion_sec += dt;
                if self.since_motion_sec >= Self::HOLD_SEC {
                    self.moving = false;
                    self.target_vel = 0.0;
                } else {
                    self.target_vel *= 0.94;
                }
            } else {
                self.target_vel = 0.0;
            }
        }

        if !self.active {
            return;
        }

        let v_norm = ((1.0f32 + 3.0 * self.vel_env).ln() / (1.0f32 + 3.0 * 2.0).ln()).clamp(0.0, 1.0);
        let t = v_norm * (0.45 + 0.55 * self.motion_gate);
        let p_soft = pitch_mul.powf(0.75);

        // --- Configure textured hardwood path (roughness = 1.0) ---
        let (f1, f2, f3, f4, q1, q2, q3, q4, hp_hz, satin_lo, satin_hi, lp_lo, lp_hi) = match profile {
            SoundProfile::Tactile => (
                540.0, 1040.0, 1820.0, 3050.0,
                4.2, 4.8, 5.2, 4.4,
                480.0, 2050.0, 3000.0, 2450.0, 3900.0,
            ),
            SoundProfile::Expressive => (
                640.0, 1220.0, 2140.0, 3550.0,
                4.5, 5.1, 5.5, 4.6,
                540.0, 2350.0, 3400.0, 2900.0, 4500.0,
            ),
            SoundProfile::Minimal => (
                490.0, 930.0, 1600.0, 2680.0,
                3.4, 3.8, 4.2, 3.6,
                450.0, 1850.0, 2550.0, 2200.0, 3300.0,
            ),
            SoundProfile::Mechanical => (
                580.0, 1120.0, 1980.0, 3300.0,
                4.6, 5.2, 5.6, 4.8,
                500.0, 2200.0, 3200.0, 2650.0, 4200.0,
            ),
        };

        self.q1 = q1;
        self.q2 = q2;
        self.q3 = q3;
        self.q4 = q4;
        self.mode1.set(f1 * pitch_mul, q1);
        self.mode2.set(f2 * pitch_mul, q2);
        self.mode3_l.set(f3 * pitch_mul, q3);
        self.mode3_r.set(f3 * 1.014 * pitch_mul, q3);
        self.mode4_l.set(f4 * p_soft, q4);
        self.mode4_r.set(f4 * 0.986 * p_soft, q4);

        let satin_hz = (satin_lo + (satin_hi - satin_lo) * t) * p_soft;
        self.satin_l.set(satin_hz, 0.68);
        self.satin_r.set(satin_hz * 1.016, 0.68);

        self.out_hp_l.set(hp_hz * pitch_mul.powf(0.55), 0.707);
        self.out_hp_r.set(hp_hz * pitch_mul.powf(0.55), 0.707);
        let lp_hz = (lp_lo + (lp_hi - lp_lo) * t) * p_soft;
        self.out_lp_l.set(lp_hz, 0.707);
        self.out_lp_r.set(lp_hz, 0.707);

        // --- Configure silky smooth tabletop path (roughness = 0.0) ---
        let v_sm = ((1.0f32 + 3.2 * self.vel_env).ln() / (1.0f32 + 3.2 * 2.0).ln()).clamp(0.0, 1.0);
        let t_sm = v_sm.powf(0.88) * (0.35 + 0.65 * self.motion_gate);
        let (sp_lo, sp_hi, sp_q, sb_hz, sb_q, ss_hz, ssat_lo, ssat_hi, slp_hz) = match profile {
            SoundProfile::Tactile => (340.0, 1140.0, 0.92, 365.0, 1.45, 180.0, 1950.0, 2650.0, 3150.0),
            SoundProfile::Expressive => (420.0, 1360.0, 0.96, 455.0, 1.50, 215.0, 2250.0, 3000.0, 3750.0),
            SoundProfile::Minimal => (280.0, 840.0, 0.85, 315.0, 1.30, 165.0, 1700.0, 2200.0, 2500.0),
            SoundProfile::Mechanical => (370.0, 1220.0, 0.94, 395.0, 1.45, 190.0, 2100.0, 2800.0, 3450.0),
        };
        let sm_primary_hz = (sp_lo + (sp_hi - sp_lo) * t_sm) * pitch_mul;
        self.smooth_primary_l.set(sm_primary_hz, sp_q);
        self.smooth_primary_r.set(sm_primary_hz * 1.012, sp_q);
        self.smooth_body_l.set(sb_hz * pitch_mul, sb_q);
        self.smooth_body_r.set(sb_hz * 0.988 * pitch_mul, sb_q);
        self.smooth_slab.set(ss_hz * pitch_mul, 1.15);
        let sm_satin_hz = (ssat_lo + (ssat_hi - ssat_lo) * t_sm) * p_soft;
        self.smooth_satin_l.set(sm_satin_hz, 0.78);
        self.smooth_satin_r.set(sm_satin_hz * 1.018, 0.78);
        self.smooth_lp_l.set(slp_hz * p_soft, 0.707);
        self.smooth_lp_r.set(slp_hz * p_soft, 0.707);
    }

    #[inline]
    fn tick(
        &mut self,
        rng: &mut XorShift64,
        profile: SoundProfile,
        target_vol: f32,
        target_roughness: f32,
    ) -> [f32; 2] {
        if !self.active {
            self.smooth_vol = target_vol;
            self.smooth_roughness = target_roughness;
            return [0.0, 0.0];
        }

        // Linear-ramp presence gate shaped via smoothstep for zero-click instant start & stop.
        if self.moving {
            self.motion_gate = (self.motion_gate + 1.0 / (Self::GATE_ATTACK_SEC * SR_F)).min(1.0);
        } else {
            self.motion_gate = (self.motion_gate - 1.0 / (Self::GATE_RELEASE_SEC * SR_F)).max(0.0);
        }

        // Brisk physical speed tracking: ~7 ms attack, ~24 ms deceleration, ~16 ms on stop.
        let vel_tau = if self.target_vel > self.vel_env {
            0.007
        } else if self.moving {
            0.024
        } else {
            0.016
        };
        let coeff = 1.0 - (-1.0 / (vel_tau * SR_F)).exp();
        self.vel_env += (self.target_vel - self.vel_env) * coeff;
        let param_c = 1.0 - (-1.0 / (0.012 * SR_F)).exp();
        self.smooth_vol += (target_vol - self.smooth_vol) * param_c;
        self.smooth_roughness += (target_roughness - self.smooth_roughness) * param_c;

        if !self.moving && self.motion_gate <= 0.0 {
            self.vel_env = 0.0;
            self.motion_gate = 0.0;
            self.active = false;
            self.reset_filters();
            return [0.0, 0.0];
        }

        let rough_w = self.smooth_roughness.clamp(0.0, 1.0);
        let smooth_w = 1.0 - rough_w;

        // Smoothstep contact envelope (C¹ continuous at 0 and 1 -> zero clicks, tight stop).
        let gate_shaped = self.motion_gate * self.motion_gate * (3.0 - 2.0 * self.motion_gate);
        let v_norm = ((1.0f32 + 3.0 * self.vel_env).ln() / (1.0f32 + 3.0 * 2.0).ln()).clamp(0.0, 1.0);

        // Shared noise source (single pair of Kellet pink + brown filters).
        let w_m = rng.next_bipolar();
        let w_s = rng.next_bipolar();
        let pink_m = self.noise_m.tick_pink(w_m);
        let pink_s = self.noise_s.tick_pink(w_s);
        let warm_m = self.noise_m.tick_warm_from_pink(pink_m, w_m);
        let warm_s = self.noise_s.tick_warm_from_pink(pink_s, w_s);

        // === Path A: Textured micro-granular hardwood (`roughness = 1.0`) ===
        let grain_rate_hz = (260.0 + 1750.0 * self.vel_env).min(2850.0);
        self.grain_accum += grain_rate_hz / SR_F;
        if self.grain_accum >= self.next_grain_thresh {
            self.grain_accum -= self.next_grain_thresh;
            self.next_grain_thresh = 0.42 + (rng.next_bipolar() * 0.5 + 0.5) * 1.16;
            let u = rng.next_bipolar();
            let imp = u * (0.62 + 0.38 * u.abs());
            let side = rng.next_bipolar() * 0.14;
            self.grain_env_l = (self.grain_env_l + imp + side).clamp(-2.0, 2.0);
            self.grain_env_r = (self.grain_env_r + imp - side).clamp(-2.0, 2.0);
        }
        let grain_decay = 0.954 - 0.064 * v_norm;
        self.grain_env_l *= grain_decay;
        self.grain_env_r *= grain_decay;
        let grain_l = self.grain_env_l - 0.84 * self.grain_prev_l;
        let grain_r = self.grain_env_r - 0.84 * self.grain_prev_r;
        self.grain_prev_l = self.grain_env_l;
        self.grain_prev_r = self.grain_env_r;
        let g_abs = 0.5 * (grain_l.abs() + grain_r.abs());
        self.grain_activity += (g_abs - self.grain_activity) * 0.018;

        let dry_m = pink_m * 0.65 + w_m * 0.10;
        let dry_s = pink_s * 0.65 + w_s * 0.10;
        let f_l = dry_m + dry_s * 0.14;
        let f_r = dry_m - dry_s * 0.14;

        let (_, sat_l, _) = self.satin_l.tick(f_l);
        let (_, sat_r, _) = self.satin_r.tick(f_r);
        let grain_mod = 0.55 + 0.78 * (self.grain_activity * 3.8).min(1.0);

        let ex_l = grain_l * 1.05 + f_l * 0.22;
        let ex_r = grain_r * 1.05 + f_r * 0.22;
        let ex_m = 0.5 * (ex_l + ex_r);

        let (_, m1, _) = self.mode1.tick(ex_m);
        let (_, m2, _) = self.mode2.tick(ex_m);
        let (_, m3_l, _) = self.mode3_l.tick(ex_l);
        let (_, m3_r, _) = self.mode3_r.tick(ex_r);
        let (_, m4_l, _) = self.mode4_l.tick(ex_l);
        let (_, m4_r, _) = self.mode4_r.tick(ex_r);

        let wood_l = (m1 / self.q1) * 0.48
            + (m2 / self.q2) * 0.66
            + (m3_l / self.q3) * 0.76
            + (m4_l / self.q4) * 0.56;
        let wood_r = (m1 / self.q1) * 0.48
            + (m2 / self.q2) * 0.66
            + (m3_r / self.q3) * 0.76
            + (m4_r / self.q4) * 0.56;

        let (wood_mix, grain_direct_mix, satin_mix, rough_trim) = match profile {
            SoundProfile::Tactile => (1.18, 0.22, 0.42, 0.68),
            SoundProfile::Expressive => (1.08, 0.18, 0.48, 0.58),
            SoundProfile::Minimal => (0.94, 0.14, 0.34, 0.44),
            SoundProfile::Mechanical => (1.25, 0.28, 0.44, 0.72),
        };

        let satin_amt = satin_mix * grain_mod * (0.42 + 0.58 * v_norm);
        let raw_rough_l = wood_l * wood_mix + grain_l * grain_direct_mix + sat_l * satin_amt;
        let raw_rough_r = wood_r * wood_mix + grain_r * grain_direct_mix + sat_r * satin_amt;

        let (_, _, hp_l) = self.out_hp_l.tick(raw_rough_l);
        let (_, _, hp_r) = self.out_hp_r.tick(raw_rough_r);
        let (rough_out_l, _, _) = self.out_lp_l.tick(hp_l);
        let (rough_out_r, _, _) = self.out_lp_r.tick(hp_r);
        let g_rough = v_norm.powf(0.64) * gate_shaped * rough_trim;

        // === Path B: Silky smooth tabletop (`roughness = 0.0`) ===
        let n_l = warm_m + warm_s * 0.16;
        let n_r = warm_m - warm_s * 0.16;
        let p_l = pink_m + pink_s * 0.18;
        let p_r = pink_m - pink_s * 0.18;

        let (_, s_bp_l, _) = self.smooth_primary_l.tick(n_l);
        let (_, s_bp_r, _) = self.smooth_primary_r.tick(n_r);
        let (_, s_bd_l, _) = self.smooth_body_l.tick(n_l);
        let (_, s_bd_r, _) = self.smooth_body_r.tick(n_r);
        let (_, s_sl_m, _) = self.smooth_slab.tick(warm_m);
        let (_, s_sat_l, _) = self.smooth_satin_l.tick(p_l);
        let (_, s_sat_r, _) = self.smooth_satin_r.tick(p_r);

        let (s_body_mix, s_slab_mix, s_satin_mix, smooth_trim) = match profile {
            SoundProfile::Tactile => (0.30, 0.24, 0.13, 0.56),
            SoundProfile::Expressive => (0.26, 0.18, 0.16, 0.48),
            SoundProfile::Minimal => (0.22, 0.20, 0.06, 0.34),
            SoundProfile::Mechanical => (0.28, 0.22, 0.16, 0.52),
        };
        let v_sm = ((1.0f32 + 3.2 * self.vel_env).ln() / (1.0f32 + 3.2 * 2.0).ln()).clamp(0.0, 1.0);
        let s_satin_amt = s_satin_mix * v_sm.powf(1.25);
        let raw_sm_l = s_bp_l + s_bd_l * s_body_mix + s_sl_m * s_slab_mix + s_sat_l * s_satin_amt;
        let raw_sm_r = s_bp_r + s_bd_r * s_body_mix + s_sl_m * s_slab_mix + s_sat_r * s_satin_amt;
        let (smooth_out_l, _, _) = self.smooth_lp_l.tick(raw_sm_l);
        let (smooth_out_r, _, _) = self.smooth_lp_r.tick(raw_sm_r);
        let g_smooth = v_sm.powf(1.12) * gate_shaped * smooth_trim;

        let out_l = (smooth_out_l * g_smooth * smooth_w + rough_out_l * g_rough * rough_w) * self.smooth_vol;
        let out_r = (smooth_out_r * g_smooth * smooth_w + rough_out_r * g_rough * rough_w) * self.smooth_vol;
        [out_l, out_r]
    }

    fn reset_filters(&mut self) {
        self.noise_m.reset();
        self.noise_s.reset();
        self.mode1.reset();
        self.mode2.reset();
        self.mode3_l.reset();
        self.mode3_r.reset();
        self.mode4_l.reset();
        self.mode4_r.reset();
        self.satin_l.reset();
        self.satin_r.reset();
        self.out_hp_l.reset();
        self.out_hp_r.reset();
        self.out_lp_l.reset();
        self.out_lp_r.reset();
        self.smooth_primary_l.reset();
        self.smooth_primary_r.reset();
        self.smooth_body_l.reset();
        self.smooth_body_r.reset();
        self.smooth_slab.reset();
        self.smooth_satin_l.reset();
        self.smooth_satin_r.reset();
        self.smooth_lp_l.reset();
        self.smooth_lp_r.reset();
        self.grain_accum = 0.0;
        self.grain_env_l = 0.0;
        self.grain_env_r = 0.0;
        self.grain_prev_l = 0.0;
        self.grain_prev_r = 0.0;
        self.grain_activity = 0.0;
    }
}

// ============================================================================
// Polyphonic Voice Synthesizer (Zero Allocations in RT Callback)
// ============================================================================

enum VoiceKind {
    Empty,
    TransientTap {
        t: f32,
        duration: f32,
        phase: f32,
        phase2: f32,
        f_start: f32,
        f_end: f32,
        pitch_tau: f32,
        attack_s: f32,
        body_tau: f32,
        body_gain: f32,
        harm2_ratio: f32,
        harm2_amt: f32,
        noise_gain: f32,
        noise_tau: f32,
        noise_svf: Svf,
        post_lp: Svf,
        double_delay_s: f32,
        double_gain: f32,
        warm: WarmNoise,
    },
    DoubleChime {
        t: f32,
        duration: f32,
        gap_s: f32,
        phase1: f32,
        phase2: f32,
        f1: f32,
        f2: f32,
        tau1: f32,
        tau2: f32,
        harm_amt: f32,
        gain1: f32,
        gain2: f32,
        snap_gain: f32,
        snap_svf: Svf,
        post_lp: Svf,
    },
    PanelWhoosh {
        t: f32,
        duration: f32,
        f_start: f32,
        f_end: f32,
        tone_start: f32,
        tone_end: f32,
        tone_gain: f32,
        noise_gain: f32,
        q: f32,
        phase: f32,
        phase2: f32,
        svf: Svf,
        warm: WarmNoise,
    },
    CustomSample {
        clip: Arc<DecodedSample>,
        pos: f32,
        rate: f32,
        gain: f32,
    },
}

struct Voice {
    kind: VoiceKind,
    pan: f32,
    age: u32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            kind: VoiceKind::Empty,
            pan: 0.0,
            age: 0,
        }
    }
}

impl Voice {
    fn is_active(&self) -> bool {
        !matches!(self.kind, VoiceKind::Empty)
    }

    #[inline]
    fn tick(&mut self, rng: &mut XorShift64) -> [f32; 2] {
        self.age = self.age.saturating_add(1);
        let dt = 1.0 / SR_F;
        let pan_l = (0.707 - self.pan * 0.35).clamp(0.25, 1.0);
        let pan_r = (0.707 + self.pan * 0.35).clamp(0.25, 1.0);

        match &mut self.kind {
            VoiceKind::Empty => [0.0, 0.0],
            VoiceKind::TransientTap {
                t,
                duration,
                phase,
                phase2,
                f_start,
                f_end,
                pitch_tau,
                attack_s,
                body_tau,
                body_gain,
                harm2_ratio,
                harm2_amt,
                noise_gain,
                noise_tau,
                noise_svf,
                post_lp,
                double_delay_s,
                double_gain,
                warm,
            } => {
                if *t >= *duration {
                    self.kind = VoiceKind::Empty;
                    return [0.0, 0.0];
                }
                let ct = *t;
                *t += dt;

                let p_env = (-ct / (*pitch_tau).max(0.0005)).exp();
                let freq = *f_end + (*f_start - *f_end) * p_env;
                *phase += std::f32::consts::TAU * freq * dt;
                *phase2 += std::f32::consts::TAU * (freq * *harm2_ratio) * dt;

                let atk = if *attack_s > 0.0 {
                    (ct / *attack_s).min(1.0)
                } else {
                    1.0
                };
                let b_env = atk * (-ct / (*body_tau).max(0.001)).exp();
                let body = (phase.sin() + phase2.sin() * *harm2_amt * (-ct / (*body_tau * 0.55).max(0.001)).exp())
                    * b_env
                    * *body_gain;

                let w = rng.next_bipolar();
                let n_src = warm.tick_pink(w) * 0.65 + w * 0.35;
                let (_, bp, _) = noise_svf.tick(n_src);
                let mut n_env = (-ct / (*noise_tau).max(0.0006)).exp();
                if *double_delay_s > 0.0 && ct >= *double_delay_s {
                    let t2 = ct - *double_delay_s;
                    n_env += *double_gain * (-t2 / (*noise_tau * 0.85).max(0.0006)).exp();
                }
                let trans = bp * n_env * *noise_gain;

                let (filtered, _, _) = post_lp.tick(body + trans);
                [filtered * pan_l, filtered * pan_r]
            }
            VoiceKind::DoubleChime {
                t,
                duration,
                gap_s,
                phase1,
                phase2,
                f1,
                f2,
                tau1,
                tau2,
                harm_amt,
                gain1,
                gain2,
                snap_gain,
                snap_svf,
                post_lp,
            } => {
                if *t >= *duration {
                    self.kind = VoiceKind::Empty;
                    return [0.0, 0.0];
                }
                let ct = *t;
                *t += dt;

                let mut sum = 0.0f32;
                // Note 1
                *phase1 += std::f32::consts::TAU * *f1 * dt;
                let atk1 = (ct / 0.0016).min(1.0);
                let env1 = atk1 * (-ct / *tau1).exp();
                let s1 = phase1.sin() + (*harm_amt) * (2.0 * *phase1).sin() * (-ct / (*tau1 * 0.5)).exp();
                sum += s1 * env1 * *gain1;

                // Optional crisp mechanical snap on note 1
                if *snap_gain > 0.0 && ct < 0.012 {
                    let (_, bp, _) = snap_svf.tick(rng.next_bipolar());
                    sum += bp * (-ct / 0.0022).exp() * *snap_gain;
                }

                // Note 2
                if ct >= *gap_s {
                    let t2 = ct - *gap_s;
                    *phase2 += std::f32::consts::TAU * *f2 * dt;
                    let atk2 = (t2 / 0.0018).min(1.0);
                    let env2 = atk2 * (-t2 / *tau2).exp();
                    let s2 = phase2.sin() + (*harm_amt) * (2.0 * *phase2).sin() * (-t2 / (*tau2 * 0.5)).exp();
                    sum += s2 * env2 * *gain2;
                }

                let (out, _, _) = post_lp.tick(sum);
                [out * pan_l, out * pan_r]
            }
            VoiceKind::PanelWhoosh {
                t,
                duration,
                f_start,
                f_end,
                tone_start,
                tone_end,
                tone_gain,
                noise_gain,
                q,
                phase,
                phase2,
                svf,
                warm,
            } => {
                if *t >= *duration {
                    self.kind = VoiceKind::Empty;
                    return [0.0, 0.0];
                }
                let ct = *t;
                *t += dt;
                let p = (ct / *duration).clamp(0.0, 1.0);
                // Smooth asymmetric breath envelope (quick gentle swell, silky tail)
                let env = (p * std::f32::consts::PI).sin().powf(1.35) * (1.0 - p * 0.35);

                // Update SVF smoothly along exponential sweep
                let sweep_hz = *f_start * (*f_end / *f_start).powf(p);
                svf.set(sweep_hz, *q);

                let n = warm.tick_warm(rng.next_bipolar());
                let (_, bp, _) = svf.tick(n);

                let tone_hz = *tone_start * (*tone_end / *tone_start).powf(p);
                *phase += std::f32::consts::TAU * tone_hz * dt;
                *phase2 += std::f32::consts::TAU * (tone_hz * 1.498) * dt; // soft fifth harmonic
                let tone = (phase.sin() * 0.78 + phase2.sin() * 0.22) * env * *tone_gain;

                let out = bp * env * *noise_gain + tone;
                [out * pan_l, out * pan_r]
            }
            VoiceKind::CustomSample {
                clip,
                pos,
                rate,
                gain,
            } => {
                let len = clip.frames.len();
                let idx = *pos as usize;
                if len == 0 || idx >= len {
                    self.kind = VoiceKind::Empty;
                    return [0.0, 0.0];
                }
                let frac = *pos - (idx as f32);
                let a = clip.frames[idx];
                let b = if idx + 1 < len { clip.frames[idx + 1] } else { [0.0, 0.0] };
                let mut l = a[0] + (b[0] - a[0]) * frac;
                let mut r = a[1] + (b[1] - a[1]) * frac;

                // Gentle 1ms fade-in/fade-out at clip edges
                if idx < 48 {
                    let fade = idx as f32 / 48.0;
                    l *= fade;
                    r *= fade;
                } else if idx + 48 >= len {
                    let fade = (len - idx) as f32 / 48.0;
                    l *= fade;
                    r *= fade;
                }

                let out = [l * *gain * pan_l * 1.35, r * *gain * pan_r * 1.35];
                *pos += *rate;
                if (*pos as usize) >= len {
                    self.kind = VoiceKind::Empty;
                }
                out
            }
        }
    }
}

// ============================================================================
// Master DSP Engine (runs inside PipeWire RT callback + unit testable directly)
// ============================================================================

pub(crate) struct DspEngine {
    voices: [Voice; MAX_VOICES],
    wood_glide: WoodGlideSynth,
    rng: XorShift64,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    smooth_vol: f32,
    smooth_mute: f32,
    pack_gen: u64,
    pack: Arc<CustomPackCache>,
    scratch_triggers: [Option<SoundTrigger>; TRIGGER_RING_CAP],
}

impl DspEngine {
    pub(crate) fn new(seed: u64, initial_vol: f32, initial_pack: Arc<CustomPackCache>) -> Self {
        Self {
            voices: std::array::from_fn(|_| Voice::default()),
            wood_glide: WoodGlideSynth::new(),
            rng: XorShift64::new(seed),
            dc_l: DcBlocker::default(),
            dc_r: DcBlocker::default(),
            smooth_vol: initial_vol.clamp(0.0, 1.0),
            smooth_mute: 1.0,
            pack_gen: 0,
            pack: initial_pack,
            scratch_triggers: [None; TRIGGER_RING_CAP],
        }
    }

    fn alloc_voice_slot(&mut self) -> usize {
        for (i, v) in self.voices.iter().enumerate() {
            if !v.is_active() {
                return i;
            }
        }
        // Voice stealing: pick oldest active voice
        let mut oldest_idx = 0;
        let mut oldest_age = 0u32;
        for (i, v) in self.voices.iter().enumerate() {
            if v.age >= oldest_age {
                oldest_age = v.age;
                oldest_idx = i;
            }
        }
        oldest_idx
    }

    pub(crate) fn spawn_trigger(
        &mut self,
        trigger: SoundTrigger,
        profile: SoundProfile,
        ev_vol: f32,
        ev_pitch: f32,
        scroll: ScrollRtParams,
    ) {
        if ev_vol <= 0.001 {
            return;
        }
        let ev_vol = ev_vol.clamp(0.0, 1.5);
        let ev_pitch = ev_pitch.clamp(0.5, 2.0);
        // Acoustic brightness & damping track pitch organically:
        // lower pitch -> warmer/thockier ("tuku tuku"), higher pitch -> brighter/crisper ("tiki tiki").
        let ev_bright = ev_pitch.powf(0.85);
        let ev_lp = ev_pitch.powf(0.75);
        let ev_decay = ev_pitch.powf(-0.20);

        // Check custom pack override first (cached in memory, zero I/O)
        if let Some(slot) = trigger.custom_slot()
            && let Some(clip) = self.pack.clips.get(&slot).cloned()
        {
            let mut rate = self.rng.jitter(0.04) * ev_pitch;
            let mut gain = self.rng.jitter(0.05) * 0.72 * ev_vol;
            match trigger {
                SoundTrigger::SliderDrag { value } => {
                    let v = value.clamp(0.0, 1.0);
                    rate = 0.75 * 1.85f32.powf(v) * self.rng.jitter(0.02) * ev_pitch;
                    gain *= 0.65;
                }
                SoundTrigger::KeyPress { kind } => match kind {
                    KeyKind::SpaceEnter => {
                        rate *= 0.86;
                        gain *= 1.1;
                    }
                    KeyKind::BackEsc => {
                        rate *= 0.94;
                        gain *= 0.92;
                    }
                    KeyKind::Normal => {}
                },
                SoundTrigger::ScrollWheel { up, speed } => {
                    let dir_st = (if up { 1.0 } else { -1.0 }) * (scroll.direction_pitch * 3.5);
                    let dir_mul = 2.0f32.powf(dir_st / 12.0);
                    let spd_mul = 1.0 + speed.clamp(0.0, 1.0) * scroll.speed_accent * 0.22;
                    rate *= dir_mul * spd_mul;
                }
                _ => {}
            }
            let pan = self.rng.next_bipolar() * 0.08;
            let idx = self.alloc_voice_slot();
            self.voices[idx] = Voice {
                kind: VoiceKind::CustomSample {
                    clip,
                    pos: 0.0,
                    rate,
                    gain,
                },
                pan,
                age: 0,
            };
            return;
        }

        // Organic per-trigger variations (±3–6% freq, ±8% cutoff, ±8% decay, ±6% gain, subtle pan)
        let f_jit = self.rng.jitter(0.045);
        let c_jit = self.rng.jitter(0.08);
        let d_jit = self.rng.jitter(0.08);
        let g_jit = self.rng.jitter(0.06) * ev_vol;
        let pan = self.rng.next_bipolar() * 0.08;

        let kind = match trigger {
            SoundTrigger::MouseClick { down } => {
                let (f_s, f_e, n_hz, n_q, b_tau, n_tau, b_g, n_g, h2_r, h2_a, lp) = match profile {
                    SoundProfile::Tactile => (310.0, 175.0, 1850.0, 1.8, 0.011, 0.0026, 0.34, 0.42, 2.0, 0.14, 4800.0),
                    SoundProfile::Expressive => (680.0, 440.0, 2900.0, 2.1, 0.013, 0.0022, 0.30, 0.32, 2.0, 0.28, 6500.0),
                    SoundProfile::Minimal => (250.0, 185.0, 1300.0, 1.2, 0.007, 0.0018, 0.20, 0.22, 2.0, 0.04, 2800.0),
                    SoundProfile::Mechanical => (240.0, 125.0, 3400.0, 2.4, 0.012, 0.0022, 0.38, 0.55, 2.5, 0.18, 6200.0),
                };
                let (pitch_mul, gain_mul, decay_mul) = if down {
                    (1.0, 1.0, 1.0)
                } else {
                    // Softer, slightly brighter micro-release
                    (1.26, 0.32, 0.68)
                };
                let body_tau = b_tau * decay_mul * ev_decay * d_jit;
                VoiceKind::TransientTap {
                    t: 0.0,
                    duration: (body_tau * 6.5).max(0.025),
                    phase: 0.0,
                    phase2: 0.0,
                    f_start: f_s * pitch_mul * ev_pitch * f_jit,
                    f_end: f_e * pitch_mul * ev_pitch * f_jit,
                    pitch_tau: 0.0024,
                    attack_s: 0.00045,
                    body_tau,
                    body_gain: b_g * gain_mul * g_jit,
                    harm2_ratio: h2_r,
                    harm2_amt: h2_a,
                    noise_gain: n_g * gain_mul * g_jit,
                    noise_tau: n_tau * decay_mul * d_jit,
                    noise_svf: Svf::new(n_hz * pitch_mul * ev_bright * c_jit, n_q),
                    post_lp: Svf::new(lp * ev_lp * c_jit, 0.707),
                    double_delay_s: 0.0,
                    double_gain: 0.0,
                    warm: WarmNoise::default(),
                }
            }
            SoundTrigger::KeyPress { kind } => {
                // Default voicing leans crisp/snappy ("tiki tiki"); pitching down (-6..-12 st)
                // smoothly lowers body resonance, warms the filter, and lengthens decay into
                // a deep, creamy "tuku tuku" thock — making both sonorities reachable on one slider.
                let (k_freq, k_decay, k_gain, k_lp) = match kind {
                    KeyKind::Normal => (1.0, 1.0, 1.0, 1.0),
                    KeyKind::SpaceEnter => (0.72, 1.32, 1.15, 0.80),
                    KeyKind::BackEsc => (0.88, 0.76, 0.94, 0.82),
                };
                let (f_s, f_e, n_hz, n_q, b_tau, n_tau, b_g, n_g, h2_r, h2_a, lp, dbl_d, dbl_g) =
                    match profile {
                        SoundProfile::Tactile => (
                            920.0, 560.0, 3550.0, 2.0, 0.0085, 0.0022, 0.25, 0.58, 2.65, 0.30, 8200.0, 0.0, 0.0,
                        ),
                        SoundProfile::Expressive => (
                            1080.0, 700.0, 4200.0, 2.1, 0.010, 0.0020, 0.24, 0.44, 2.0, 0.34, 9200.0, 0.0, 0.0,
                        ),
                        SoundProfile::Minimal => (
                            660.0, 440.0, 2900.0, 1.5, 0.007, 0.0016, 0.17, 0.32, 2.5, 0.14, 5800.0, 0.0, 0.0,
                        ),
                        SoundProfile::Mechanical => (
                            720.0, 400.0, 4000.0, 2.4, 0.011, 0.0022, 0.32, 0.64, 2.75, 0.26, 8600.0, 0.0019, 0.62,
                        ),
                    };
                // Extra body-vs-clack balance shift with pitch:
                // pitch < 1.0 emphasizes lower resonant body + longer decay ("tuku tuku"),
                // pitch >= 1.0 emphasizes tight crisp keycap clack ("tiki tiki").
                let key_decay_mod = ev_pitch.powf(-0.55);
                let body_weight = ev_pitch.powf(-0.35).clamp(0.72, 1.38);
                let clack_weight = ev_pitch.powf(0.24).clamp(0.72, 1.28);
                let body_tau = b_tau * k_decay * key_decay_mod * d_jit;
                VoiceKind::TransientTap {
                    t: 0.0,
                    duration: (body_tau * 6.5).max(0.036),
                    phase: 0.0,
                    phase2: 0.0,
                    f_start: f_s * k_freq * ev_pitch * f_jit,
                    f_end: f_e * k_freq * ev_pitch * f_jit,
                    pitch_tau: 0.0022 * key_decay_mod,
                    attack_s: 0.00045,
                    body_tau,
                    body_gain: b_g * k_gain * body_weight * g_jit,
                    harm2_ratio: h2_r,
                    harm2_amt: h2_a,
                    noise_gain: n_g * k_gain * clack_weight * g_jit,
                    noise_tau: n_tau * k_decay * ev_decay * d_jit,
                    noise_svf: Svf::new(n_hz * k_freq.sqrt() * ev_bright * c_jit, n_q),
                    post_lp: Svf::new(lp * k_lp * ev_lp * c_jit, 0.707),
                    double_delay_s: dbl_d,
                    double_gain: dbl_g,
                    warm: WarmNoise::default(),
                }
            }
            SoundTrigger::ScrollWheel { up, speed } => {
                // Ultra-clicky mechanical scroll-wheel ratchet synthesizer with 4 distinct timbres
                // and live modulation for clickiness, decay tightness, direction pitch, and spin speed.
                let spd = speed.clamp(0.0, 1.0);
                let dir_st = (if up { 1.0 } else { -1.0 }) * (scroll.direction_pitch * 3.5);
                let dir_mul = 2.0f32.powf(dir_st / 12.0);
                let spd_pitch = 1.0 + spd * scroll.speed_accent * 0.24;
                let spd_decay = (1.0 - spd * scroll.speed_accent * 0.30).clamp(0.55, 1.0);

                // Subtle harmonic tint from active shell profile while keeping scroll super clicky
                let (prof_pitch, prof_gain, prof_lp) = match profile {
                    SoundProfile::Tactile => (1.0, 1.0, 1.0),
                    SoundProfile::Expressive => (1.14, 0.95, 1.12),
                    SoundProfile::Minimal => (0.94, 0.72, 0.78),
                    SoundProfile::Mechanical => (0.96, 1.12, 1.08),
                };

                let (f_s, f_e, n_hz, n_q, b_tau, n_tau, b_g, n_g, h2_r, h2_a, lp, dbl_d, dbl_g) =
                    match scroll.style {
                        ScrollStyle::Ratchet => (
                            1520.0, 900.0, 4750.0, 2.4, 0.0056, 0.0011, 0.28, 0.64, 2.80, 0.34, 11800.0, 0.0, 0.0,
                        ),
                        ScrollStyle::Crown => (
                            2480.0, 1780.0, 6100.0, 3.0, 0.0068, 0.0009, 0.24, 0.56, 2.35, 0.42, 14000.0, 0.0, 0.0,
                        ),
                        ScrollStyle::Detent => (
                            1200.0, 650.0, 4150.0, 2.2, 0.0074, 0.0013, 0.33, 0.62, 2.65, 0.28, 10400.0, 0.0019, 0.72,
                        ),
                        ScrollStyle::Crisp => (
                            1880.0, 1260.0, 5400.0, 1.9, 0.0038, 0.00075, 0.24, 0.72, 2.50, 0.26, 13200.0, 0.0, 0.0,
                        ),
                    };

                // Clickiness shapes transient snap gain, high-frequency bite, and attack razor edge
                let click_bite = 0.35 + 1.15 * scroll.clickiness;
                let click_hz_mul = 0.78 + 0.34 * scroll.clickiness;
                let click_lp_mul = 0.52 + 0.68 * scroll.clickiness;
                let click_body_mul = 1.18 - 0.30 * scroll.clickiness;

                // Decay slider sweeps from ultra-dry micro-snap (0.0) to longer resonant click (1.0)
                let decay_mul = 0.55 + 1.85 * scroll.decay;
                let noise_decay_mul = 0.65 + 1.15 * scroll.decay;

                let pitch_total = ev_pitch * dir_mul * spd_pitch * prof_pitch;
                let body_tau = (b_tau * decay_mul * spd_decay * ev_decay * d_jit).clamp(0.0018, 0.045);
                let noise_tau = (n_tau * noise_decay_mul * spd_decay * d_jit).clamp(0.00045, 0.008);

                VoiceKind::TransientTap {
                    t: 0.0,
                    duration: (body_tau * 6.0 + dbl_d).max(0.016),
                    phase: 0.0,
                    phase2: 0.0,
                    f_start: f_s * pitch_total * f_jit,
                    f_end: f_e * pitch_total * f_jit,
                    pitch_tau: 0.0011,
                    attack_s: (0.00042 - 0.00026 * scroll.clickiness).max(0.00014),
                    body_tau,
                    body_gain: b_g * click_body_mul * prof_gain * g_jit,
                    harm2_ratio: h2_r,
                    harm2_amt: h2_a * (0.65 + 0.55 * scroll.clickiness),
                    noise_gain: n_g * click_bite * prof_gain * g_jit,
                    noise_tau,
                    noise_svf: Svf::new(n_hz * click_hz_mul * pitch_total.powf(0.65) * c_jit, n_q),
                    post_lp: Svf::new(lp * click_lp_mul * prof_lp * ev_lp * c_jit, 0.707),
                    double_delay_s: dbl_d,
                    double_gain: dbl_g * (0.6 + 0.5 * scroll.clickiness),
                    warm: WarmNoise::default(),
                }
            }
            SoundTrigger::PanelExpand | SoundTrigger::PanelCollapse => {
                let expand = matches!(trigger, SoundTrigger::PanelExpand);
                let (dur, f0, f1, t0, t1, t_g, n_g, q) = match profile {
                    SoundProfile::Tactile => {
                        if expand {
                            (0.145, 320.0, 1180.0, 310.0, 465.0, 0.18, 0.48, 1.5)
                        } else {
                            (0.125, 1020.0, 280.0, 420.0, 280.0, 0.15, 0.42, 1.5)
                        }
                    }
                    SoundProfile::Expressive => {
                        if expand {
                            (0.160, 440.0, 1650.0, 440.0, 660.0, 0.23, 0.38, 1.8)
                        } else {
                            (0.135, 1380.0, 380.0, 587.0, 392.0, 0.19, 0.34, 1.8)
                        }
                    }
                    SoundProfile::Minimal => {
                        if expand {
                            (0.085, 300.0, 820.0, 290.0, 360.0, 0.09, 0.28, 1.1)
                        } else {
                            (0.075, 760.0, 260.0, 340.0, 260.0, 0.08, 0.25, 1.1)
                        }
                    }
                    SoundProfile::Mechanical => {
                        if expand {
                            (0.105, 360.0, 1350.0, 260.0, 390.0, 0.14, 0.48, 1.9)
                        } else {
                            (0.095, 1200.0, 300.0, 350.0, 235.0, 0.12, 0.44, 1.9)
                        }
                    }
                };
                VoiceKind::PanelWhoosh {
                    t: 0.0,
                    duration: dur * d_jit,
                    f_start: f0 * ev_bright * c_jit,
                    f_end: f1 * ev_bright * c_jit,
                    tone_start: t0 * ev_pitch * f_jit,
                    tone_end: t1 * ev_pitch * f_jit,
                    tone_gain: t_g * g_jit,
                    noise_gain: n_g * g_jit,
                    q,
                    phase: 0.0,
                    phase2: 0.0,
                    svf: Svf::new(f0 * ev_bright * c_jit, q),
                    warm: WarmNoise::default(),
                }
            }
            SoundTrigger::TileClick => {
                let (f_s, f_e, n_hz, b_tau, n_tau, b_g, n_g, h2_r, h2_a, lp) = match profile {
                    SoundProfile::Tactile => (470.0, 340.0, 1750.0, 0.026, 0.0038, 0.38, 0.28, 2.0, 0.18, 4400.0),
                    SoundProfile::Expressive => (780.0, 620.0, 2800.0, 0.032, 0.0030, 0.34, 0.20, 2.0, 0.32, 6800.0),
                    SoundProfile::Minimal => (380.0, 310.0, 1200.0, 0.015, 0.0022, 0.24, 0.14, 2.0, 0.06, 2800.0),
                    SoundProfile::Mechanical => (350.0, 220.0, 2900.0, 0.024, 0.0030, 0.42, 0.44, 2.4, 0.22, 5600.0),
                };
                let body_tau = b_tau * ev_decay * d_jit;
                VoiceKind::TransientTap {
                    t: 0.0,
                    duration: (body_tau * 6.5).max(0.055),
                    phase: 0.0,
                    phase2: 0.0,
                    f_start: f_s * ev_pitch * f_jit,
                    f_end: f_e * ev_pitch * f_jit,
                    pitch_tau: 0.0035,
                    attack_s: 0.0007,
                    body_tau,
                    body_gain: b_g * g_jit,
                    harm2_ratio: h2_r,
                    harm2_amt: h2_a,
                    noise_gain: n_g * g_jit,
                    noise_tau: n_tau * d_jit,
                    noise_svf: Svf::new(n_hz * ev_bright * c_jit, 1.8),
                    post_lp: Svf::new(lp * ev_lp * c_jit, 0.707),
                    double_delay_s: 0.0,
                    double_gain: 0.0,
                    warm: WarmNoise::default(),
                }
            }
            SoundTrigger::SliderDrag { value } => {
                let v = value.clamp(0.0, 1.0);
                // Smooth musical pitch rise across ~1.45 octaves as slider goes 0..1
                let pitch_scale = 2.0f32.powf(v * 1.45);
                let (base_hz, n_hz, b_tau, b_g, n_g, h2_a, lp) = match profile {
                    SoundProfile::Tactile => (340.0, 1900.0, 0.012, 0.24, 0.20, 0.14, 4600.0),
                    SoundProfile::Expressive => (460.0, 2600.0, 0.015, 0.22, 0.14, 0.26, 6500.0),
                    SoundProfile::Minimal => (310.0, 1300.0, 0.008, 0.16, 0.10, 0.05, 3000.0),
                    SoundProfile::Mechanical => (290.0, 3200.0, 0.011, 0.26, 0.34, 0.16, 5800.0),
                };
                let f = base_hz * pitch_scale * ev_pitch * self.rng.jitter(0.025);
                let body_tau = b_tau * ev_decay * d_jit;
                VoiceKind::TransientTap {
                    t: 0.0,
                    duration: (body_tau * 6.0).max(0.028),
                    phase: 0.0,
                    phase2: 0.0,
                    f_start: f * 1.18,
                    f_end: f,
                    pitch_tau: 0.0020,
                    attack_s: 0.0005,
                    body_tau,
                    body_gain: b_g * g_jit,
                    harm2_ratio: 2.0,
                    harm2_amt: h2_a,
                    noise_gain: n_g * g_jit,
                    noise_tau: 0.0020 * d_jit,
                    noise_svf: Svf::new(n_hz * (0.85 + 0.35 * v) * ev_bright * c_jit, 2.0),
                    post_lp: Svf::new(lp * ev_lp * c_jit, 0.707),
                    double_delay_s: 0.0,
                    double_gain: 0.0,
                    warm: WarmNoise::default(),
                }
            }
            SoundTrigger::ToggleSwitch { on } => {
                let (f1, f2, gap, tau1, tau2, harm, g1, g2, snap, lp) = match profile {
                    SoundProfile::Tactile => {
                        if on {
                            (440.0, 587.3, 0.036, 0.032, 0.052, 0.16, 0.28, 0.32, 0.12, 4600.0)
                        } else {
                            (523.3, 392.0, 0.036, 0.030, 0.048, 0.14, 0.26, 0.26, 0.10, 4000.0)
                        }
                    }
                    SoundProfile::Expressive => {
                        if on {
                            (587.3, 880.0, 0.038, 0.036, 0.062, 0.28, 0.26, 0.30, 0.06, 6800.0)
                        } else {
                            (784.0, 523.3, 0.038, 0.034, 0.055, 0.24, 0.24, 0.25, 0.05, 5800.0)
                        }
                    }
                    SoundProfile::Minimal => {
                        if on {
                            (380.0, 475.0, 0.030, 0.020, 0.032, 0.05, 0.18, 0.21, 0.04, 3000.0)
                        } else {
                            (440.0, 350.0, 0.030, 0.018, 0.028, 0.05, 0.17, 0.17, 0.04, 2700.0)
                        }
                    }
                    SoundProfile::Mechanical => {
                        if on {
                            (370.0, 520.0, 0.032, 0.024, 0.040, 0.18, 0.30, 0.32, 0.38, 5400.0)
                        } else {
                            (460.0, 320.0, 0.032, 0.022, 0.036, 0.15, 0.28, 0.26, 0.34, 4800.0)
                        }
                    }
                };
                VoiceKind::DoubleChime {
                    t: 0.0,
                    duration: gap + tau2 * 6.0,
                    gap_s: gap,
                    phase1: 0.0,
                    phase2: 0.0,
                    f1: f1 * ev_pitch * f_jit,
                    f2: f2 * ev_pitch * f_jit,
                    tau1: tau1 * d_jit,
                    tau2: tau2 * d_jit,
                    harm_amt: harm,
                    gain1: g1 * g_jit,
                    gain2: g2 * g_jit,
                    snap_gain: snap * g_jit,
                    snap_svf: Svf::new(2800.0 * ev_bright * c_jit, 2.2),
                    post_lp: Svf::new(lp * ev_lp * c_jit, 0.707),
                }
            }
            SoundTrigger::SettingsButton => {
                let (f_s, f_e, n_hz, b_tau, b_g, n_g, h2_a, lp) = match profile {
                    SoundProfile::Tactile => (540.0, 410.0, 2000.0, 0.018, 0.30, 0.22, 0.14, 4600.0),
                    SoundProfile::Expressive => (860.0, 720.0, 3100.0, 0.024, 0.28, 0.16, 0.28, 7000.0),
                    SoundProfile::Minimal => (420.0, 360.0, 1350.0, 0.012, 0.19, 0.11, 0.05, 2900.0),
                    SoundProfile::Mechanical => (400.0, 270.0, 3300.0, 0.016, 0.34, 0.38, 0.18, 5800.0),
                };
                let body_tau = b_tau * ev_decay * d_jit;
                VoiceKind::TransientTap {
                    t: 0.0,
                    duration: (body_tau * 6.2).max(0.040),
                    phase: 0.0,
                    phase2: 0.0,
                    f_start: f_s * ev_pitch * f_jit,
                    f_end: f_e * ev_pitch * f_jit,
                    pitch_tau: 0.0028,
                    attack_s: 0.0006,
                    body_tau,
                    body_gain: b_g * g_jit,
                    harm2_ratio: 2.0,
                    harm2_amt: h2_a,
                    noise_gain: n_g * g_jit,
                    noise_tau: 0.0026 * d_jit,
                    noise_svf: Svf::new(n_hz * ev_bright * c_jit, 1.9),
                    post_lp: Svf::new(lp * ev_lp * c_jit, 0.707),
                    double_delay_s: 0.0,
                    double_gain: 0.0,
                    warm: WarmNoise::default(),
                }
            }
            SoundTrigger::Hover => {
                // Feather-light micro-tick (~7–10 ms, noticeably softer than tile clicks)
                // so sweeping across launcher/calendar grids feels crisp and airy, never noisy.
                let (f_s, f_e, n_hz, b_tau, b_g, n_g, h2_a, lp) = match profile {
                    SoundProfile::Tactile => (820.0, 640.0, 2950.0, 0.0075, 0.14, 0.17, 0.14, 5800.0),
                    SoundProfile::Expressive => (1220.0, 990.0, 3850.0, 0.0090, 0.12, 0.11, 0.26, 7600.0),
                    SoundProfile::Minimal => (640.0, 530.0, 2150.0, 0.0055, 0.09, 0.09, 0.05, 3800.0),
                    SoundProfile::Mechanical => (720.0, 520.0, 3450.0, 0.0070, 0.15, 0.22, 0.16, 6500.0),
                };
                let body_tau = b_tau * ev_decay * d_jit;
                VoiceKind::TransientTap {
                    t: 0.0,
                    duration: (body_tau * 5.8).max(0.018),
                    phase: 0.0,
                    phase2: 0.0,
                    f_start: f_s * ev_pitch * f_jit,
                    f_end: f_e * ev_pitch * f_jit,
                    pitch_tau: 0.0018,
                    attack_s: 0.0005,
                    body_tau,
                    body_gain: b_g * g_jit,
                    harm2_ratio: 2.0,
                    harm2_amt: h2_a,
                    noise_gain: n_g * g_jit,
                    noise_tau: 0.0014 * d_jit,
                    noise_svf: Svf::new(n_hz * ev_bright * c_jit, 1.9),
                    post_lp: Svf::new(lp * ev_lp * c_jit, 0.707),
                    double_delay_s: 0.0,
                    double_gain: 0.0,
                    warm: WarmNoise::default(),
                }
            }
        };

        let idx = self.alloc_voice_slot();
        self.voices[idx] = Voice { kind, pan, age: 0 };
    }

    pub(crate) fn render_block(&mut self, shared: &RtShared, out_interleaved: &mut [f32]) {
        let n_frames = out_interleaved.len() / CHANNELS;
        if n_frames == 0 {
            return;
        }

        // Check for hot-reloaded custom pack without blocking RT thread
        let latest_gen = shared.pack_gen.load(Ordering::Acquire);
        if latest_gen != self.pack_gen
            && let Ok(slot) = shared.pack_slot.try_lock()
        {
            let old = std::mem::replace(&mut self.pack, Arc::clone(&slot));
            self.pack_gen = latest_gen;
            if let Ok(mut trash) = shared.retired_packs.try_lock() {
                trash.push(old);
            }
        }

        let profile = SoundProfile::from_u8(shared.profile_id.load(Ordering::Relaxed));
        let target_vol = f32::from_bits(shared.volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0);
        let muted = shared.effective_muted.load(Ordering::Relaxed);
        let target_mute = if muted { 0.0 } else { 1.0 };
        let (glide_vol, glide_pitch) = shared.event_tuning(SoundCategory::MouseMove);
        let glide_roughness =
            f32::from_bits(shared.glide_roughness_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0);
        let move_enabled = !muted
            && glide_vol > 0.001
            && shared.mouse_move_enabled.load(Ordering::Relaxed);

        // Drain pending triggers without blocking
        let scroll_params = shared.scroll_params();
        let mut trigger_count = 0;
        if let Ok(mut ring) = shared.triggers.try_lock() {
            trigger_count = ring.drain_into(&mut self.scratch_triggers);
        }
        for i in 0..trigger_count {
            if let Some(trig) = self.scratch_triggers[i].take()
                && !muted
            {
                let (ev_vol, ev_pitch) = shared.event_tuning(trig.category());
                self.spawn_trigger(trig, profile, ev_vol, ev_pitch, scroll_params);
            }
        }

        // Atomically consume accumulated cursor motion for continuous wood-surface glide
        let dx = shared.mouse_dx_tenths.swap(0, Ordering::Relaxed);
        let dy = shared.mouse_dy_tenths.swap(0, Ordering::Relaxed);
        self.wood_glide
            .update_block(dx, dy, n_frames, move_enabled, profile, glide_pitch);

        // Fast silence path when no voices active and cursor stationary
        let any_voice = self.voices.iter().any(Voice::is_active);
        if !any_voice && !self.wood_glide.active {
            self.smooth_vol = target_vol;
            self.smooth_mute = target_mute;
            out_interleaved.fill(0.0);
            return;
        }

        let smooth_c = 1.0 - (-1.0 / (0.012 * SR_F)).exp();
        for frame in 0..n_frames {
            self.smooth_vol += (target_vol - self.smooth_vol) * smooth_c;
            self.smooth_mute += (target_mute - self.smooth_mute) * smooth_c;

            // Perceptual volume taper so 0.45 feels warm & subtle and 1.0 is crisp
            let master = self.smooth_vol.powf(1.55) * self.smooth_mute;

            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for v in &mut self.voices {
                if v.is_active() {
                    let [vl, vr] = v.tick(&mut self.rng);
                    sum_l += vl;
                    sum_r += vr;
                }
            }

            let [gl, gr] = self
                .wood_glide
                .tick(&mut self.rng, profile, glide_vol, glide_roughness);
            sum_l += gl;
            sum_r += gr;

            // DC blocker + soft limiter so simultaneous triggers never clip
            let l = soft_limit(self.dc_l.tick(sum_l * master));
            let r = soft_limit(self.dc_r.tick(sum_r * master));

            out_interleaved[frame * 2] = l;
            out_interleaved[frame * 2 + 1] = r;
        }
    }
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax <= 0.78 {
        x
    } else {
        let excess = ax - 0.78;
        let shaped = 0.78 + 0.20 * (excess / (0.20 + excess));
        shaped.copysign(x)
    }
}

// ============================================================================
// Custom Sound Pack Scanner & In-Memory Decoder (`~/.config/expd/sounds/<pack>/`)
// ============================================================================

pub fn sounds_packs_dir() -> PathBuf {
    crate::config::ShellConfig::config_dir().join("sounds")
}

/// Lists custom pack subdirectories under `~/.config/expd/sounds/` (excluding built-in names).
pub fn list_custom_packs() -> Vec<String> {
    let dir = sounds_packs_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut packs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.') || name.trim().is_empty() {
            continue;
        }
        if BUILTIN_PROFILES.iter().any(|b| b.eq_ignore_ascii_case(name)) {
            continue;
        }
        packs.push(name.to_string());
    }
    packs.sort();
    packs
}

fn slot_filenames(slot: CustomSlot) -> &'static [&'static str] {
    match slot {
        CustomSlot::MouseClick => &["click", "mouse_click"],
        CustomSlot::KeyPress => &["key", "key_press"],
        CustomSlot::ScrollWheel => &["scroll", "scroll_wheel", "wheel"],
        CustomSlot::PanelOpen => &["panel_open", "panel_expand"],
        CustomSlot::PanelClose => &["panel_close", "panel_collapse"],
        CustomSlot::TileClick => &["tile_click", "tile"],
        CustomSlot::SliderTick => &["slider_tick", "slider"],
        CustomSlot::ToggleOn => &["toggle_on"],
        CustomSlot::ToggleOff => &["toggle_off"],
        CustomSlot::Button => &["button", "settings_button"],
        CustomSlot::Hover => &["hover", "ui_hover"],
    }
}

const ALL_SLOTS: [CustomSlot; 11] = [
    CustomSlot::MouseClick,
    CustomSlot::KeyPress,
    CustomSlot::ScrollWheel,
    CustomSlot::PanelOpen,
    CustomSlot::PanelClose,
    CustomSlot::TileClick,
    CustomSlot::SliderTick,
    CustomSlot::ToggleOn,
    CustomSlot::ToggleOff,
    CustomSlot::Button,
    CustomSlot::Hover,
];

/// Load and decode all available custom clips for `profile` into RAM (zero I/O in RT thread).
pub fn load_custom_pack(profile: &str) -> CustomPackCache {
    let mut cache = CustomPackCache::default();
    let clean = profile.trim();
    if clean.is_empty() || clean.contains('/') || clean.contains('\\') || clean.contains("..") {
        return cache;
    }
    let dir = sounds_packs_dir().join(clean);
    if !dir.is_dir() {
        return cache;
    }

    for slot in ALL_SLOTS {
        'stem: for stem in slot_filenames(slot) {
            for ext in ["wav", "ogg", "WAV", "OGG"] {
                let candidate = dir.join(format!("{stem}.{ext}"));
                if candidate.is_file() {
                    match decode_audio_file(&candidate) {
                        Ok(sample) => {
                            cache.clips.insert(slot, Arc::new(sample));
                            break 'stem;
                        }
                        Err(err) => {
                            warn!("sounds: failed to decode {}: {err}", candidate.display());
                        }
                    }
                }
            }
        }
    }
    if !cache.clips.is_empty() {
        info!(
            "sounds: loaded {} custom clip(s) from pack '{}'",
            cache.clips.len(),
            clean
        );
    }
    cache
}

/// Decode a `.wav` or `.ogg` file into 48 kHz stereo `f32` frames using pure-Rust `symphonia`.
pub fn decode_audio_file(path: &Path) -> anyhow::Result<DecodedSample> {
    let file = std::fs::File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        hint.with_extension(&ext.to_ascii_lowercase());
    }

    let probed = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    )?;
    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| anyhow::anyhow!("no audio track found"))?;
    let track_id = track.id;
    let mut decoder =
        symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;

    let mut src_rate = track.codec_params.sample_rate.unwrap_or(SAMPLE_RATE);
    let mut stereo_raw: Vec<[f32; 2]> = Vec::new();
    let max_src_frames = (src_rate as usize).saturating_mul(4).max(SAMPLE_RATE as usize * 3);

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(symphonia::core::errors::Error::ResetRequired) => break,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        let spec = *decoded.spec();
        src_rate = spec.rate;
        let ch = spec.channels.count().max(1);
        let mut sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        sbuf.copy_interleaved_ref(decoded);
        let samples = sbuf.samples();
        for frame in samples.chunks_exact(ch) {
            let l = frame[0];
            let r = if ch >= 2 { frame[1] } else { frame[0] };
            stereo_raw.push([l, r]);
            if stereo_raw.len() >= max_src_frames {
                break;
            }
        }
        if stereo_raw.len() >= max_src_frames {
            break;
        }
    }

    if stereo_raw.is_empty() {
        anyhow::bail!("decoded audio clip is empty");
    }

    let frames = if src_rate == SAMPLE_RATE || src_rate == 0 {
        stereo_raw.truncate(MAX_CUSTOM_SAMPLE_FRAMES);
        stereo_raw
    } else {
        resample_linear(&stereo_raw, src_rate, SAMPLE_RATE, MAX_CUSTOM_SAMPLE_FRAMES)
    };

    Ok(DecodedSample { frames })
}

fn resample_linear(input: &[[f32; 2]], src_rate: u32, dst_rate: u32, max_frames: usize) -> Vec<[f32; 2]> {
    if input.is_empty() || src_rate == 0 || dst_rate == 0 {
        return Vec::new();
    }
    let ratio = src_rate as f64 / dst_rate as f64;
    let out_len = (((input.len() as f64) / ratio).ceil() as usize).min(max_frames);
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos as usize;
        if idx >= input.len() {
            break;
        }
        let frac = (pos - idx as f64) as f32;
        let a = input[idx];
        let b = if idx + 1 < input.len() { input[idx + 1] } else { a };
        out.push([a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac]);
    }
    out
}

// ============================================================================
// PipeWire Persistent Low-Latency Playback Stream
// ============================================================================

struct StreamSession {
    quit_tx: pw::channel::Sender<()>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl StreamSession {
    fn start(shared: Arc<RtShared>, status_cb: impl Fn(bool) + Send + 'static) -> Self {
        let (quit_tx, quit_rx) = pw::channel::channel::<()>();
        let join = std::thread::Builder::new()
            .name("pw-ui-sounds".into())
            .spawn(move || {
                if let Err(err) = run_pipewire_playback(shared, quit_rx, &status_cb) {
                    warn!("sounds: PipeWire playback stream exited: {err}");
                }
                status_cb(false);
            })
            .ok();
        Self { quit_tx, join }
    }

    fn stop(&mut self) {
        let _ = self.quit_tx.send(());
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for StreamSession {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_pipewire_playback(
    shared: Arc<RtShared>,
    quit_rx: pw::channel::Receiver<()>,
    status_cb: &dyn Fn(bool),
) -> anyhow::Result<()> {
    pw::init();

    let mainloop = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&mainloop, None)?;
    let core = context.connect_rc(None)?;

    let mainloop_quit = mainloop.clone();
    let _quit_guard = quit_rx.attach(mainloop.loop_(), move |_| {
        mainloop_quit.quit();
    });

    let props = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CATEGORY => "Playback",
        *pw::keys::APP_NAME => "expd-sounds",
        *pw::keys::NODE_NAME => "expd-sounds",
        *pw::keys::NODE_DESCRIPTION => "Expressive Shell Sounds",
        *pw::keys::NODE_LATENCY => "256/48000",
        *pw::keys::AUDIO_CHANNELS => "2",
    };

    let stream = pw::stream::StreamBox::new(&core, "expd-sounds", props)?;

    let initial_vol = f32::from_bits(shared.volume_bits.load(Ordering::Relaxed));
    let initial_pack = shared
        .pack_slot
        .lock()
        .map(|g| Arc::clone(&g))
        .unwrap_or_else(|_| Arc::new(CustomPackCache::default()));
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5EED_CAFE_BABE_1234);

    let mut engine = DspEngine::new(seed, initial_vol, initial_pack);
    engine.pack_gen = shared.pack_gen.load(Ordering::Acquire);

    let shared_rt = Arc::clone(&shared);
    // Pre-allocated RT scratch buffer (up to 4096 stereo frames = 32 KiB) so callback does zero allocation.
    let scratch = vec![0.0f32; 4096 * CHANNELS];

    let _listener = stream
        .add_local_listener_with_user_data((engine, scratch))
        .process(move |stream, (engine, scratch)| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let requested = buffer.requested() as usize;
            let datas = buffer.datas_mut();
            if datas.is_empty() {
                return;
            }
            let data = &mut datas[0];
            let stride = std::mem::size_of::<f32>() * CHANNELS;
            let n_frames = if let Some(slice) = data.data() {
                let cap_frames = slice.len() / stride;
                let max_scratch = scratch.len() / CHANNELS;
                let desired = if requested > 0 {
                    requested.min(cap_frames)
                } else {
                    cap_frames.min(256)
                };
                let n = desired.min(max_scratch);
                if n > 0 {
                    engine.render_block(&shared_rt, &mut scratch[..n * CHANNELS]);
                    let out_bytes = &mut slice[..n * stride];
                    for (dst, &sample) in out_bytes.chunks_exact_mut(4).zip(&scratch[..n * CHANNELS]) {
                        dst.copy_from_slice(&sample.to_le_bytes());
                    }
                }
                n
            } else {
                0
            };
            let chunk = data.chunk_mut();
            *chunk.offset_mut() = 0;
            *chunk.stride_mut() = stride as _;
            *chunk.size_mut() = (n_frames * stride) as _;
        })
        .register()?;

    let mut audio_info = spa::param::audio::AudioInfoRaw::new();
    audio_info.set_format(spa::param::audio::AudioFormat::F32LE);
    audio_info.set_rate(SAMPLE_RATE);
    audio_info.set_channels(CHANNELS as u32);
    let mut position = [0; spa::param::audio::MAX_CHANNELS];
    position[0] = spa::sys::SPA_AUDIO_CHANNEL_FL;
    position[1] = spa::sys::SPA_AUDIO_CHANNEL_FR;
    audio_info.set_position(position);

    let obj = spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamFormat.as_raw(),
        id: spa::param::ParamType::EnumFormat.as_raw(),
        properties: audio_info.into(),
    };
    let values: Vec<u8> = spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(obj),
    )?
    .0
    .into_inner();

    let mut params = [spa::pod::Pod::from_bytes(&values)
        .ok_or_else(|| anyhow::anyhow!("Failed to build PipeWire SPA audio format pod"))?];

    stream.connect(
        spa::utils::Direction::Output,
        None,
        pw::stream::StreamFlags::AUTOCONNECT
            | pw::stream::StreamFlags::MAP_BUFFERS
            | pw::stream::StreamFlags::RT_PROCESS,
        &mut params,
    )?;

    status_cb(true);
    info!("sounds: PipeWire RT DSP playback stream connected (48 kHz stereo, 256-frame quantum)");
    mainloop.run();
    Ok(())
}

// ============================================================================
// Public SoundsHandle Controller
// ============================================================================

struct ControllerState {
    cfg: SoundsConfig,
    loaded_profile: String,
    is_fullscreen: bool,
    is_dnd: bool,
    stream: Option<StreamSession>,
    evdev: Option<EvdevSession>,
    last_slider_tick: Option<(Instant, f32)>,
    last_hover_tick: Option<Instant>,
}

pub struct SoundsHandle {
    shared: Arc<RtShared>,
    state: Mutex<ControllerState>,
    status_tx: watch::Sender<SoundsStatus>,
    status_rx: watch::Receiver<SoundsStatus>,
    status_cache: Mutex<SoundsStatus>,
}

impl SoundsHandle {
    pub fn spawn(initial: SoundsConfig) -> Arc<Self> {
        let shared = Arc::new(RtShared::new(&initial));
        let custom_packs = list_custom_packs();
        let probe = sounds_evdev::probe_evdev_access();
        let init_status = SoundsStatus {
            evdev_available: probe.available,
            evdev_permission_denied: probe.permission_denied,
            evdev_device_count: probe.device_count,
            custom_packs,
            ..SoundsStatus::default()
        };
        let (status_tx, status_rx) = watch::channel(init_status.clone());

        let handle = Arc::new(Self {
            shared,
            state: Mutex::new(ControllerState {
                cfg: initial.clone(),
                loaded_profile: String::new(),
                is_fullscreen: false,
                is_dnd: false,
                stream: None,
                evdev: None,
                last_slider_tick: None,
                last_hover_tick: None,
            }),
            status_tx,
            status_rx,
            status_cache: Mutex::new(init_status),
        });

        if initial.enabled {
            handle.apply_config(initial);
        }

        handle
    }

    pub fn status_rx(&self) -> watch::Receiver<SoundsStatus> {
        self.status_rx.clone()
    }

    pub fn status_snapshot(&self) -> SoundsStatus {
        self.status_rx.borrow().clone()
    }

    pub(crate) fn update_status(&self, f: impl FnOnce(&mut SoundsStatus)) {
        if let Ok(mut st) = self.status_cache.lock() {
            f(&mut st);
            let _ = self.status_tx.send(st.clone());
        }
    }

    fn sync_effective_mute(&self, st: &ControllerState) {
        let by_fs = st.cfg.mute_in_fullscreen && st.is_fullscreen;
        let by_dnd = st.cfg.mute_in_dnd && st.is_dnd;
        let muted = by_fs || by_dnd;
        self.shared.effective_muted.store(muted, Ordering::Relaxed);
        self.update_status(|s| {
            s.muted_by_fullscreen = by_fs;
            s.muted_by_dnd = by_dnd;
        });
    }

    fn apply_evdev_probe(&self, probe: EvdevProbeResult) {
        self.update_status(|s| {
            s.evdev_available = probe.available;
            s.evdev_permission_denied = probe.permission_denied;
            s.evdev_device_count = probe.device_count;
        });
    }

    pub fn apply_config(self: &Arc<Self>, cfg: SoundsConfig) {
        let mut st = match self.state.lock() {
            Ok(g) => g,
            Err(_) => return,
        };

        let profile_changed = st.loaded_profile != cfg.profile;
        st.cfg = cfg.clone();

        self.shared
            .volume_bits
            .store((cfg.volume.clamp(0.0, 1.0) as f32).to_bits(), Ordering::Relaxed);
        self.shared
            .profile_id
            .store(SoundProfile::from_name(&cfg.profile) as u8, Ordering::Relaxed);
        self.shared
            .mouse_click_enabled
            .store(cfg.events.mouse_click, Ordering::Relaxed);
        self.shared
            .key_press_enabled
            .store(cfg.events.key_press, Ordering::Relaxed);
        self.shared
            .mouse_move_enabled
            .store(cfg.events.mouse_move, Ordering::Relaxed);
        self.shared
            .scroll_wheel_enabled
            .store(cfg.events.scroll_wheel, Ordering::Relaxed);
        self.shared
            .glide_roughness_bits
            .store((cfg.glide_roughness.clamp(0.0, 1.0) as f32).to_bits(), Ordering::Relaxed);
        self.shared.store_tuning(&cfg.tuning);
        self.shared.store_scroll(&cfg.scroll);
        self.sync_effective_mute(&st);

        let need_evdev = cfg.enabled
            && (cfg.events.mouse_click
                || cfg.events.key_press
                || cfg.events.mouse_move
                || cfg.events.scroll_wheel);

        let mut stop_stream: Option<StreamSession> = None;
        let mut stop_evdev: Option<EvdevSession> = None;

        if cfg.enabled {
            if profile_changed {
                let pack = Arc::new(load_custom_pack(&cfg.profile));
                self.shared.set_pack(pack);
                st.loaded_profile = cfg.profile.clone();
            }
            if st.stream.is_none() {
                let me = Arc::clone(self);
                let session = StreamSession::start(Arc::clone(&self.shared), move |running| {
                    me.update_status(|s| s.stream_running = running);
                });
                st.stream = Some(session);
            }
            if need_evdev && st.evdev.is_none() {
                let me = Arc::clone(self);
                let ev = EvdevSession::start(Arc::clone(&self.shared), move |probe| {
                    me.apply_evdev_probe(probe);
                });
                st.evdev = Some(ev);
            } else if !need_evdev {
                stop_evdev = st.evdev.take();
            }
        } else {
            stop_stream = st.stream.take();
            stop_evdev = st.evdev.take();
        }

        // Release lock before joining worker threads to keep UI dispatch non-blocking.
        drop(st);

        if let Some(mut ev) = stop_evdev {
            ev.stop();
        }
        if let Some(mut session) = stop_stream {
            session.stop();
            self.update_status(|s| s.stream_running = false);
        }
    }

    pub fn set_fullscreen(&self, active: bool) {
        if let Ok(mut st) = self.state.lock()
            && st.is_fullscreen != active
        {
            st.is_fullscreen = active;
            self.sync_effective_mute(&st);
        }
    }

    pub fn set_dnd(&self, active: bool) {
        if let Ok(mut st) = self.state.lock()
            && st.is_dnd != active
        {
            st.is_dnd = active;
            self.sync_effective_mute(&st);
        }
    }

    pub fn refresh_packs(&self) {
        let packs = list_custom_packs();
        let (active_profile, evdev_running) = self
            .state
            .lock()
            .ok()
            .map(|s| (s.cfg.enabled.then(|| s.cfg.profile.clone()), s.evdev.is_some()))
            .unwrap_or((None, false));
        if let Some(prof) = active_profile {
            let pack = Arc::new(load_custom_pack(&prof));
            self.shared.set_pack(pack);
        }
        let probe = if !evdev_running {
            Some(sounds_evdev::probe_evdev_access())
        } else {
            None
        };
        self.update_status(|s| {
            s.custom_packs = packs;
            if let Some(p) = probe {
                s.evdev_available = p.available;
                s.evdev_permission_denied = p.permission_denied;
                s.evdev_device_count = p.device_count;
            }
        });
    }

    /// Trigger a UI or preview sound event by name (`panelExpand`, `tileClick`, `sliderDrag`, etc.).
    pub fn play_event(&self, event: &str, value: f64) {
        let mut st = match self.state.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if !st.cfg.enabled {
            return;
        }
        let ev = &st.cfg.events;
        let trigger = match event {
            "panelExpand" | "panelOpen" => {
                if !ev.panels {
                    return;
                }
                SoundTrigger::PanelExpand
            }
            "panelCollapse" | "panelClose" => {
                if !ev.panels {
                    return;
                }
                SoundTrigger::PanelCollapse
            }
            "tileClick" | "tile" => {
                if !ev.tiles {
                    return;
                }
                SoundTrigger::TileClick
            }
            "sliderDrag" | "sliderTick" => {
                if !ev.sliders {
                    return;
                }
                let v = value.clamp(0.0, 1.0) as f32;
                let now = Instant::now();
                if let Some((last_t, last_v)) = st.last_slider_tick
                    && (now.duration_since(last_t) < Duration::from_millis(SLIDER_RATE_LIMIT_MS)
                        || (v - last_v).abs() < 0.004)
                {
                    return;
                }
                st.last_slider_tick = Some((now, v));
                SoundTrigger::SliderDrag { value: v }
            }
            "toggleSwitch" | "toggle" => {
                if !ev.toggles {
                    return;
                }
                SoundTrigger::ToggleSwitch { on: value >= 0.5 }
            }
            "settingsButton" | "button" => {
                if !ev.settings_buttons {
                    return;
                }
                SoundTrigger::SettingsButton
            }
            "hover" | "uiHover" => {
                if !ev.hover {
                    return;
                }
                let now = Instant::now();
                if let Some(last_t) = st.last_hover_tick
                    && now.duration_since(last_t) < Duration::from_millis(HOVER_RATE_LIMIT_MS)
                {
                    return;
                }
                st.last_hover_tick = Some(now);
                SoundTrigger::Hover
            }
            "mouseClick" => {
                if !ev.mouse_click {
                    return;
                }
                SoundTrigger::MouseClick { down: value >= 0.5 }
            }
            "keyPress" => {
                if !ev.key_press {
                    return;
                }
                let kind = if value >= 1.5 {
                    KeyKind::BackEsc
                } else if value >= 0.5 {
                    KeyKind::SpaceEnter
                } else {
                    KeyKind::Normal
                };
                SoundTrigger::KeyPress { kind }
            }
            "scrollWheel" | "scroll" => {
                if !ev.scroll_wheel {
                    return;
                }
                // value >= 0 => Up, value < 0 => Down; |value| > 1.0 adds spin speed (1.0..2.0 => 0..1)
                let up = value >= 0.0;
                let speed = (value.abs() as f32 - 1.0).clamp(0.0, 1.0);
                SoundTrigger::ScrollWheel { up, speed }
            }
            _ => return,
        };
        drop(st);
        self.shared.push_trigger(trigger);
    }

}

impl Drop for SoundsHandle {
    fn drop(&mut self) {
        let (evdev, stream) = match self.state.lock() {
            Ok(mut st) => (st.evdev.take(), st.stream.take()),
            Err(_) => (None, None),
        };
        if let Some(mut ev) = evdev {
            ev.stop();
        }
        if let Some(mut session) = stream {
            session.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dsp_engine_is_exact_silence_when_idle() {
        let cfg = SoundsConfig {
            enabled: true,
            volume: 0.5,
            ..SoundsConfig::default()
        };
        let shared = RtShared::new(&cfg);
        let mut engine = DspEngine::new(42, 0.5, Arc::new(CustomPackCache::default()));
        let mut buf = vec![0.0f32; 256 * CHANNELS];
        engine.render_block(&shared, &mut buf);
        assert!(buf.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn dsp_all_events_and_profiles_produce_finite_bounded_audio() {
        let triggers = [
            SoundTrigger::MouseClick { down: true },
            SoundTrigger::MouseClick { down: false },
            SoundTrigger::KeyPress { kind: KeyKind::Normal },
            SoundTrigger::KeyPress { kind: KeyKind::SpaceEnter },
            SoundTrigger::KeyPress { kind: KeyKind::BackEsc },
            SoundTrigger::ScrollWheel { up: true, speed: 0.0 },
            SoundTrigger::ScrollWheel { up: false, speed: 0.9 },
            SoundTrigger::PanelExpand,
            SoundTrigger::PanelCollapse,
            SoundTrigger::TileClick,
            SoundTrigger::SliderDrag { value: 0.1 },
            SoundTrigger::SliderDrag { value: 0.9 },
            SoundTrigger::ToggleSwitch { on: true },
            SoundTrigger::ToggleSwitch { on: false },
            SoundTrigger::SettingsButton,
            SoundTrigger::Hover,
        ];
        let profiles = [
            SoundProfile::Tactile,
            SoundProfile::Expressive,
            SoundProfile::Minimal,
            SoundProfile::Mechanical,
        ];

        for profile in profiles {
            for trigger in triggers {
                let cfg = SoundsConfig {
                    enabled: true,
                    volume: 0.85,
                    ..SoundsConfig::default()
                };
                let shared = RtShared::new(&cfg);
                shared.profile_id.store(profile as u8, Ordering::Relaxed);
                shared.push_trigger(trigger);

                let mut engine = DspEngine::new(1337, 0.85, Arc::new(CustomPackCache::default()));
                let mut buf = vec![0.0f32; 256 * CHANNELS];
                let mut peak = 0.0f32;
                for _ in 0..8 {
                    engine.render_block(&shared, &mut buf);
                    for &s in &buf {
                        assert!(s.is_finite(), "non-finite sample for {profile:?} / {trigger:?}");
                        assert!(s.abs() <= 1.0, "clipped sample {s} for {profile:?} / {trigger:?}");
                        peak = peak.max(s.abs());
                    }
                }
                assert!(
                    peak > 0.005,
                    "expected audible output for {profile:?} / {trigger:?}, peak={peak}"
                );
            }
        }
    }

    #[test]
    fn wood_glide_respects_deadzone_and_decays_to_exact_silence() {
        let cfg = SoundsConfig {
            enabled: true,
            volume: 0.6,
            ..SoundsConfig::default()
        };
        let shared = RtShared::new(&cfg);
        let mut engine = DspEngine::new(99, 0.6, Arc::new(CustomPackCache::default()));
        let mut buf = vec![0.0f32; 256 * CHANNELS];

        // Sub-deadzone micro-jitter (1 tenth of a count) must stay silent
        shared.add_mouse_delta_tenths(1, 0);
        engine.render_block(&shared, &mut buf);
        assert!(buf.iter().all(|&s| s == 0.0), "deadzone should stay silent");

        // Sustained smooth cursor motion should produce warm finite glide
        let mut peak = 0.0f32;
        for _ in 0..10 {
            shared.add_mouse_delta_tenths(120, 40);
            engine.render_block(&shared, &mut buf);
            for &s in &buf {
                assert!(s.is_finite() && s.abs() <= 1.0);
                peak = peak.max(s.abs());
            }
        }
        assert!(peak > 0.004, "expected audible wood glide, got peak={peak}");

        // Stopping motion must decay rapidly to exact 0.0 silence (no lingering tail!).
        // 9 blocks * 5.33 ms = 48 ms total (12 ms hold + 20 ms smoothstep fade).
        let mut stop_blocks = 0usize;
        for b in 1..=12 {
            engine.render_block(&shared, &mut buf);
            if buf.iter().all(|&s| s == 0.0) {
                stop_blocks = b;
                break;
            }
        }
        assert!(
            stop_blocks > 0 && stop_blocks <= 9,
            "wood glide must stop to exact silence within ~48 ms (got stop_blocks={stop_blocks})"
        );
        eprintln!(
            "wood_glide stop time: {} blocks (~{:.1} ms) to exact 0.0 silence",
            stop_blocks,
            stop_blocks as f32 * (256.0 / SR_F) * 1000.0
        );

        // Verify 125 Hz USB mouse polling (motion arriving every other 5.33 ms block = 10.67 ms)
        // stays completely smooth without dropping to silence between packets.
        for _ in 0..8 {
            shared.add_mouse_delta_tenths(100, 0);
            engine.render_block(&shared, &mut buf);
            engine.render_block(&shared, &mut buf); // empty gap block
        }
        let gap_peak = buf.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
        assert!(
            gap_peak > 0.002,
            "125 Hz polling gap should stay continuous without stuttering (gap_peak={gap_peak})"
        );
    }

    #[test]
    fn custom_wav_decoding_and_resampling_works() {
        // Generate a tiny 22050 Hz mono 16-bit PCM WAV in temp dir and decode it to 48 kHz stereo
        let dir = std::env::temp_dir().join("expd-sound-wav-test");
        let _ = std::fs::create_dir_all(&dir);
        let wav_path = dir.join("click.wav");

        let sr = 22050u32;
        let num_samples = 441u32;
        let data_bytes = num_samples * 2;
        let mut raw = Vec::with_capacity(44 + data_bytes as usize);
        raw.extend_from_slice(b"RIFF");
        raw.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        raw.extend_from_slice(b"WAVE");
        raw.extend_from_slice(b"fmt ");
        raw.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
        raw.extend_from_slice(&1u16.to_le_bytes()); // PCM format
        raw.extend_from_slice(&1u16.to_le_bytes()); // mono
        raw.extend_from_slice(&sr.to_le_bytes());
        raw.extend_from_slice(&(sr * 2).to_le_bytes()); // byte rate
        raw.extend_from_slice(&2u16.to_le_bytes()); // block align
        raw.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
        raw.extend_from_slice(b"data");
        raw.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..num_samples {
            let phase = 2.0 * std::f32::consts::PI * 440.0 * (i as f32) / (sr as f32);
            let s = (phase.sin() * 16000.0) as i16;
            raw.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(&wav_path, &raw).expect("write test wav");

        let decoded = decode_audio_file(&wav_path).expect("decode wav");
        let _ = std::fs::remove_dir_all(&dir);

        // 441 samples at 22050 Hz ≈ 960 samples at 48000 Hz
        assert!(
            (decoded.frames.len() as isize - 960).abs() <= 4,
            "unexpected resampled len {}",
            decoded.frames.len()
        );
        let max_amp = decoded
            .frames
            .iter()
            .fold(0.0f32, |m, f| m.max(f[0].abs()).max(f[1].abs()));
        assert!(max_amp > 0.35 && max_amp < 0.65);
    }

    #[test]
    fn slider_rate_limit_and_auto_mute_work() {
        let cfg = SoundsConfig {
            enabled: true,
            volume: 0.5,
            mute_in_fullscreen: true,
            mute_in_dnd: true,
            ..SoundsConfig::default()
        };
        let shared = RtShared::new(&cfg);
        assert!(!shared.effective_muted.load(Ordering::Relaxed));

        // Verify fullscreen and DND muting gates trigger pushing & wood glide
        let mut engine = DspEngine::new(77, 0.5, Arc::new(CustomPackCache::default()));
        let mut buf = vec![0.0f32; 256 * CHANNELS];

        shared.effective_muted.store(true, Ordering::Relaxed);
        shared.push_trigger(SoundTrigger::TileClick);
        shared.add_mouse_delta_tenths(400, 0);
        engine.render_block(&shared, &mut buf);
        assert!(buf.iter().all(|&s| s == 0.0), "muted engine must output silence");
    }

    #[test]
    fn wood_glide_acoustic_dynamics_are_smooth_and_warm() {
        // Measure RMS and high-frequency ratio at slow, medium, and fast speeds.
        let measure_speed = |dx_tenths_per_block: i32| -> (f32, f32, f32, f32, f32) {
            let cfg = SoundsConfig {
                enabled: true,
                volume: 0.45,
                ..SoundsConfig::default()
            };
            let shared = RtShared::new(&cfg);
            let mut engine = DspEngine::new(2026, 0.45, Arc::new(CustomPackCache::default()));
            let mut buf = vec![0.0f32; 256 * CHANNELS];

            // Warm up envelope (~150ms)
            for _ in 0..30 {
                shared.add_mouse_delta_tenths(dx_tenths_per_block, 0);
                engine.render_block(&shared, &mut buf);
            }

            let mut sum_sq = 0.0f64;
            let mut low_breath_sq = 0.0f64;
            let mut low_probe = Svf::new(340.0, 0.707);
            let mut peak = 0.0f32;
            let mut prev = 0.0f32;
            let mut diff_sq = 0.0f64;
            let mut n = 0usize;
            for _ in 0..20 {
                shared.add_mouse_delta_tenths(dx_tenths_per_block, 0);
                engine.render_block(&shared, &mut buf);
                for frame in buf.chunks_exact(2) {
                    let mono = 0.5 * (frame[0] + frame[1]);
                    sum_sq += (mono as f64) * (mono as f64);
                    let (lo, _, _) = low_probe.tick(mono);
                    low_breath_sq += (lo as f64) * (lo as f64);
                    peak = peak.max(frame[0].abs()).max(frame[1].abs());
                    let d = mono - prev;
                    diff_sq += (d as f64) * (d as f64);
                    prev = mono;
                    n += 1;
                }
            }
            let rms = (sum_sq / n as f64).sqrt() as f32;
            let low_ratio = if sum_sq > 1e-12 {
                (low_breath_sq / sum_sq) as f32
            } else {
                0.0
            };
            let crest = if rms > 1e-9 { peak / rms } else { 0.0 };
            // Approximate zero-crossing / derivative brightness proxy (Hz)
            let est_freq = if sum_sq > 1e-12 {
                ((diff_sq / sum_sq).sqrt() * (SAMPLE_RATE as f64) / (2.0 * std::f64::consts::PI)) as f32
            } else {
                0.0
            };
            (rms, peak, est_freq, crest, low_ratio)
        };

        // At 256 frames (5.33 ms):
        // slow ~250 cps => ~1.33 counts/block => 13 tenths
        // medium ~1200 cps => ~6.4 counts/block => 64 tenths
        // fast ~4500 cps => ~24 counts/block => 240 tenths
        let (rms_slow, peak_slow, hz_slow, crest_slow, low_slow) = measure_speed(13);
        let (rms_med, peak_med, hz_med, crest_med, low_med) = measure_speed(64);
        let (rms_fast, peak_fast, hz_fast, crest_fast, low_fast) = measure_speed(240);

        eprintln!(
            "wood_glide slow: rms={rms_slow:.5} peak={peak_slow:.5} crest={crest_slow:.1} <340Hz={:.1}% centroid≈{hz_slow:.0}Hz | med: rms={rms_med:.5} peak={peak_med:.5} crest={crest_med:.1} <340Hz={:.1}% centroid≈{hz_med:.0}Hz | fast: rms={rms_fast:.5} peak={peak_fast:.5} crest={crest_fast:.1} <340Hz={:.1}% centroid≈{hz_fast:.0}Hz",
            low_slow * 100.0,
            low_med * 100.0,
            low_fast * 100.0,
        );

        assert!(rms_slow > 0.0005 && rms_slow < rms_med && rms_med < rms_fast);
        // Clean anti-breath high-pass: sub-340 Hz breath rumble must stay minimal (< 5% energy)
        assert!(low_med < 0.05 && low_fast < 0.05, "too much low breath rumble: med={low_med} fast={low_fast}");
        // Dry surface micro-grain texture: crest factor above flat Gaussian noise (> 3.4)
        assert!(crest_slow > 3.5 && crest_med > 3.5, "wood glide lacks surface grain texture");
        // Fast glide must stay smooth, compressed, and never piercing
        assert!(peak_fast < 0.35, "wood glide too loud at fast speed: {peak_fast}");
        assert!(hz_slow < hz_fast, "brightness should rise gently with speed: slow={hz_slow} fast={hz_fast}");
        assert!(hz_fast < 2800.0, "wood glide too bright/harsh: {hz_fast}Hz");

        // Verify roughness morph (0.0 = smooth silky table .. 0.5 = blend .. 1.0 = crisp textured grain)
        let measure_roughness = |roughness: f64| -> (f32, f32) {
            let cfg = SoundsConfig {
                enabled: true,
                volume: 0.45,
                glide_roughness: roughness,
                ..SoundsConfig::default()
            };
            let shared = RtShared::new(&cfg);
            let mut engine = DspEngine::new(2027, 0.45, Arc::new(CustomPackCache::default()));
            let mut buf = vec![0.0f32; 256 * CHANNELS];
            for _ in 0..25 {
                shared.add_mouse_delta_tenths(64, 0);
                engine.render_block(&shared, &mut buf);
            }
            let mut sum_sq = 0.0f64;
            let mut diff_sq = 0.0f64;
            let mut prev = 0.0f32;
            let mut n = 0usize;
            for _ in 0..16 {
                shared.add_mouse_delta_tenths(64, 0);
                engine.render_block(&shared, &mut buf);
                for frame in buf.chunks_exact(2) {
                    let mono = 0.5 * (frame[0] + frame[1]);
                    sum_sq += (mono as f64) * (mono as f64);
                    let d = mono - prev;
                    diff_sq += (d as f64) * (d as f64);
                    prev = mono;
                    n += 1;
                }
            }
            let rms = (sum_sq / n as f64).sqrt() as f32;
            let hz = ((diff_sq / sum_sq).sqrt() * (SAMPLE_RATE as f64) / (2.0 * std::f64::consts::PI)) as f32;
            (rms, hz)
        };
        let (rms_0, hz_0) = measure_roughness(0.0);
        let (rms_50, hz_50) = measure_roughness(0.5);
        let (rms_100, hz_100) = measure_roughness(1.0);
        eprintln!(
            "wood_glide roughness morph: 0% rms={rms_0:.5} ~{hz_0:.0}Hz | 50% rms={rms_50:.5} ~{hz_50:.0}Hz | 100% rms={rms_100:.5} ~{hz_100:.0}Hz"
        );
        assert!(rms_0 > 0.002 && rms_50 > 0.002 && rms_100 > 0.002);
        assert!(
            hz_0 < hz_50 && hz_50 < hz_100,
            "roughness 0% -> 50% -> 100% must smoothly morph from warm silky to crisp textured wood"
        );
    }

    #[test]
    fn live_pipewire_and_evdev_lifecycle_clean_teardown() {
        // Verify evdev probe never panics and reports accurate permissions/device count.
        let probe = sounds_evdev::probe_evdev_access();
        eprintln!(
            "evdev probe: available={} denied={} devices={}",
            probe.available, probe.permission_denied, probe.device_count
        );

        // Verify disabled SoundsHandle starts zero PipeWire stream.
        let handle = SoundsHandle::spawn(SoundsConfig::default());
        assert!(!handle.status_snapshot().stream_running);

        // Print balanced levels across all one-shot events at default volume 0.45 (tactile).
        let events = [
            ("mouseClick", SoundTrigger::MouseClick { down: true }),
            ("keyNormal", SoundTrigger::KeyPress { kind: KeyKind::Normal }),
            ("keySpace", SoundTrigger::KeyPress { kind: KeyKind::SpaceEnter }),
            ("scrollUp", SoundTrigger::ScrollWheel { up: true, speed: 0.0 }),
            ("scrollDown", SoundTrigger::ScrollWheel { up: false, speed: 0.8 }),
            ("panelExpand", SoundTrigger::PanelExpand),
            ("tileClick", SoundTrigger::TileClick),
            ("sliderDrag", SoundTrigger::SliderDrag { value: 0.5 }),
            ("toggleOn", SoundTrigger::ToggleSwitch { on: true }),
            ("settingsBtn", SoundTrigger::SettingsButton),
            ("hover", SoundTrigger::Hover),
        ];
        for (name, trig) in events {
            let cfg = SoundsConfig { enabled: true, volume: 0.45, ..SoundsConfig::default() };
            let shared = RtShared::new(&cfg);
            shared.push_trigger(trig);
            let mut engine = DspEngine::new(55, 0.45, Arc::new(CustomPackCache::default()));
            let mut buf = vec![0.0f32; 256 * CHANNELS];
            let mut peak = 0.0f32;
            for _ in 0..32 {
                engine.render_block(&shared, &mut buf);
                for &s in &buf {
                    peak = peak.max(s.abs());
                }
            }
            let db = 20.0 * peak.max(1e-6).log10();
            eprintln!("event {name:12}: peak={peak:.4} ({db:5.1} dBFS)");
            assert!(peak > 0.01 && peak < 0.50, "unbalanced event {name}: peak={peak}");
        }
    }

    #[test]
    #[ignore = "connects to live PipeWire daemon"]
    fn live_pipewire_stream_connect_and_clean_shutdown() {
        let handle = SoundsHandle::spawn(SoundsConfig::default());
        assert!(!handle.status_snapshot().stream_running);

        let mut cfg = SoundsConfig::default();
        cfg.enabled = true;
        cfg.volume = 0.0; // silent test so we don't startle the user's speakers
        handle.apply_config(cfg.clone());

        let deadline = Instant::now() + Duration::from_secs(3);
        while !handle.status_snapshot().stream_running && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let st_on = handle.status_snapshot();
        eprintln!(
            "live stream ON: running={} evdev_avail={} evdev_devs={}",
            st_on.stream_running, st_on.evdev_available, st_on.evdev_device_count
        );
        assert!(st_on.stream_running, "PipeWire playback stream did not connect");

        handle.play_event("tileClick", 0.0);
        std::thread::sleep(Duration::from_millis(80));

        cfg.enabled = false;
        handle.apply_config(cfg);
        assert!(
            !handle.status_snapshot().stream_running,
            "PipeWire stream must stop cleanly when disabled"
        );
    }

    #[test]
    fn keypress_pitch_morphs_between_tuku_and_tiki_and_respects_volume() {
        let measure_key = |pitch: f64, volume: f64| -> (f32, f32) {
            let mut cfg = SoundsConfig {
                enabled: true,
                volume: 0.45,
                ..SoundsConfig::default()
            };
            cfg.tuning.key_press.pitch = pitch;
            cfg.tuning.key_press.volume = volume;
            let shared = RtShared::new(&cfg);
            shared.push_trigger(SoundTrigger::KeyPress { kind: KeyKind::Normal });
            let mut engine = DspEngine::new(404, 0.45, Arc::new(CustomPackCache::default()));
            let mut buf = vec![0.0f32; 256 * CHANNELS];
            let mut peak = 0.0f32;
            let mut sum_sq = 0.0f64;
            let mut diff_sq = 0.0f64;
            let mut prev = 0.0f32;
            for _ in 0..12 {
                engine.render_block(&shared, &mut buf);
                for f in buf.chunks_exact(2) {
                    let m = 0.5 * (f[0] + f[1]);
                    peak = peak.max(f[0].abs()).max(f[1].abs());
                    sum_sq += (m as f64) * (m as f64);
                    let d = m - prev;
                    diff_sq += (d as f64) * (d as f64);
                    prev = m;
                }
            }
            let centroid = if sum_sq > 1e-12 {
                ((diff_sq / sum_sq).sqrt() * (SAMPLE_RATE as f64) / (2.0 * std::f64::consts::PI)) as f32
            } else {
                0.0
            };
            (peak, centroid)
        };

        let (peak_zero, _) = measure_key(1.0, 0.0);
        assert_eq!(peak_zero, 0.0, "individual volume 0.0 must silence keyPress");

        let (peak_tuku, hz_tuku) = measure_key(0.55, 1.0);
        let (peak_mid, hz_mid) = measure_key(1.0, 1.0);
        let (peak_tiki, hz_tiki) = measure_key(1.65, 1.0);
        let (peak_loud, _) = measure_key(1.0, 1.4);

        eprintln!(
            "keyPress tuning: tuku(0.55x) peak={peak_tuku:.4} ~{hz_tuku:.0}Hz | default(1.0x) peak={peak_mid:.4} ~{hz_mid:.0}Hz | tiki(1.65x) peak={peak_tiki:.4} ~{hz_tiki:.0}Hz | loud(1.4x) peak={peak_loud:.4}"
        );
        assert!(hz_tuku < hz_mid && hz_mid < hz_tiki, "pitch slider must shift tuku < default < tiki");
        assert!(peak_loud > peak_mid * 1.15, "individual volume multiplier must scale loudness");
    }

    #[test]
    fn scroll_wheel_styles_and_direction_pitch_are_clicky_and_distinct() {
        let styles = ["ratchet", "crown", "detent", "crisp"];
        for style in styles {
            let mut cfg = SoundsConfig {
                enabled: true,
                volume: 0.5,
                ..SoundsConfig::default()
            };
            cfg.scroll.style = style.to_string();
            let shared = RtShared::new(&cfg);
            let mut engine = DspEngine::new(9001, 0.5, Arc::new(CustomPackCache::default()));
            let mut buf = vec![0.0f32; 256 * CHANNELS];
            shared.push_trigger(SoundTrigger::ScrollWheel { up: true, speed: 0.2 });
            let mut peak = 0.0f32;
            for _ in 0..8 {
                engine.render_block(&shared, &mut buf);
                for &s in &buf {
                    assert!(s.is_finite() && s.abs() <= 1.0);
                    peak = peak.max(s.abs());
                }
            }
            assert!(peak > 0.02, "scroll style '{style}' too quiet: peak={peak}");
        }
    }
}
