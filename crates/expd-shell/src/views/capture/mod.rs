//! Complete `v2.1.0` Capture Suite (`CaptureOverlay` + `RecordingPill`).
//!
//! Supports all three modes (`Screenshot`, `Record`, `ColorPicker`) across multiple
//! monitors with in-memory `wlr-screencopy` freeze frames (zero `/tmp/*.png` disk round-trips),
//! window snapping, 10-tool vector annotations with undo/redo & lossless HiDPI `tiny-skia` baking,
//! 9×9 `TeardropLoupe`, `ColorPickerDock`, `DelayRetakePopup`, and click-through `RecordingPill`.

pub mod canvas;
pub mod recording_pill;
pub mod toolbars;

pub use recording_pill::{RecordingPillAction, RecordingPillMessage, RecordingPillState};

use expd_core::capture_image::{Annotation, FrozenFrame, PixelSample, RectI32, format_rgb_color};
use expd_core::config::ShellConfig;
use expd_core::umbriel::UmbrielState;
use expd_ui::motion::{MotionScale, Spring, SpringPreset};
use expd_ui::theme::ExpdTheme;
use iced::advanced::layout::{Limits, Node};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget};
use iced::widget::{Id, Image, Space, image};
use iced::{
    Element, Event, Length, Point, Rectangle, Size, Transformation, keyboard, mouse, window,
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SEL_SPRING: SpringPreset = SpringPreset {
    stiffness: 380.0,
    damping: 24.0,
};
const FMT_PILL_SPRING: SpringPreset = SpringPreset {
    stiffness: 360.0,
    damping: 26.0,
};
const POP_SPRING: SpringPreset = SpringPreset {
    stiffness: 420.0,
    damping: 24.0,
};

pub fn capture_inline_text_id() -> Id {
    Id::new("expd-capture-inline-text")
}

pub fn capture_hex_input_id() -> Id {
    Id::new("expd-capture-hex-input")
}

pub fn capture_delay_input_id() -> Id {
    Id::new("expd-capture-delay-input")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    Screenshot,
    Record,
    ColorPicker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationTool {
    Select,
    Pen,
    Highlighter,
    Line,
    Arrow,
    Rect,
    Ellipse,
    Text,
    Number,
    Eraser,
    Eyedrop,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone)]
pub struct CaptureOutputSlot {
    pub output_key: Option<u32>,
    pub output_name: String,
    pub surface_id: window::Id,
    pub virtual_x: f32,
    pub virtual_y: f32,
    pub width: f32,
    pub height: f32,
    pub is_primary: bool,
    pub frozen_handle: Option<image::Handle>,
}

/// Raw captured RGBA frames returned asynchronously from off-thread `wlr-screencopy`.
#[derive(Debug, Clone)]
pub struct CapturedDesktopData {
    pub virtual_bounds: RectI32,
    pub frozen: Arc<FrozenFrame>,
    /// Per-output `(output_name, width, height, rgba_handle)`
    pub per_output: Vec<(String, image::Handle)>,
}

#[derive(Debug, Clone)]
pub enum CaptureMessage {
    Noop,
    CloseRequested,
    PointerEntered {
        screen: String,
        x: f32,
        y: f32,
    },
    PointerMoved {
        screen: String,
        x: f32,
        y: f32,
    },
    LeftPressed {
        screen: String,
        x: f32,
        y: f32,
    },
    LeftReleased {
        screen: String,
        x: f32,
        y: f32,
    },
    RightPressed {
        screen: String,
        x: f32,
        y: f32,
    },
    WheelScrolled,
    SelectTool(AnnotationTool),
    Undo,
    Redo,
    ToggleColorPicker,
    PickAnnotationColor(String, bool),
    StartEyedrop,
    HexInputChanged(String),
    HexInputSubmitted,
    CycleStrokeWidth,
    ToggleDelayPopup,
    DelayInputChanged(String),
    SetRetakeDelay(f32),
    RequestRetake,
    SelectFullScreen,
    CommitScreenshot {
        save: bool,
        copy: bool,
    },
    CommitRecord,
    BottomBarHovered(bool),
    DockHovered(bool),
    SetColorFormat(String),
    HoverColorFormat(Option<String>),
    ClickRecentColor {
        hex: String,
        keep_open: bool,
    },
    TextInputChanged(String),
    TextInputSubmitted,
}

#[derive(Debug)]
pub struct CaptureState {
    pub active: bool,
    pub mode: CaptureMode,
    pub ready: bool,
    pub error_state: bool,
    pub error_message: String,

    // Async freeze / retake delay & colorpicker fade transitions
    pub pending_freeze_at: Option<Instant>,
    pub freeze_in_flight: bool,
    pub fade_in_at: Option<Instant>,
    pub close_started_at: Option<Instant>,
    pub opacity: f32,

    // Scrim & circular tool-reveal cutout
    pub scrim_alpha: f32,
    pub scrim_from: f32,
    pub scrim_target: f32,
    pub scrim_anim_at: Option<Instant>,
    pub tool_clear_progress: f32,
    pub tool_clear_from: f32,
    pub tool_clear_target: f32,
    pub tool_clear_anim_at: Option<Instant>,

    // Virtual desktop & multi-monitor surfaces
    pub virtual_x: f32,
    pub virtual_y: f32,
    pub virtual_w: f32,
    pub virtual_h: f32,
    pub frozen_frame: Option<Arc<FrozenFrame>>,
    pub outputs: Vec<CaptureOutputSlot>,
    pub active_screen_name: String,

    // Selection & window snap
    pub selecting: bool,
    pub has_selection: bool,
    pub moving_selection: bool,
    pub snapped_on_press: bool,
    pub pending_snap: Option<SnapRect>,
    pub hovered_window: Option<SnapRect>,
    pub hovered_win_id: String,
    pub snap_pad: f32,
    pub snap_anim_at: Option<Instant>,
    pub start_x: f32,
    pub start_y: f32,
    pub sel_x: f32,
    pub sel_y: f32,
    pub sel_w: f32,
    pub sel_h: f32,
    pub move_off_x: f32,
    pub move_off_y: f32,
    pub last_drag_x: f32,
    pub last_drag_y: f32,
    pub vis_x: Spring,
    pub vis_y: Spring,
    pub vis_w: Spring,
    pub vis_h: Spring,
    pub left_down: bool,
    pub cancelled_by_right_click: bool,

    // Annotations
    pub active_tool: AnnotationTool,
    pub prev_tool_before_eyedrop: AnnotationTool,
    pub active_color: String,
    pub hex_input: String,
    pub stroke_width: f32,
    pub next_stamp_num: u32,
    pub annotations: Vec<Annotation>,
    pub redo_stack: Vec<Annotation>,
    pub current_stroke: Option<Annotation>,
    pub text_input_active: bool,
    pub text_input_x: f32,
    pub text_input_y: f32,
    pub text_input_value: String,

    // Popups & toolbars
    pub color_picker_open: bool,
    pub delay_popup_open: bool,
    pub retake_delay: f32,
    pub delay_input: String,
    pub toolbar_y_spring: Spring,
    pub bottom_bar_hovered: bool,
    pub bottom_bar_opacity: f32,

    // Color picker & TeardropLoupe
    pub has_pointer_pos: bool,
    pub pointer_screen: String,
    pub pointer_x: f32,
    pub pointer_y: f32,
    pub dock_hovered: bool,
    pub hovered_format: Option<String>,
    pub hovered_format_clear_at: Option<Instant>,
    pub color_format_override: Option<String>,
    pub sample: Option<PixelSample>,
    pub copied_badge: String,
    pub copied_badge_until: Option<Instant>,
    pub loupe_tip_angle: f32,
    pub loupe_target_angle: f32,
    pub loupe_angle_from: f32,
    pub loupe_angle_at: Option<Instant>,
    pub loupe_pill_side: f32,
    pub loupe_pill_target: f32,
    pub loupe_pill_from: f32,
    pub loupe_pill_at: Option<Instant>,
    pub loupe_opacity: f32,
    pub fmt_pill_x: Spring,
    pub fmt_pill_w: Spring,

    // Live keyboard modifiers for Shift/Ctrl move & square constrain
    pub modifiers: keyboard::Modifiers,
}

impl Default for CaptureState {
    fn default() -> Self {
        Self {
            active: false,
            mode: CaptureMode::Screenshot,
            ready: false,
            error_state: false,
            error_message: String::new(),
            pending_freeze_at: None,
            freeze_in_flight: false,
            fade_in_at: None,
            close_started_at: None,
            opacity: 1.0,
            scrim_alpha: 0.0,
            scrim_from: 0.0,
            scrim_target: 0.0,
            scrim_anim_at: None,
            tool_clear_progress: 0.0,
            tool_clear_from: 0.0,
            tool_clear_target: 0.0,
            tool_clear_anim_at: None,
            virtual_x: 0.0,
            virtual_y: 0.0,
            virtual_w: 1920.0,
            virtual_h: 1080.0,
            frozen_frame: None,
            outputs: Vec::new(),
            active_screen_name: String::new(),
            selecting: false,
            has_selection: false,
            moving_selection: false,
            snapped_on_press: false,
            pending_snap: None,
            hovered_window: None,
            hovered_win_id: String::new(),
            snap_pad: 0.0,
            snap_anim_at: None,
            start_x: 0.0,
            start_y: 0.0,
            sel_x: 0.0,
            sel_y: 0.0,
            sel_w: 0.0,
            sel_h: 0.0,
            move_off_x: 0.0,
            move_off_y: 0.0,
            last_drag_x: 0.0,
            last_drag_y: 0.0,
            vis_x: Spring::new(0.0, SEL_SPRING),
            vis_y: Spring::new(0.0, SEL_SPRING),
            vis_w: Spring::new(0.0, SEL_SPRING),
            vis_h: Spring::new(0.0, SEL_SPRING),
            left_down: false,
            cancelled_by_right_click: false,
            active_tool: AnnotationTool::Select,
            prev_tool_before_eyedrop: AnnotationTool::Pen,
            active_color: "#FF4D4F".into(),
            hex_input: "#FF4D4F".into(),
            stroke_width: 4.0,
            next_stamp_num: 1,
            annotations: Vec::new(),
            redo_stack: Vec::new(),
            current_stroke: None,
            text_input_active: false,
            text_input_x: 0.0,
            text_input_y: 0.0,
            text_input_value: String::new(),
            color_picker_open: false,
            delay_popup_open: false,
            retake_delay: 3.0,
            delay_input: "3".into(),
            toolbar_y_spring: Spring::new_normalized(0.0, POP_SPRING),
            bottom_bar_hovered: false,
            bottom_bar_opacity: 1.0,
            has_pointer_pos: false,
            pointer_screen: String::new(),
            pointer_x: 0.0,
            pointer_y: 0.0,
            dock_hovered: false,
            hovered_format: None,
            hovered_format_clear_at: None,
            color_format_override: None,
            sample: None,
            copied_badge: String::new(),
            copied_badge_until: None,
            loupe_tip_angle: FRAC_PI_2,
            loupe_target_angle: FRAC_PI_2,
            loupe_angle_from: FRAC_PI_2,
            loupe_angle_at: None,
            loupe_pill_side: -1.0,
            loupe_pill_target: -1.0,
            loupe_pill_from: -1.0,
            loupe_pill_at: None,
            loupe_opacity: 0.0,
            fmt_pill_x: Spring::new(0.0, FMT_PILL_SPRING),
            fmt_pill_w: Spring::new(44.0, FMT_PILL_SPRING),
            modifiers: keyboard::Modifiers::empty(),
        }
    }
}

#[derive(Debug)]
pub enum CaptureEffect {
    None,
    CloseSurfaces(Vec<window::Id>),
    BeginFreezeNow,
    FocusInput(Id),
    CommitScreenshot {
        save: bool,
        copy: bool,
    },
    CommitRecord,
    CopyColor {
        hex: String,
        formatted: String,
        keep_open: bool,
    },
    PersistColorFormat(String),
}

impl CaptureState {
    pub fn is_open(&self) -> bool {
        self.active
    }

    pub fn owns_surface(&self, id: window::Id) -> bool {
        self.outputs.iter().any(|o| o.surface_id == id)
    }

    pub fn has_pending_timer(&self) -> bool {
        self.pending_freeze_at.is_some()
            || self.copied_badge_until.is_some()
            || self.hovered_format_clear_at.is_some()
    }

    pub fn is_animating(&self) -> bool {
        if !self.active {
            return false;
        }
        self.fade_in_at.is_some()
            || self.close_started_at.is_some()
            || self.scrim_anim_at.is_some()
            || self.tool_clear_anim_at.is_some()
            || self.snap_anim_at.is_some()
            || self.loupe_angle_at.is_some()
            || self.loupe_pill_at.is_some()
            || !self.vis_x.is_settled()
            || !self.vis_y.is_settled()
            || !self.vis_w.is_settled()
            || !self.vis_h.is_settled()
            || !self.toolbar_y_spring.is_settled()
            || !self.fmt_pill_x.is_settled()
            || !self.fmt_pill_w.is_settled()
            || (self.loupe_opacity - self.target_loupe_opacity()).abs() > 0.01
            || (self.bottom_bar_opacity - self.target_bottom_bar_opacity()).abs() > 0.01
    }

    pub fn active_color_format<'a>(&'a self, cfg: &'a ShellConfig) -> &'a str {
        let raw = self
            .color_format_override
            .as_deref()
            .unwrap_or(cfg.screenshots.color_picker_format.as_str());
        match raw {
            "rgb" => "rgb",
            "hsl" => "hsl",
            _ => "hex",
        }
    }

    pub fn format_current_sample(&self, cfg: &ShellConfig) -> Option<(String, String)> {
        let s = self.sample.as_ref()?;
        let fmt = self.active_color_format(cfg);
        Some((s.hex.clone(), format_rgb_color(s.r, s.g, s.b, fmt)))
    }

    pub fn loupe_display_text(&self) -> String {
        let Some(s) = &self.sample else {
            return String::new();
        };
        if self.mode == CaptureMode::Screenshot && self.active_tool == AnnotationTool::Eyedrop {
            return s.hex.clone();
        }
        let fmt = self.color_format_override.as_deref().unwrap_or("hex");
        format_rgb_color(s.r, s.g, s.b, fmt)
    }

    pub fn should_show_loupe(&self) -> bool {
        self.ready
            && self.has_pointer_pos
            && ((self.mode == CaptureMode::ColorPicker && !self.dock_hovered)
                || (self.mode == CaptureMode::Screenshot
                    && self.active_tool == AnnotationTool::Eyedrop))
    }

    pub fn should_show_loupe_on(&self, screen_name: &str) -> bool {
        self.should_show_loupe() && self.pointer_screen == screen_name
    }

    fn target_loupe_opacity(&self) -> f32 {
        if self.should_show_loupe() { 1.0 } else { 0.0 }
    }

    fn target_bottom_bar_opacity(&self) -> f32 {
        if self.is_bottom_bar_near() && !self.bottom_bar_hovered {
            0.28
        } else {
            1.0
        }
    }

    pub fn is_bottom_bar_near(&self) -> bool {
        if !self.has_selection || self.sel_w < 4.0 || self.sel_h < 4.0 {
            return false;
        }
        let Some(host) = self.toolbar_host_slot() else {
            return false;
        };
        let off_y = host.virtual_y - self.virtual_y;
        let clip_y2 = (self.sel_y - off_y + self.sel_h).clamp(0.0, host.height);
        let clip_y1 = (self.sel_y - off_y).clamp(0.0, host.height);
        clip_y2 > clip_y1 && clip_y2 > host.height - 96.0
    }

    pub fn toolbar_host_slot(&self) -> Option<&CaptureOutputSlot> {
        if self.has_selection && self.sel_w >= 4.0 && self.sel_h >= 4.0 {
            let cx = self.sel_x + self.sel_w * 0.5;
            let cy = self.sel_y + self.sel_h * 0.5;
            if let Some(slot) = self.outputs.iter().find(|o| {
                let ox = o.virtual_x - self.virtual_x;
                let oy = o.virtual_y - self.virtual_y;
                cx >= ox && cx <= ox + o.width && cy >= oy && cy <= oy + o.height
            }) {
                return Some(slot);
            }
        }
        if !self.active_screen_name.is_empty()
            && let Some(slot) = self
                .outputs
                .iter()
                .find(|o| o.output_name == self.active_screen_name)
        {
            return Some(slot);
        }
        self.outputs
            .iter()
            .find(|o| o.is_primary)
            .or_else(|| self.outputs.first())
    }

    pub fn is_toolbar_host(&self, slot: &CaptureOutputSlot) -> bool {
        self.toolbar_host_slot()
            .is_some_and(|h| h.surface_id == slot.surface_id)
    }

    /// Initialize a fresh capture session for `mode` across all discovered monitors.
    pub fn begin_session(
        &mut self,
        mode: CaptureMode,
        outputs: Vec<CaptureOutputSlot>,
        cfg: &ShellConfig,
    ) -> CaptureEffect {
        let old_ids: Vec<window::Id> = self.outputs.iter().map(|o| o.surface_id).collect();
        *self = Self::default();
        self.active = true;
        self.mode = mode;
        self.retake_delay = if cfg.screenshots.delay_sec > 0 {
            cfg.screenshots.delay_sec as f32
        } else {
            3.0
        };
        self.delay_input = format_delay_num(self.retake_delay);
        self.color_format_override = Some(
            match cfg.screenshots.color_picker_format.as_str() {
                "rgb" => "rgb",
                "hsl" => "hsl",
                _ => "hex",
            }
            .to_string(),
        );
        self.sync_fmt_pill(true);

        // Compute virtual desktop bounding box
        let mut bounds = RectI32::default();
        for o in &outputs {
            bounds = bounds.union(RectI32 {
                x: o.virtual_x.round() as i32,
                y: o.virtual_y.round() as i32,
                width: o.width.round().max(1.0) as i32,
                height: o.height.round().max(1.0) as i32,
            });
        }
        if bounds.width <= 0 || bounds.height <= 0 {
            bounds = RectI32 {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            };
        }
        self.virtual_x = bounds.x as f32;
        self.virtual_y = bounds.y as f32;
        self.virtual_w = bounds.width as f32;
        self.virtual_h = bounds.height as f32;
        self.active_screen_name = outputs
            .iter()
            .find(|o| o.is_primary)
            .or_else(|| outputs.first())
            .map(|o| o.output_name.clone())
            .unwrap_or_default();
        self.outputs = outputs;

        let now = Instant::now();
        if mode == CaptureMode::Record {
            self.ready = true;
            self.opacity = 1.0;
            self.start_scrim_to(0.46, now);
            self.toolbar_y_spring.snap(0.0);
            self.toolbar_y_spring.set_target(1.0);
            if !old_ids.is_empty() {
                return CaptureEffect::CloseSurfaces(old_ids);
            }
            return CaptureEffect::None;
        }

        let delay_ms = if mode == CaptureMode::Screenshot {
            (cfg.screenshots.delay_sec as u64 * 1000).max(16)
        } else {
            16
        };
        if delay_ms <= 20 {
            self.freeze_in_flight = true;
            return CaptureEffect::BeginFreezeNow;
        }
        self.pending_freeze_at = Some(now + Duration::from_millis(delay_ms));
        CaptureEffect::None
    }

    pub fn apply_freeze_result(&mut self, result: Result<CapturedDesktopData, String>) {
        self.freeze_in_flight = false;
        self.pending_freeze_at = None;
        let now = Instant::now();
        match result {
            Ok(data) => {
                self.virtual_x = data.virtual_bounds.x as f32;
                self.virtual_y = data.virtual_bounds.y as f32;
                self.virtual_w = data.virtual_bounds.width.max(1) as f32;
                self.virtual_h = data.virtual_bounds.height.max(1) as f32;
                self.frozen_frame = Some(data.frozen);
                for slot in &mut self.outputs {
                    slot.frozen_handle = data
                        .per_output
                        .iter()
                        .find(|(n, _)| n == &slot.output_name)
                        .or_else(|| data.per_output.first())
                        .map(|(_, h)| h.clone());
                }
                self.ready = true;
                self.error_state = false;
                self.error_message.clear();
                self.toolbar_y_spring.snap(0.0);
                self.toolbar_y_spring.set_target(1.0);

                if self.mode == CaptureMode::ColorPicker {
                    self.opacity = 0.0;
                    self.fade_in_at = Some(now);
                    self.scrim_alpha = 0.0;
                    self.scrim_target = 0.0;
                } else {
                    self.opacity = 1.0;
                    self.start_scrim_to(0.46, now);
                }

                // Sample initial center pixel on active monitor
                if let Some(slot) = self.toolbar_host_slot().cloned() {
                    self.pointer_screen = slot.output_name.clone();
                    self.pointer_x = slot.width * 0.5;
                    self.pointer_y = slot.height * 0.5;
                    self.has_pointer_pos = true;
                    self.resample_at_pointer();
                    self.update_loupe_orientation(slot.width, slot.height, true);
                }
            }
            Err(err) => {
                self.ready = false;
                self.error_state = true;
                self.error_message = format!(
                    "Capture failed — compositor may not support wlr-screencopy ({err})"
                );
                self.opacity = 1.0;
            }
        }
    }

    pub fn request_close(&mut self) -> CaptureEffect {
        if !self.active {
            return CaptureEffect::None;
        }
        if self.mode == CaptureMode::ColorPicker && self.ready && self.close_started_at.is_none() {
            self.fade_in_at = None;
            self.close_started_at = Some(Instant::now());
            return CaptureEffect::None;
        }
        self.finish_close()
    }

    pub fn finish_close(&mut self) -> CaptureEffect {
        let ids: Vec<window::Id> = self.outputs.iter().map(|o| o.surface_id).collect();
        *self = Self::default();
        if ids.is_empty() {
            CaptureEffect::None
        } else {
            CaptureEffect::CloseSurfaces(ids)
        }
    }

    pub fn start_retake(&mut self) -> CaptureEffect {
        self.color_picker_open = false;
        self.delay_popup_open = false;
        self.commit_text_input();
        self.ready = false;
        self.error_state = false;
        self.has_selection = false;
        self.selecting = false;
        self.sel_w = 0.0;
        self.sel_h = 0.0;
        self.frozen_frame = None;
        for slot in &mut self.outputs {
            slot.frozen_handle = None;
        }
        let ids: Vec<window::Id> = self.outputs.iter().map(|o| o.surface_id).collect();
        let delay_ms = (self.retake_delay.max(0.0) * 1000.0).round().max(80.0) as u64;
        self.pending_freeze_at = Some(Instant::now() + Duration::from_millis(delay_ms));
        CaptureEffect::CloseSurfaces(ids)
    }

    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) -> CaptureEffect {
        if !self.active {
            return CaptureEffect::None;
        }

        // 1. Pending delay / retake trigger
        if let Some(target_at) = self.pending_freeze_at
            && now >= target_at
            && !self.freeze_in_flight
        {
            self.pending_freeze_at = None;
            self.freeze_in_flight = true;
            return CaptureEffect::BeginFreezeNow;
        }

        // 2. ColorPicker fade-in (160ms OutCubic) & fade-out (120ms InCubic)
        if let Some(t0) = self.fade_in_at {
            let dur = if scale.reduce_motion { 1.0 } else { 160.0 / scale.speed.clamp(0.25, 4.0) };
            let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / dur).clamp(0.0, 1.0);
            self.opacity = 1.0 - (1.0 - raw).powi(3);
            if raw >= 1.0 {
                self.fade_in_at = None;
                self.opacity = 1.0;
            }
        }
        if let Some(t0) = self.close_started_at {
            let dur = if scale.reduce_motion { 1.0 } else { 120.0 / scale.speed.clamp(0.25, 4.0) };
            let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / dur).clamp(0.0, 1.0);
            self.opacity = (1.0 - raw * raw * raw).clamp(0.0, 1.0);
            if raw >= 1.0 {
                return self.finish_close();
            }
        }

        // 3. Scrim 220ms OutCubic
        if let Some(t0) = self.scrim_anim_at {
            let dur = if scale.reduce_motion { 1.0 } else { 220.0 / scale.speed.clamp(0.25, 4.0) };
            let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / dur).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - raw).powi(3);
            self.scrim_alpha = self.scrim_from + (self.scrim_target - self.scrim_from) * e;
            if raw >= 1.0 {
                self.scrim_alpha = self.scrim_target;
                self.scrim_anim_at = None;
            }
        }

        // 4. Circular tool scrim reveal (300ms OutCubic)
        if let Some(t0) = self.tool_clear_anim_at {
            let dur = if scale.reduce_motion { 1.0 } else { 300.0 / scale.speed.clamp(0.25, 4.0) };
            let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / dur).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - raw).powi(3);
            self.tool_clear_progress =
                self.tool_clear_from + (self.tool_clear_target - self.tool_clear_from) * e;
            if raw >= 1.0 {
                self.tool_clear_progress = self.tool_clear_target;
                self.tool_clear_anim_at = None;
            }
        }

        // 5. Window snap guide padding (24 -> 0 in 180ms OutCubic)
        if let Some(t0) = self.snap_anim_at {
            let dur = if scale.reduce_motion { 1.0 } else { 180.0 / scale.speed.clamp(0.25, 4.0) };
            let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / dur).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - raw).powi(3);
            self.snap_pad = 24.0 * (1.0 - e);
            if raw >= 1.0 {
                self.snap_pad = 0.0;
                self.snap_anim_at = None;
            }
        }

        // 6. Teardrop loupe 6-way edge-flip (220ms OutCubic)
        if let Some(t0) = self.loupe_angle_at {
            let dur = if scale.reduce_motion { 1.0 } else { 220.0 / scale.speed.clamp(0.25, 4.0) };
            let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / dur).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - raw).powi(3);
            self.loupe_tip_angle =
                self.loupe_angle_from + (self.loupe_target_angle - self.loupe_angle_from) * e;
            if raw >= 1.0 {
                self.loupe_tip_angle = self.loupe_target_angle;
                self.loupe_angle_at = None;
            }
        }
        if let Some(t0) = self.loupe_pill_at {
            let dur = if scale.reduce_motion { 1.0 } else { 220.0 / scale.speed.clamp(0.25, 4.0) };
            let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / dur).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - raw).powi(3);
            self.loupe_pill_side =
                self.loupe_pill_from + (self.loupe_pill_target - self.loupe_pill_from) * e;
            if raw >= 1.0 {
                self.loupe_pill_side = self.loupe_pill_target;
                self.loupe_pill_at = None;
            }
        }

        // 7. Smooth opacity fades for loupe & bottom bar auto-fade
        if dt > 0.0 {
            let _ = self.vis_x.step(dt, scale);
            let _ = self.vis_y.step(dt, scale);
            let _ = self.vis_w.step(dt, scale);
            let _ = self.vis_h.step(dt, scale);
            let _ = self.toolbar_y_spring.step(dt, scale);
            let _ = self.fmt_pill_x.step(dt, scale);
            let _ = self.fmt_pill_w.step(dt, scale);

            let alpha_step = (dt / 0.16).min(1.0);
            let lt = self.target_loupe_opacity();
            self.loupe_opacity += (lt - self.loupe_opacity) * alpha_step;
            if (self.loupe_opacity - lt).abs() < 0.01 {
                self.loupe_opacity = lt;
            }
            let bt = self.target_bottom_bar_opacity();
            self.bottom_bar_opacity += (bt - self.bottom_bar_opacity) * alpha_step;
            if (self.bottom_bar_opacity - bt).abs() < 0.01 {
                self.bottom_bar_opacity = bt;
            }
        }

        // 8. Ephemeral timers (copied badge 1400ms, hovered format clear 140ms)
        if let Some(until) = self.copied_badge_until
            && now >= until
        {
            self.copied_badge.clear();
            self.copied_badge_until = None;
        }
        if let Some(clear_at) = self.hovered_format_clear_at
            && now >= clear_at
        {
            self.hovered_format = None;
            self.hovered_format_clear_at = None;
        }

        CaptureEffect::None
    }

    pub fn handle_message(
        &mut self,
        msg: CaptureMessage,
        cfg: &ShellConfig,
        compositor: &UmbrielState,
    ) -> CaptureEffect {
        match msg {
            CaptureMessage::Noop => CaptureEffect::None,
            CaptureMessage::CloseRequested => self.request_close(),
            CaptureMessage::PointerEntered { screen, x, y } => {
                self.active_screen_name = screen.clone();
                self.on_pointer_moved(&screen, x, y, cfg, compositor);
                CaptureEffect::None
            }
            CaptureMessage::PointerMoved { screen, x, y } => {
                self.on_pointer_moved(&screen, x, y, cfg, compositor);
                CaptureEffect::None
            }
            CaptureMessage::LeftPressed { screen, x, y } => {
                self.on_left_pressed(&screen, x, y, cfg)
            }
            CaptureMessage::LeftReleased { screen, x, y } => {
                self.on_left_released(&screen, x, y, cfg)
            }
            CaptureMessage::RightPressed { screen, x, y } => {
                self.on_right_pressed(&screen, x, y, cfg)
            }
            CaptureMessage::WheelScrolled => {
                if self.mode == CaptureMode::ColorPicker {
                    self.cycle_color_format(cfg)
                } else {
                    CaptureEffect::None
                }
            }
            CaptureMessage::SelectTool(tool) => {
                self.commit_text_input();
                self.color_picker_open = false;
                self.delay_popup_open = false;
                self.active_tool = tool;
                self.sync_tool_clear_target();
                CaptureEffect::None
            }
            CaptureMessage::Undo => {
                self.undo_annotation();
                CaptureEffect::None
            }
            CaptureMessage::Redo => {
                self.redo_annotation();
                CaptureEffect::None
            }
            CaptureMessage::ToggleColorPicker => {
                self.delay_popup_open = false;
                self.color_picker_open = !self.color_picker_open;
                if self.color_picker_open {
                    self.hex_input = self.active_color.clone();
                }
                CaptureEffect::None
            }
            CaptureMessage::PickAnnotationColor(hex, close_popover) => {
                let upper = hex.to_ascii_uppercase();
                self.active_color = upper.clone();
                self.hex_input = upper;
                if close_popover {
                    self.color_picker_open = false;
                }
                CaptureEffect::None
            }
            CaptureMessage::StartEyedrop => {
                self.prev_tool_before_eyedrop = if self.active_tool == AnnotationTool::Select {
                    AnnotationTool::Pen
                } else {
                    self.active_tool
                };
                self.active_tool = AnnotationTool::Eyedrop;
                self.color_picker_open = false;
                self.sync_tool_clear_target();
                CaptureEffect::None
            }
            CaptureMessage::HexInputChanged(val) => {
                self.hex_input = val.clone();
                let trimmed = val.trim();
                if is_valid_hex6(trimmed) {
                    self.active_color = trimmed.to_ascii_uppercase();
                }
                CaptureEffect::None
            }
            CaptureMessage::HexInputSubmitted => {
                let trimmed = self.hex_input.trim().to_string();
                if is_valid_hex6(&trimmed) {
                    let upper = trimmed.to_ascii_uppercase();
                    self.active_color = upper.clone();
                    self.hex_input = upper;
                    self.color_picker_open = false;
                }
                CaptureEffect::None
            }
            CaptureMessage::CycleStrokeWidth => {
                self.stroke_width = if self.stroke_width <= 3.0 {
                    6.0
                } else if self.stroke_width <= 6.0 {
                    10.0
                } else {
                    3.0
                };
                CaptureEffect::None
            }
            CaptureMessage::ToggleDelayPopup => {
                self.color_picker_open = false;
                self.delay_popup_open = !self.delay_popup_open;
                if self.delay_popup_open {
                    self.delay_input = format_delay_num(self.retake_delay);
                }
                CaptureEffect::None
            }
            CaptureMessage::DelayInputChanged(s) => {
                self.delay_input = s.clone();
                if let Ok(n) = s.trim().parse::<f32>()
                    && n.is_finite()
                {
                    self.retake_delay = ((n.clamp(0.0, 9999.0)) * 100.0).round() / 100.0;
                }
                CaptureEffect::None
            }
            CaptureMessage::SetRetakeDelay(val) => {
                self.retake_delay = (val.clamp(0.0, 10.0) * 10.0).round() / 10.0;
                self.delay_input = format_delay_num(self.retake_delay);
                CaptureEffect::None
            }
            CaptureMessage::RequestRetake => self.start_retake(),
            CaptureMessage::SelectFullScreen => {
                self.select_full_screen();
                CaptureEffect::None
            }
            CaptureMessage::CommitScreenshot { save, copy } => {
                self.commit_text_input();
                CaptureEffect::CommitScreenshot { save, copy }
            }
            CaptureMessage::CommitRecord => CaptureEffect::CommitRecord,
            CaptureMessage::BottomBarHovered(hov) => {
                self.bottom_bar_hovered = hov;
                CaptureEffect::None
            }
            CaptureMessage::DockHovered(hov) => {
                self.dock_hovered = hov;
                CaptureEffect::None
            }
            CaptureMessage::SetColorFormat(fmt) => self.set_color_format(&fmt),
            CaptureMessage::HoverColorFormat(fmt) => {
                if let Some(f) = fmt {
                    self.hovered_format = Some(f);
                    self.hovered_format_clear_at = None;
                } else {
                    self.hovered_format_clear_at =
                        Some(Instant::now() + Duration::from_millis(140));
                }
                CaptureEffect::None
            }
            CaptureMessage::ClickRecentColor { hex, keep_open } => {
                let keep = keep_open || self.modifiers.shift();
                self.copy_swatch_color(&hex, keep, cfg)
            }
            CaptureMessage::TextInputChanged(s) => {
                self.text_input_value = s;
                CaptureEffect::None
            }
            CaptureMessage::TextInputSubmitted => {
                self.commit_text_input();
                CaptureEffect::None
            }
        }
    }

    pub fn handle_key(
        &mut self,
        key: keyboard::Key,
        modifiers: keyboard::Modifiers,
        cfg: &ShellConfig,
    ) -> CaptureEffect {
        use keyboard::{Key, key::Named};

        self.modifiers = modifiers;
        match key {
            Key::Named(Named::Escape) => {
                if self.text_input_active {
                    self.text_input_active = false;
                    self.text_input_value.clear();
                    return CaptureEffect::None;
                }
                if self.delay_popup_open {
                    self.delay_popup_open = false;
                    return CaptureEffect::None;
                }
                if self.color_picker_open {
                    self.color_picker_open = false;
                    return CaptureEffect::None;
                }
                self.request_close()
            }
            Key::Named(Named::Enter) => {
                if self.text_input_active {
                    self.commit_text_input();
                    return CaptureEffect::None;
                }
                match self.mode {
                    CaptureMode::Screenshot => CaptureEffect::CommitScreenshot {
                        save: true,
                        copy: cfg.screenshots.copy_to_clipboard,
                    },
                    CaptureMode::Record => CaptureEffect::CommitRecord,
                    CaptureMode::ColorPicker => self.commit_color_pick(false, cfg),
                }
            }
            Key::Character(ref ch)
                if modifiers.control() && ch.eq_ignore_ascii_case("c") && !self.text_input_active =>
            {
                if self.mode == CaptureMode::Screenshot {
                    CaptureEffect::CommitScreenshot {
                        save: false,
                        copy: true,
                    }
                } else {
                    CaptureEffect::None
                }
            }
            Key::Character(ref ch)
                if modifiers.control() && ch.eq_ignore_ascii_case("z") && !self.text_input_active =>
            {
                if modifiers.shift() {
                    self.redo_annotation();
                } else {
                    self.undo_annotation();
                }
                CaptureEffect::None
            }
            Key::Character(ref ch)
                if modifiers.control() && ch.eq_ignore_ascii_case("y") && !self.text_input_active =>
            {
                self.redo_annotation();
                CaptureEffect::None
            }
            Key::Named(Named::Tab)
                if self.mode == CaptureMode::ColorPicker && !self.text_input_active =>
            {
                self.cycle_color_format(cfg)
            }
            Key::Character(ref ch)
                if ch == " "
                    && self.mode == CaptureMode::ColorPicker
                    && !self.text_input_active =>
            {
                self.cycle_color_format(cfg)
            }
            Key::Named(Named::ArrowLeft | Named::ArrowRight | Named::ArrowUp | Named::ArrowDown)
                if self.mode == CaptureMode::ColorPicker && self.ready =>
            {
                let step = if modifiers.shift() { 10.0 } else { 1.0 };
                let (dx, dy) = match key {
                    Key::Named(Named::ArrowLeft) => (-step, 0.0),
                    Key::Named(Named::ArrowRight) => (step, 0.0),
                    Key::Named(Named::ArrowUp) => (0.0, -step),
                    Key::Named(Named::ArrowDown) => (0.0, step),
                    _ => (0.0, 0.0),
                };
                if let Some(slot) = self.pointer_slot().cloned() {
                    self.pointer_x = (self.pointer_x + dx).clamp(0.0, (slot.width - 1.0).max(0.0));
                    self.pointer_y = (self.pointer_y + dy).clamp(0.0, (slot.height - 1.0).max(0.0));
                    self.has_pointer_pos = true;
                    self.resample_at_pointer();
                    self.update_loupe_orientation(slot.width, slot.height, false);
                }
                CaptureEffect::None
            }
            _ => CaptureEffect::None,
        }
    }

    fn pointer_slot(&self) -> Option<&CaptureOutputSlot> {
        self.outputs
            .iter()
            .find(|o| o.output_name == self.pointer_screen)
            .or_else(|| self.toolbar_host_slot())
    }

    fn slot_offset(&self, screen: &str) -> (f32, f32, f32, f32) {
        self.outputs
            .iter()
            .find(|o| o.output_name == screen)
            .map(|o| {
                (
                    o.virtual_x - self.virtual_x,
                    o.virtual_y - self.virtual_y,
                    o.width,
                    o.height,
                )
            })
            .unwrap_or((0.0, 0.0, self.virtual_w, self.virtual_h))
    }

    fn on_pointer_moved(
        &mut self,
        screen: &str,
        lx: f32,
        ly: f32,
        cfg: &ShellConfig,
        compositor: &UmbrielState,
    ) {
        let (off_x, off_y, sw, sh) = self.slot_offset(screen);
        self.active_screen_name = screen.to_string();
        self.pointer_screen = screen.to_string();
        self.pointer_x = lx.clamp(0.0, sw);
        self.pointer_y = ly.clamp(0.0, sh);
        self.has_pointer_pos = true;

        if self.mode == CaptureMode::ColorPicker
            || (self.mode == CaptureMode::Screenshot && self.active_tool == AnnotationTool::Eyedrop)
        {
            self.resample_at_pointer();
            self.update_loupe_orientation(sw, sh, false);
        }

        let gx = (lx + off_x).clamp(0.0, self.virtual_w);
        let gy = (ly + off_y).clamp(0.0, self.virtual_h);

        // Update hovered window for window snapping
        if !self.left_down {
            self.update_hovered_window(gx, gy, cfg, compositor);
            return;
        }

        if self.cancelled_by_right_click {
            return;
        }

        if self.mode == CaptureMode::ColorPicker
            || (self.mode == CaptureMode::Screenshot && self.active_tool == AnnotationTool::Eyedrop)
        {
            return;
        }

        // Break out of window-snap click if dragged > 6px
        if self.snapped_on_press {
            if (gx - self.start_x).hypot(gy - self.start_y) > 6.0 {
                self.snapped_on_press = false;
                self.pending_snap = None;
                self.selecting = true;
                self.has_selection = true;
                self.sel_x = self.start_x;
                self.sel_y = self.start_y;
                self.sel_w = 0.0;
                self.sel_h = 0.0;
                self.snap_vis_to_sel();
            } else {
                return;
            }
        }

        // Move existing selection
        if self.moving_selection {
            self.sel_x = (gx - self.move_off_x).clamp(0.0, (self.virtual_w - self.sel_w).max(0.0));
            self.sel_y = (gy - self.move_off_y).clamp(0.0, (self.virtual_h - self.sel_h).max(0.0));
            self.set_vis_targets();
            return;
        }

        // Dragging a new selection rectangle
        if self.selecting {
            let move_is_ctrl = cfg.screenshots.move_key.eq_ignore_ascii_case("ctrl");
            let move_held = if move_is_ctrl {
                self.modifiers.control()
            } else {
                self.modifiers.shift()
            };
            let square_held = if move_is_ctrl {
                self.modifiers.shift()
            } else {
                self.modifiers.control()
            };

            if move_held {
                let step_x = gx - self.last_drag_x;
                let step_y = gy - self.last_drag_y;
                let nx = (self.sel_x + step_x).clamp(0.0, (self.virtual_w - self.sel_w).max(0.0));
                let ny = (self.sel_y + step_y).clamp(0.0, (self.virtual_h - self.sel_h).max(0.0));
                let adx = nx - self.sel_x;
                let ady = ny - self.sel_y;
                self.sel_x = nx;
                self.sel_y = ny;
                self.start_x += adx;
                self.start_y += ady;
            } else {
                let mut dx = gx - self.start_x;
                let mut dy = gy - self.start_y;
                if square_held {
                    let side = dx.abs().max(dy.abs());
                    dx = if dx < 0.0 { -side } else { side };
                    dy = if dy < 0.0 { -side } else { side };
                }
                let x1 = self.start_x;
                let y1 = self.start_y;
                let x2 = (x1 + dx).clamp(0.0, self.virtual_w);
                let y2 = (y1 + dy).clamp(0.0, self.virtual_h);
                self.sel_x = x1.min(x2);
                self.sel_y = y1.min(y2);
                self.sel_w = (x2 - x1).abs();
                self.sel_h = (y2 - y1).abs();
            }
            self.last_drag_x = gx;
            self.last_drag_y = gy;
            self.set_vis_targets();
            return;
        }

        // Active annotation drawing / erasing
        if self.mode == CaptureMode::Screenshot {
            if self.active_tool == AnnotationTool::Eraser {
                self.erase_near(gx, gy);
                return;
            }
            if let Some(cur) = &mut self.current_stroke {
                match cur {
                    Annotation::Pen { points, .. } | Annotation::Highlighter { points, .. } => {
                        if points
                            .last()
                            .is_none_or(|&(px, py)| (gx - px).hypot(gy - py) >= 1.5)
                        {
                            points.push((gx, gy));
                        }
                    }
                    Annotation::Line { x2, y2, .. } | Annotation::Arrow { x2, y2, .. } => {
                        *x2 = gx;
                        *y2 = gy;
                    }
                    Annotation::Rect { x, y, w, h, .. }
                    | Annotation::Ellipse { x, y, w, h, .. } => {
                        *w = gx - *x;
                        *h = gy - *y;
                    }
                    _ => {}
                }
            }
        }
    }

    fn on_left_pressed(
        &mut self,
        screen: &str,
        lx: f32,
        ly: f32,
        cfg: &ShellConfig,
    ) -> CaptureEffect {
        let (off_x, off_y, sw, sh) = self.slot_offset(screen);
        self.left_down = true;
        self.cancelled_by_right_click = false;
        self.color_picker_open = false;
        self.delay_popup_open = false;
        self.pointer_screen = screen.to_string();
        self.pointer_x = lx.clamp(0.0, sw);
        self.pointer_y = ly.clamp(0.0, sh);
        self.has_pointer_pos = true;

        if self.mode == CaptureMode::ColorPicker {
            self.resample_at_pointer();
            return self.commit_color_pick(self.modifiers.shift(), cfg);
        }

        if self.mode == CaptureMode::Screenshot && self.active_tool == AnnotationTool::Eyedrop {
            self.resample_at_pointer();
            if let Some(sample) = &self.sample {
                self.active_color = sample.hex.clone();
                self.hex_input = sample.hex.clone();
            }
            self.active_tool = self.prev_tool_before_eyedrop;
            self.sync_tool_clear_target();
            return CaptureEffect::None;
        }

        let gx = (lx + off_x).clamp(0.0, self.virtual_w);
        let gy = (ly + off_y).clamp(0.0, self.virtual_h);

        if self.text_input_active {
            self.commit_text_input();
        }

        if self.mode == CaptureMode::Record || self.active_tool == AnnotationTool::Select {
            // 1. Inside existing selection -> drag-move
            if self.has_selection
                && self.sel_w >= 4.0
                && self.sel_h >= 4.0
                && gx >= self.sel_x
                && gx <= self.sel_x + self.sel_w
                && gy >= self.sel_y
                && gy <= self.sel_y + self.sel_h
            {
                self.moving_selection = true;
                self.move_off_x = gx - self.sel_x;
                self.move_off_y = gy - self.sel_y;
                return CaptureEffect::None;
            }

            // 2. Window snap candidate
            if !self.has_selection
                && cfg.screenshots.window_snap
                && let Some(hw) = self.hovered_window
            {
                self.snapped_on_press = true;
                self.pending_snap = Some(hw);
                self.start_x = gx;
                self.start_y = gy;
                self.last_drag_x = gx;
                self.last_drag_y = gy;
                return CaptureEffect::None;
            }

            // 3. Start manual region drag
            self.selecting = true;
            self.has_selection = true;
            self.start_x = gx;
            self.start_y = gy;
            self.last_drag_x = gx;
            self.last_drag_y = gy;
            self.sel_x = gx;
            self.sel_y = gy;
            self.sel_w = 0.0;
            self.sel_h = 0.0;
            self.snap_vis_to_sel();
            return CaptureEffect::None;
        }

        // Screenshot annotation tools
        match self.active_tool {
            AnnotationTool::Pen => {
                self.current_stroke = Some(Annotation::Pen {
                    color: self.active_color.clone(),
                    width: self.stroke_width,
                    points: vec![(gx, gy)],
                });
            }
            AnnotationTool::Highlighter => {
                self.current_stroke = Some(Annotation::Highlighter {
                    color: self.active_color.clone(),
                    width: self.stroke_width * 3.2,
                    points: vec![(gx, gy)],
                });
            }
            AnnotationTool::Line => {
                self.current_stroke = Some(Annotation::Line {
                    color: self.active_color.clone(),
                    width: self.stroke_width,
                    x1: gx,
                    y1: gy,
                    x2: gx,
                    y2: gy,
                });
            }
            AnnotationTool::Arrow => {
                self.current_stroke = Some(Annotation::Arrow {
                    color: self.active_color.clone(),
                    width: self.stroke_width,
                    x1: gx,
                    y1: gy,
                    x2: gx,
                    y2: gy,
                });
            }
            AnnotationTool::Rect => {
                self.current_stroke = Some(Annotation::Rect {
                    color: self.active_color.clone(),
                    width: self.stroke_width,
                    x: gx,
                    y: gy,
                    w: 0.0,
                    h: 0.0,
                });
            }
            AnnotationTool::Ellipse => {
                self.current_stroke = Some(Annotation::Ellipse {
                    color: self.active_color.clone(),
                    width: self.stroke_width,
                    x: gx,
                    y: gy,
                    w: 0.0,
                    h: 0.0,
                });
            }
            AnnotationTool::Text => {
                self.text_input_active = true;
                self.text_input_x = gx;
                self.text_input_y = gy;
                self.text_input_value.clear();
                return CaptureEffect::FocusInput(capture_inline_text_id());
            }
            AnnotationTool::Number => {
                let num = self.next_stamp_num;
                self.next_stamp_num = self.next_stamp_num.saturating_add(1);
                self.annotations.push(Annotation::Number {
                    color: self.active_color.clone(),
                    x: gx,
                    y: gy,
                    radius: 14.0,
                    value: num,
                });
                self.redo_stack.clear();
            }
            AnnotationTool::Eraser => {
                self.erase_near(gx, gy);
            }
            AnnotationTool::Select | AnnotationTool::Eyedrop => {}
        }

        CaptureEffect::None
    }

    fn on_left_released(
        &mut self,
        _screen: &str,
        _lx: f32,
        _ly: f32,
        cfg: &ShellConfig,
    ) -> CaptureEffect {
        self.left_down = false;
        if self.cancelled_by_right_click {
            self.cancelled_by_right_click = false;
            return CaptureEffect::None;
        }

        if self.snapped_on_press {
            self.snapped_on_press = false;
            if let Some(hw) = self.pending_snap.take() {
                self.sel_x = hw.x;
                self.sel_y = hw.y;
                self.sel_w = hw.w;
                self.sel_h = hw.h;
                self.has_selection = true;
                self.hovered_window = None;
                self.hovered_win_id.clear();
                self.snap_vis_to_sel();
                if self.mode == CaptureMode::Screenshot && cfg.screenshots.instant_on_release {
                    return CaptureEffect::CommitScreenshot {
                        save: true,
                        copy: cfg.screenshots.copy_to_clipboard,
                    };
                }
                if self.mode == CaptureMode::Record {
                    return CaptureEffect::CommitRecord;
                }
            }
            return CaptureEffect::None;
        }

        if self.moving_selection {
            self.moving_selection = false;
            return CaptureEffect::None;
        }

        if self.selecting {
            self.selecting = false;
            if self.sel_w < 4.0 || self.sel_h < 4.0 {
                self.has_selection = false;
                self.sel_w = 0.0;
                self.sel_h = 0.0;
            } else if self.mode == CaptureMode::Screenshot && cfg.screenshots.instant_on_release {
                return CaptureEffect::CommitScreenshot {
                    save: true,
                    copy: cfg.screenshots.copy_to_clipboard,
                };
            } else if self.mode == CaptureMode::Record {
                return CaptureEffect::CommitRecord;
            }
            return CaptureEffect::None;
        }

        if let Some(stroke) = self.current_stroke.take() {
            let valid = match &stroke {
                Annotation::Pen { points, .. } | Annotation::Highlighter { points, .. } => {
                    !points.is_empty()
                }
                Annotation::Line { x1, y1, x2, y2, .. }
                | Annotation::Arrow { x1, y1, x2, y2, .. } => {
                    (*x2 - *x1).hypot(*y2 - *y1) >= 2.0
                }
                Annotation::Rect { w, h, .. } | Annotation::Ellipse { w, h, .. } => {
                    w.abs() >= 2.0 || h.abs() >= 2.0
                }
                _ => true,
            };
            if valid {
                self.annotations.push(stroke);
                self.redo_stack.clear();
            }
        }

        CaptureEffect::None
    }

    fn on_right_pressed(
        &mut self,
        screen: &str,
        lx: f32,
        ly: f32,
        cfg: &ShellConfig,
    ) -> CaptureEffect {
        let (_, _, sw, sh) = self.slot_offset(screen);
        self.pointer_screen = screen.to_string();
        self.pointer_x = lx.clamp(0.0, sw);
        self.pointer_y = ly.clamp(0.0, sh);
        self.has_pointer_pos = true;

        if self.mode == CaptureMode::ColorPicker {
            self.resample_at_pointer();
            return self.commit_color_pick(true, cfg);
        }

        // Right-click chord while holding Left button: cancel in-progress stroke/drag
        if self.left_down {
            self.cancelled_by_right_click = true;
            if self.current_stroke.is_some() {
                self.current_stroke = None;
            } else {
                self.selecting = false;
                self.moving_selection = false;
                self.snapped_on_press = false;
                self.pending_snap = None;
                self.has_selection = false;
                self.sel_w = 0.0;
                self.sel_h = 0.0;
            }
            return CaptureEffect::None;
        }

        if self.text_input_active {
            self.text_input_active = false;
            self.text_input_value.clear();
            return CaptureEffect::None;
        }

        if self.has_selection {
            self.has_selection = false;
            self.sel_w = 0.0;
            self.sel_h = 0.0;
            return CaptureEffect::None;
        }

        self.request_close()
    }

    fn update_hovered_window(
        &mut self,
        gx: f32,
        gy: f32,
        cfg: &ShellConfig,
        compositor: &UmbrielState,
    ) {
        if !cfg.screenshots.window_snap
            || self.mode == CaptureMode::ColorPicker
            || self.has_selection
            || (self.mode != CaptureMode::Record && self.active_tool != AnnotationTool::Select)
        {
            self.hovered_window = None;
            self.hovered_win_id.clear();
            return;
        }

        let mut best: Option<(i32, String, SnapRect)> = None;
        for w in &compositor.windows {
            if !w.visible || w.minimized || w.tab_hidden || w.w <= 0.0 || w.h <= 0.0 {
                continue;
            }
            let x1 = (w.x as f32 - self.virtual_x).clamp(0.0, self.virtual_w);
            let y1 = (w.y as f32 - self.virtual_y).clamp(0.0, self.virtual_h);
            let x2 = ((w.x + w.w) as f32 - self.virtual_x).clamp(0.0, self.virtual_w);
            let y2 = ((w.y + w.h) as f32 - self.virtual_y).clamp(0.0, self.virtual_h);
            let rw = x2 - x1;
            let rh = y2 - y1;
            if rw < 4.0 || rh < 4.0 {
                continue;
            }
            if gx >= x1 && gx <= x2 && gy >= y1 && gy <= y2 {
                let score = (if w.focused || w.active { 2 } else { 0 })
                    + (if w.floating { 1 } else { 0 });
                if best.as_ref().is_none_or(|(s, _, _)| score > *s) {
                    best = Some((
                        score,
                        w.id.clone(),
                        SnapRect {
                            x: x1,
                            y: y1,
                            w: rw,
                            h: rh,
                        },
                    ));
                }
            }
        }

        if let Some((_, id, rect)) = best {
            if self.hovered_win_id != id {
                self.hovered_win_id = id;
                self.snap_pad = 24.0;
                self.snap_anim_at = Some(Instant::now());
            }
            self.hovered_window = Some(rect);
        } else {
            self.hovered_window = None;
            self.hovered_win_id.clear();
        }
    }

    pub fn select_full_screen(&mut self) {
        if let Some(slot) = self.toolbar_host_slot().cloned() {
            self.sel_x = slot.virtual_x - self.virtual_x;
            self.sel_y = slot.virtual_y - self.virtual_y;
            self.sel_w = slot.width;
            self.sel_h = slot.height;
        } else {
            self.sel_x = 0.0;
            self.sel_y = 0.0;
            self.sel_w = self.virtual_w;
            self.sel_h = self.virtual_h;
        }
        self.has_selection = true;
        self.set_vis_targets();
    }

    pub fn commit_text_input(&mut self) {
        if !self.text_input_active {
            return;
        }
        let trimmed = self.text_input_value.trim().to_string();
        if !trimmed.is_empty() {
            let font_sz = if self.stroke_width <= 3.0 {
                18.0
            } else if self.stroke_width <= 6.0 {
                24.0
            } else {
                32.0
            };
            self.annotations.push(Annotation::Text {
                color: self.active_color.clone(),
                size: font_sz,
                x: self.text_input_x,
                y: self.text_input_y,
                text: trimmed,
            });
            self.redo_stack.clear();
        }
        self.text_input_active = false;
        self.text_input_value.clear();
    }

    pub fn undo_annotation(&mut self) {
        if let Some(last) = self.annotations.pop() {
            self.redo_stack.push(last);
        }
    }

    pub fn redo_annotation(&mut self) {
        if let Some(item) = self.redo_stack.pop() {
            self.annotations.push(item);
        }
    }

    pub fn erase_near(&mut self, gx: f32, gy: f32) {
        let thresh = 20.0f32;
        let mut kept = Vec::with_capacity(self.annotations.len());
        let mut removed = Vec::new();
        for ann in self.annotations.drain(..) {
            let hit = match &ann {
                Annotation::Pen { points, .. } | Annotation::Highlighter { points, .. } => {
                    points.iter().any(|&(px, py)| (px - gx).hypot(py - gy) < thresh)
                }
                Annotation::Text { x, y, .. } | Annotation::Number { x, y, .. } => {
                    (*x - gx).hypot(*y - gy) < thresh + 10.0
                }
                Annotation::Line { x1, y1, x2, y2, .. }
                | Annotation::Arrow { x1, y1, x2, y2, .. } => {
                    let mx = (*x1 + *x2) * 0.5;
                    let my = (*y1 + *y2) * 0.5;
                    (mx - gx).hypot(my - gy) < thresh + 12.0
                        || (*x1 - gx).hypot(*y1 - gy) < thresh
                        || (*x2 - gx).hypot(*y2 - gy) < thresh
                }
                Annotation::Rect { x, y, w, h, .. } | Annotation::Ellipse { x, y, w, h, .. } => {
                    let x2 = *x + *w;
                    let y2 = *y + *h;
                    let mx = (*x + x2) * 0.5;
                    let my = (*y + y2) * 0.5;
                    (mx - gx).hypot(my - gy) < thresh + 12.0
                        || (*x - gx).hypot(*y - gy) < thresh
                        || (x2 - gx).hypot(y2 - gy) < thresh
                }
            };
            if hit {
                removed.push(ann);
            } else {
                kept.push(ann);
            }
        }
        self.annotations = kept;
        if !removed.is_empty() {
            self.redo_stack.extend(removed);
        }
    }

    pub fn resample_at_pointer(&mut self) {
        let Some(frame) = &self.frozen_frame else {
            return;
        };
        let (off_x, off_y, _, _) = self.slot_offset(&self.pointer_screen);
        let vx = self.pointer_x + off_x;
        let vy = self.pointer_y + off_y;
        self.sample = Some(frame.sample_pixel_info_scaled(
            vx,
            vy,
            self.virtual_w,
            self.virtual_h,
            4, // 9x9 grid
        ));
    }

    fn update_loupe_orientation(&mut self, view_w: f32, view_h: f32, snap: bool) {
        let r_pin = 70.0f32;
        let tip_dist = (r_pin - 10.0) * std::f32::consts::SQRT_2 + 10.0 + 24.0;
        let flip_down = (self.pointer_y - tip_dist - r_pin - 6.0 - 36.0 - 10.0) < 0.0;
        let near_left = (self.pointer_x - r_pin - 48.0) < 0.0;
        let near_right = (self.pointer_x + r_pin + 48.0) > view_w;

        let target_angle = if flip_down {
            if near_left {
                -3.0 * FRAC_PI_4
            } else if near_right {
                -FRAC_PI_4
            } else {
                -FRAC_PI_2
            }
        } else if near_left {
            3.0 * FRAC_PI_4
        } else if near_right {
            FRAC_PI_4
        } else {
            FRAC_PI_2
        };
        let target_pill = if flip_down { 1.0 } else { -1.0 };

        if snap {
            self.loupe_tip_angle = target_angle;
            self.loupe_target_angle = target_angle;
            self.loupe_angle_at = None;
            self.loupe_pill_side = target_pill;
            self.loupe_pill_target = target_pill;
            self.loupe_pill_at = None;
            return;
        }

        // Shortest-arc angular delta
        let mut diff = (target_angle - self.loupe_target_angle) % (2.0 * PI);
        if diff > PI {
            diff -= 2.0 * PI;
        } else if diff < -PI {
            diff += 2.0 * PI;
        }
        if diff.abs() > 0.01 {
            let mut cur_diff = (target_angle - self.loupe_tip_angle) % (2.0 * PI);
            if cur_diff > PI {
                cur_diff -= 2.0 * PI;
            } else if cur_diff < -PI {
                cur_diff += 2.0 * PI;
            }
            self.loupe_angle_from = self.loupe_tip_angle;
            self.loupe_target_angle = self.loupe_tip_angle + cur_diff;
            self.loupe_angle_at = Some(Instant::now());
        }
        if (target_pill - self.loupe_pill_target).abs() > 0.01 {
            self.loupe_pill_from = self.loupe_pill_side;
            self.loupe_pill_target = target_pill;
            self.loupe_pill_at = Some(Instant::now());
        }
        let _ = view_h;
    }

    fn set_color_format(&mut self, fmt: &str) -> CaptureEffect {
        let norm = match fmt.trim().to_ascii_lowercase().as_str() {
            "rgb" => "rgb",
            "hsl" => "hsl",
            _ => "hex",
        };
        self.color_format_override = Some(norm.to_string());
        self.sync_fmt_pill(false);
        CaptureEffect::PersistColorFormat(norm.to_string())
    }

    fn cycle_color_format(&mut self, cfg: &ShellConfig) -> CaptureEffect {
        let next = match self.active_color_format(cfg) {
            "hex" => "rgb",
            "rgb" => "hsl",
            _ => "hex",
        };
        self.set_color_format(next)
    }

    fn sync_fmt_pill(&mut self, snap: bool) {
        let idx = match self.color_format_override.as_deref().unwrap_or("hex") {
            "rgb" => 1.0,
            "hsl" => 2.0,
            _ => 0.0,
        };
        let tx = idx * (44.0 + 4.0);
        if snap {
            self.fmt_pill_x.snap(tx);
            self.fmt_pill_w.snap(44.0);
        } else {
            self.fmt_pill_x.set_target(tx);
            self.fmt_pill_w.set_target(44.0);
        }
    }

    fn commit_color_pick(&mut self, keep_open: bool, cfg: &ShellConfig) -> CaptureEffect {
        let Some((hex, formatted)) = self.format_current_sample(cfg) else {
            return CaptureEffect::None;
        };
        if keep_open {
            self.copied_badge = format!("Copied {formatted}");
            self.copied_badge_until = Some(Instant::now() + Duration::from_millis(1400));
        }
        CaptureEffect::CopyColor {
            hex,
            formatted,
            keep_open,
        }
    }

    fn copy_swatch_color(&mut self, hex: &str, keep_open: bool, cfg: &ShellConfig) -> CaptureEffect {
        let upper = hex.trim().to_ascii_uppercase();
        let (r, g, b) = expd_core::util::parse_hex_rgb(&upper).unwrap_or((0, 0, 0));
        let formatted = format_rgb_color(r, g, b, self.active_color_format(cfg));
        if keep_open {
            self.copied_badge = format!("Copied {formatted}");
            self.copied_badge_until = Some(Instant::now() + Duration::from_millis(1400));
        }
        CaptureEffect::CopyColor {
            hex: upper,
            formatted,
            keep_open,
        }
    }

    fn start_scrim_to(&mut self, target: f32, now: Instant) {
        self.scrim_from = self.scrim_alpha;
        self.scrim_target = target;
        self.scrim_anim_at = Some(now);
    }

    fn sync_tool_clear_target(&mut self) {
        let target = if self.mode == CaptureMode::Screenshot
            && self.active_tool != AnnotationTool::Select
        {
            1.0
        } else {
            0.0
        };
        if (target - self.tool_clear_target).abs() > 0.01 {
            self.tool_clear_from = self.tool_clear_progress;
            self.tool_clear_target = target;
            self.tool_clear_anim_at = Some(Instant::now());
        }
    }

    fn snap_vis_to_sel(&mut self) {
        self.vis_x.snap(self.sel_x);
        self.vis_y.snap(self.sel_y);
        self.vis_w.snap(self.sel_w);
        self.vis_h.snap(self.sel_h);
    }

    fn set_vis_targets(&mut self) {
        self.vis_x.set_target(self.sel_x);
        self.vis_y.set_target(self.sel_y);
        self.vis_w.set_target(self.sel_w);
        self.vis_h.set_target(self.sel_h);
    }

    /// Compute `(geometry, output_name, local_x, local_y, width, height)` for `wf-recorder`.
    pub fn record_region_spec(&self) -> (Option<String>, String, i32, i32, i32, i32) {
        if self.has_selection && self.sel_w >= 4.0 && self.sel_h >= 4.0 {
            let gx = (self.sel_x + self.virtual_x).round() as i32;
            let gy = (self.sel_y + self.virtual_y).round() as i32;
            // Even dimensions required by H.264 / yuv420p
            let gw = ((self.sel_w.round() as i32) & !1).max(2);
            let gh = ((self.sel_h.round() as i32) & !1).max(2);
            let cx = gx as f32 + gw as f32 * 0.5;
            let cy = gy as f32 + gh as f32 * 0.5;
            let chosen = self
                .outputs
                .iter()
                .find(|o| {
                    cx >= o.virtual_x
                        && cx <= o.virtual_x + o.width
                        && cy >= o.virtual_y
                        && cy <= o.virtual_y + o.height
                })
                .or_else(|| self.toolbar_host_slot());
            let (out_name, lx, ly) = chosen
                .map(|o| {
                    (
                        o.output_name.clone(),
                        gx - o.virtual_x.round() as i32,
                        gy - o.virtual_y.round() as i32,
                    )
                })
                .unwrap_or_else(|| (self.active_screen_name.clone(), gx, gy));
            (
                Some(format!("{gx},{gy} {gw}x{gh}")),
                out_name,
                lx,
                ly,
                gw,
                gh,
            )
        } else {
            let out_name = self
                .toolbar_host_slot()
                .map(|o| o.output_name.clone())
                .unwrap_or_else(|| self.active_screen_name.clone());
            (None, out_name, 0, 0, 0, 0)
        }
    }

    pub fn view_for_surface<'a>(
        &'a self,
        surface_id: window::Id,
        cfg: &'a ShellConfig,
        theme: &'a ExpdTheme,
    ) -> Element<'a, CaptureMessage> {
        let Some(slot) = self.outputs.iter().find(|o| o.surface_id == surface_id) else {
            return Space::new()
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        };

        let is_host = self.is_toolbar_host(slot);
        let frozen_img: Option<Element<'a, CaptureMessage>> =
            if self.mode != CaptureMode::Record {
                slot.frozen_handle.clone().map(|h| {
                    Image::new(h)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(iced::ContentFit::Fill)
                        .opacity(self.opacity.clamp(0.0, 1.0))
                        .into()
                })
            } else {
                None
            };

        let overlay_canvas = canvas::capture_canvas_view(self, slot, theme);

        let top_bar: Option<Element<'a, CaptureMessage>> =
            if is_host && self.ready && self.mode == CaptureMode::Screenshot {
                Some(toolbars::annotation_toolbar(self, theme))
            } else {
                None
            };

        let color_popover: Option<Element<'a, CaptureMessage>> = if is_host
            && self.ready
            && self.mode == CaptureMode::Screenshot
            && self.color_picker_open
        {
            Some(toolbars::color_picker_popover(self, theme))
        } else {
            None
        };

        let bottom_bar: Option<Element<'a, CaptureMessage>> = if is_host && self.ready {
            match self.mode {
                CaptureMode::Screenshot | CaptureMode::Record => {
                    Some(toolbars::screenshot_action_toolbar(self, theme))
                }
                CaptureMode::ColorPicker => Some(toolbars::color_picker_dock(self, cfg, theme)),
            }
        } else {
            None
        };

        let delay_popup: Option<Element<'a, CaptureMessage>> = if is_host
            && self.ready
            && self.mode == CaptureMode::Screenshot
            && self.delay_popup_open
        {
            Some(toolbars::delay_retake_popup(self, theme))
        } else {
            None
        };

        let off_x = slot.virtual_x - self.virtual_x;
        let off_y = slot.virtual_y - self.virtual_y;
        let inline_text: Option<(Point, Element<'a, CaptureMessage>)> =
            if self.text_input_active && self.mode == CaptureMode::Screenshot {
                let lx = self.text_input_x - off_x;
                let ly = self.text_input_y - off_y;
                if lx >= -20.0 && ly >= -20.0 && lx <= slot.width && ly <= slot.height {
                    Some((
                        Point::new(lx.clamp(8.0, (slot.width - 150.0).max(8.0)), ly.clamp(8.0, (slot.height - 40.0).max(8.0))),
                        toolbars::inline_text_box(self, theme),
                    ))
                } else {
                    None
                }
            } else {
                None
            };

        let err_pill: Option<Element<'a, CaptureMessage>> = if is_host && self.error_state {
            Some(toolbars::error_pill(&self.error_message, theme))
        } else {
            None
        };

        let slide_p = self.toolbar_y_spring.value().clamp(0.0, 1.15);

        Element::new(CaptureOverlayHost {
            screen_name: slot.output_name.clone(),
            frozen_img,
            canvas: overlay_canvas,
            top_bar,
            color_popover,
            bottom_bar,
            delay_popup,
            inline_text,
            err_pill,
            toolbar_slide_p: slide_p,
        })
    }
}

// ───────────────────── Full-Screen CaptureOverlayHost Widget ─────────────────────

struct CaptureOverlayHost<'a> {
    screen_name: String,
    frozen_img: Option<Element<'a, CaptureMessage>>,
    canvas: Element<'a, CaptureMessage>,
    top_bar: Option<Element<'a, CaptureMessage>>,
    color_popover: Option<Element<'a, CaptureMessage>>,
    bottom_bar: Option<Element<'a, CaptureMessage>>,
    delay_popup: Option<Element<'a, CaptureMessage>>,
    inline_text: Option<(Point, Element<'a, CaptureMessage>)>,
    err_pill: Option<Element<'a, CaptureMessage>>,
    toolbar_slide_p: f32,
}

impl<'a> CaptureOverlayHost<'a> {
    fn child_list(&self) -> Vec<&Element<'a, CaptureMessage>> {
        let mut v = Vec::with_capacity(8);
        if let Some(f) = &self.frozen_img {
            v.push(f);
        }
        v.push(&self.canvas);
        if let Some(t) = &self.top_bar {
            v.push(t);
        }
        if let Some(p) = &self.color_popover {
            v.push(p);
        }
        if let Some(b) = &self.bottom_bar {
            v.push(b);
        }
        if let Some(d) = &self.delay_popup {
            v.push(d);
        }
        if let Some((_, it)) = &self.inline_text {
            v.push(it);
        }
        if let Some(e) = &self.err_pill {
            v.push(e);
        }
        v
    }

    fn child_list_mut(&mut self) -> Vec<&mut Element<'a, CaptureMessage>> {
        let mut v = Vec::with_capacity(8);
        if let Some(f) = &mut self.frozen_img {
            v.push(f);
        }
        v.push(&mut self.canvas);
        if let Some(t) = &mut self.top_bar {
            v.push(t);
        }
        if let Some(p) = &mut self.color_popover {
            v.push(p);
        }
        if let Some(b) = &mut self.bottom_bar {
            v.push(b);
        }
        if let Some(d) = &mut self.delay_popup {
            v.push(d);
        }
        if let Some((_, it)) = &mut self.inline_text {
            v.push(it);
        }
        if let Some(e) = &mut self.err_pill {
            v.push(e);
        }
        v
    }

    /// Number of background slots before interactive floating overlays (`frozen_img` + `canvas`).
    fn bg_count(&self) -> usize {
        if self.frozen_img.is_some() { 2 } else { 1 }
    }
}

#[derive(Default)]
struct CaptureHostState {
    cursor_inside: bool,
}

impl<'a> Widget<CaptureMessage, iced::Theme, iced::Renderer> for CaptureOverlayHost<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<CaptureHostState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(CaptureHostState::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.child_list().into_iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        let mut list = self.child_list_mut();
        tree.diff_children(&mut list);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let vp = limits.max();
        let full_lim = Limits::new(vp, vp);
        let free_lim = Limits::new(Size::ZERO, vp);
        let mut nodes = Vec::with_capacity(8);
        let mut idx = 0usize;

        if let Some(f) = &mut self.frozen_img {
            nodes.push(f.as_widget_mut().layout(&mut tree.children[idx], renderer, &full_lim));
            idx += 1;
        }
        nodes.push(
            self.canvas
                .as_widget_mut()
                .layout(&mut tree.children[idx], renderer, &full_lim),
        );
        idx += 1;

        let mut top_bottom_y = 64.0f32;
        if let Some(t) = &mut self.top_bar {
            let mut n = t
                .as_widget_mut()
                .layout(&mut tree.children[idx], renderer, &free_lim);
            let sz = n.size();
            let x = ((vp.width - sz.width) * 0.5).max(8.0);
            n.move_to_mut(Point::new(x, 18.0));
            top_bottom_y = 18.0 + sz.height;
            nodes.push(n);
            idx += 1;
        }

        if let Some(p) = &mut self.color_popover {
            let mut n = p
                .as_widget_mut()
                .layout(&mut tree.children[idx], renderer, &free_lim);
            let sz = n.size();
            let x = ((vp.width - sz.width) * 0.5).max(8.0);
            n.move_to_mut(Point::new(x, top_bottom_y + 8.0));
            nodes.push(n);
            idx += 1;
        }

        let mut bottom_top_y = vp.height - 80.0;
        if let Some(b) = &mut self.bottom_bar {
            let mut n = b
                .as_widget_mut()
                .layout(&mut tree.children[idx], renderer, &free_lim);
            let sz = n.size();
            let x = ((vp.width - sz.width) * 0.5).max(8.0);
            let y = (vp.height - sz.height - 28.0).max(8.0);
            n.move_to_mut(Point::new(x, y));
            bottom_top_y = y;
            nodes.push(n);
            idx += 1;
        }

        if let Some(d) = &mut self.delay_popup {
            let mut n = d
                .as_widget_mut()
                .layout(&mut tree.children[idx], renderer, &free_lim);
            let sz = n.size();
            let x = ((vp.width - sz.width) * 0.5).max(8.0);
            let y = (bottom_top_y - sz.height - 10.0).max(8.0);
            n.move_to_mut(Point::new(x, y));
            nodes.push(n);
            idx += 1;
        }

        if let Some((pt, it)) = &mut self.inline_text {
            let mut n = it
                .as_widget_mut()
                .layout(&mut tree.children[idx], renderer, &free_lim);
            n.move_to_mut(*pt);
            nodes.push(n);
            idx += 1;
        }

        if let Some(e) = &mut self.err_pill {
            let mut n = e
                .as_widget_mut()
                .layout(&mut tree.children[idx], renderer, &free_lim);
            let sz = n.size();
            let x = ((vp.width - sz.width) * 0.5).max(8.0);
            let y = ((vp.height - sz.height) * 0.5).max(8.0);
            n.move_to_mut(Point::new(x, y));
            nodes.push(n);
        }

        Node::with_children(vp, nodes)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, CaptureMessage>,
        viewport: &Rectangle,
    ) {
        let bg_n = self.bg_count();
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let mut children = self.child_list_mut();

        // Dispatch to floating overlays first (top-to-bottom in z-order) so they capture clicks
        for i in (bg_n..children.len()).rev() {
            children[i].as_widget_mut().update(
                &mut tree.children[i],
                event,
                layouts[i],
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }

        let over_floating = (bg_n..layouts.len()).any(|i| cursor.is_over(layouts[i].bounds()));
        if shell.is_event_captured() {
            return;
        }

        let state = tree.state.downcast_mut::<CaptureHostState>();
        match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if !state.cursor_inside {
                    state.cursor_inside = true;
                    shell.publish(CaptureMessage::PointerEntered {
                        screen: self.screen_name.clone(),
                        x: position.x,
                        y: position.y,
                    });
                } else {
                    shell.publish(CaptureMessage::PointerMoved {
                        screen: self.screen_name.clone(),
                        x: position.x,
                        y: position.y,
                    });
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.cursor_inside = false;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if !over_floating => {
                if let Some(pos) = cursor.position() {
                    shell.publish(CaptureMessage::LeftPressed {
                        screen: self.screen_name.clone(),
                        x: pos.x,
                        y: pos.y,
                    });
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let pos = cursor.position().unwrap_or(Point::ORIGIN);
                shell.publish(CaptureMessage::LeftReleased {
                    screen: self.screen_name.clone(),
                    x: pos.x,
                    y: pos.y,
                });
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if !over_floating => {
                if let Some(pos) = cursor.position() {
                    shell.publish(CaptureMessage::RightPressed {
                        screen: self.screen_name.clone(),
                        x: pos.x,
                        y: pos.y,
                    });
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { .. }) if !over_floating => {
                shell.publish(CaptureMessage::WheelScrolled);
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let bg_n = self.bg_count();
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let children = self.child_list();
        for i in (bg_n..children.len()).rev() {
            if cursor.is_over(layouts[i].bounds()) {
                let m = children[i].as_widget().mouse_interaction(
                    &tree.children[i],
                    layouts[i],
                    cursor,
                    viewport,
                    renderer,
                );
                return if m == mouse::Interaction::default() {
                    mouse::Interaction::Idle
                } else {
                    m
                };
            }
        }
        mouse::Interaction::Crosshair
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let mut children = self.child_list_mut();
        operation.traverse(&mut |operation| {
            for (i, child) in children.iter_mut().enumerate() {
                child
                    .as_widget_mut()
                    .operate(&mut tree.children[i], layouts[i], renderer, operation);
            }
        });
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let children = self.child_list();
        let bg_n = self.bg_count();

        // Draw each z-layer inside `renderer.with_layer(*viewport, ...)` (matching `iced::widget::Stack`)
        // so `frozen_img` (Image pipeline) never paints over `canvas` (Mesh pipeline) or floating
        // toolbar `Quad`s.
        for i in 0..bg_n {
            renderer.with_layer(*viewport, |renderer| {
                children[i].as_widget().draw(
                    &tree.children[i],
                    renderer,
                    theme,
                    style,
                    layouts[i],
                    cursor,
                    viewport,
                );
            });
        }

        // Draw floating overlays with smooth entrance slide matching v2.1.0 (-24px top, +28px bottom)
        let mut idx = bg_n;
        let top_dy = -24.0 * (1.0 - self.toolbar_slide_p);
        let bot_dy = 28.0 * (1.0 - self.toolbar_slide_p);

        if self.top_bar.is_some() {
            let tx = Transformation::translate(0.0, top_dy);
            renderer.with_layer(*viewport, |renderer| {
                renderer.with_transformation(tx, |renderer| {
                    children[idx].as_widget().draw(
                        &tree.children[idx],
                        renderer,
                        theme,
                        style,
                        layouts[idx],
                        cursor,
                        viewport,
                    );
                });
            });
            idx += 1;
        }
        if self.color_popover.is_some() {
            let tx = Transformation::translate(0.0, top_dy);
            renderer.with_layer(*viewport, |renderer| {
                renderer.with_transformation(tx, |renderer| {
                    children[idx].as_widget().draw(
                        &tree.children[idx],
                        renderer,
                        theme,
                        style,
                        layouts[idx],
                        cursor,
                        viewport,
                    );
                });
            });
            idx += 1;
        }
        if self.bottom_bar.is_some() {
            let tx = Transformation::translate(0.0, bot_dy);
            renderer.with_layer(*viewport, |renderer| {
                renderer.with_transformation(tx, |renderer| {
                    children[idx].as_widget().draw(
                        &tree.children[idx],
                        renderer,
                        theme,
                        style,
                        layouts[idx],
                        cursor,
                        viewport,
                    );
                });
            });
            idx += 1;
        }
        if self.delay_popup.is_some() {
            let tx = Transformation::translate(0.0, bot_dy);
            renderer.with_layer(*viewport, |renderer| {
                renderer.with_transformation(tx, |renderer| {
                    children[idx].as_widget().draw(
                        &tree.children[idx],
                        renderer,
                        theme,
                        style,
                        layouts[idx],
                        cursor,
                        viewport,
                    );
                });
            });
            idx += 1;
        }
        while idx < children.len() {
            renderer.with_layer(*viewport, |renderer| {
                children[idx].as_widget().draw(
                    &tree.children[idx],
                    renderer,
                    theme,
                    style,
                    layouts[idx],
                    cursor,
                    viewport,
                );
            });
            idx += 1;
        }
    }
}

fn is_valid_hex6(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn format_delay_num(v: f32) -> String {
    if (v.fract()).abs() < 0.01 {
        format!("{}", v.round() as i32)
    } else {
        format!("{:.1}", v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_and_eraser_hit_test() {
        let mut st = CaptureState::default();
        st.annotations.push(Annotation::Line {
            color: "#FF4D4F".into(),
            width: 4.0,
            x1: 10.0,
            y1: 10.0,
            x2: 50.0,
            y2: 50.0,
        });
        st.annotations.push(Annotation::Number {
            color: "#52C41A".into(),
            x: 200.0,
            y: 200.0,
            radius: 14.0,
            value: 1,
        });
        assert_eq!(st.annotations.len(), 2);

        st.undo_annotation();
        assert_eq!(st.annotations.len(), 1);
        assert_eq!(st.redo_stack.len(), 1);

        st.redo_annotation();
        assert_eq!(st.annotations.len(), 2);

        st.erase_near(205.0, 205.0);
        assert_eq!(st.annotations.len(), 1);
        assert_eq!(st.redo_stack.len(), 1);
    }

    #[test]
    fn record_region_forces_even_dimensions() {
        let mut st = CaptureState::default();
        st.virtual_x = 0.0;
        st.virtual_y = 0.0;
        st.has_selection = true;
        st.sel_x = 101.0;
        st.sel_y = 51.0;
        st.sel_w = 301.0;
        st.sel_h = 199.0;
        let (geom, _, _, _, w, h) = st.record_region_spec();
        assert_eq!(w, 300);
        assert_eq!(h, 198);
        assert_eq!(geom.as_deref(), Some("101,51 300x198"));
    }
}
