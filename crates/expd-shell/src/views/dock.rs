//! Multi-monitor Material 3 Expressive `BottomDock` matching `v2.1.0` `BottomDock.qml`.
//!
//! Features:
//! - Modes: `"popup"` (floating pill with bottom-edge hover trigger strip), `"always"` (full-width
//!   docked bar with exclusive zone), and `"off"` (unmounted)
//! - Exact suppression rules: Game Mode, fullscreen / windowed-fullscreen / monitor-filling windows,
//!   focused `content_type == "game"`, and exact case-insensitive `dock.suppress_apps`
//! - Interactive `DockSlotRow` custom widget with horizontal drag-to-reorder (for both pinned and
//!   unpinned running apps), spring sibling displacement, hover/press/drag scale & corner morph,
//!   window count badge (`2`..`9+`), animated multi-dot running indicators, left-click activate/cycle,
//!   middle-click new window, right-click M3E `ContextMenu`, and `ShellToolTip` integration
//! - Dynamic Wayland `input_zone` updated only on state/width transitions (zero per-frame IPC spam)

use crate::platform::InputRect;
use expd_core::config::ShellConfig;
use expd_core::desktop::{AppCatalog, initial_for_name};
use expd_core::umbriel::{UmbrielState, WindowInfo};
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, SPATIAL_DEFAULT, SPATIAL_FAST, Spring, SpringPreset};
use expd_ui::theme::{ExpdTheme, lerp_color, with_alpha};
use expd_ui::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{Image, Svg, container, text};
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size,
    Transformation, Vector, mouse, window,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub const DOCK_POPUP_SURFACE_H: u32 = 74;
pub const DOCK_ALWAYS_SURFACE_H: u32 = 54;
const PILL_H: f32 = 54.0;
const PILL_BOTTOM_MARGIN_POPUP: f32 = 10.0;
const SLOT_W: f32 = 40.0;
const SLOT_H: f32 = 42.0;
const SLOT_SPACING: f32 = 10.0;
const SLOT_STEP: f32 = SLOT_W + SLOT_SPACING;
const LAUNCHER_W: f32 = 46.0;
const LAUNCHER_H: f32 = 34.0;
const DIVIDER_W: f32 = 1.0;
const DIVIDER_H: f32 = 22.0;
const ROW_SPACING: f32 = 10.0;
const HIDE_GRACE: Duration = Duration::from_millis(320);

const DOCK_REVEAL_SPRING: SpringPreset = SpringPreset {
    stiffness: 470.0,
    damping: 22.0,
};
const DOCK_HIDE_MS: f32 = 170.0;
const DOCK_SLOT_SPRING: SpringPreset = SpringPreset {
    stiffness: 420.0,
    damping: 29.0,
};

#[inline]
fn ease_in_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSection {
    Pinned,
    Unpinned,
}

#[derive(Debug, Clone)]
pub enum DockMessage {
    ToggleLauncher { output_key: Option<u32> },
    ActivateApp { app_id: String },
    LaunchNewWindow { app_id: String },
    AppRightClicked {
        app_id: String,
        pinned: bool,
        win_ids: Vec<String>,
        anchor_x: f32,
        output_key: Option<u32>,
    },
    ReorderPinned {
        app_id: String,
        from_idx: usize,
        to_idx: usize,
    },
    ReorderUnpinned {
        from_idx: usize,
        to_idx: usize,
    },
    PointerEnter { output_key: Option<u32> },
    PointerLeave { output_key: Option<u32> },
    DragStateChanged { output_key: Option<u32>, active: bool },
    TooltipHover {
        label: String,
        anchor_x: f32,
        output_key: Option<u32>,
    },
    TooltipLeave,
    ViewportWidthChanged {
        output_key: Option<u32>,
        width: f32,
    },
}

/// Per-output dock instance state.
pub struct DockInstanceState {
    pub surface_id: window::Id,
    pub output_name: String,
    pub logical_size: (u32, u32),
    pub hovered: bool,
    pub drag_active: bool,
    pub hide_deadline: Option<Instant>,
    pub revealed: bool,
    pub suppressed: bool,
    reveal_spring: Spring,
    hide_started_at: Option<Instant>,
    hide_from_p: f32,
    pill_width: Spring,
    last_input_zone: Option<InputRect>,
    last_mode_popup: bool,
}

impl DockInstanceState {
    pub fn new(
        surface_id: window::Id,
        output_name: String,
        logical_size: (u32, u32),
        is_popup_mode: bool,
    ) -> Self {
        let init_p = if is_popup_mode { 0.0 } else { 1.0 };
        Self {
            surface_id,
            output_name,
            logical_size,
            hovered: false,
            drag_active: false,
            hide_deadline: None,
            revealed: !is_popup_mode,
            suppressed: false,
            reveal_spring: Spring::new_normalized(init_p, DOCK_REVEAL_SPRING),
            hide_started_at: None,
            hide_from_p: init_p,
            pill_width: Spring::new(240.0, SPATIAL_DEFAULT),
            last_input_zone: None,
            last_mode_popup: is_popup_mode,
        }
    }

    pub fn reveal_progress(&self) -> f32 {
        self.reveal_spring.value().clamp(0.0, 1.15)
    }

    pub fn has_pending_timer(&self) -> bool {
        self.hide_deadline.is_some()
    }

    pub fn is_animating(&self) -> bool {
        !self.reveal_spring.is_settled()
            || !self.pill_width.is_settled()
            || self.hide_started_at.is_some()
    }

    pub fn on_pointer_enter(&mut self) {
        self.hide_deadline = None;
        self.hovered = true;
    }

    pub fn on_pointer_leave(&mut self, now: Instant) {
        if self.drag_active {
            return;
        }
        self.hide_deadline = Some(now + HIDE_GRACE);
    }

    pub fn on_drag_changed(&mut self, active: bool, now: Instant) {
        self.drag_active = active;
        if active {
            self.hide_deadline = None;
        } else if !self.hovered {
            self.hide_deadline = Some(now + HIDE_GRACE);
        }
    }

    pub fn sync_state(
        &mut self,
        cfg: &ShellConfig,
        compositor: &UmbrielState,
        bottom_overlay_open: bool,
        suppress_hover: bool,
        target_pill_w: f32,
        now: Instant,
    ) {
        let is_popup = cfg.dock.mode == "popup";
        let is_off = cfg.dock.mode == "off";
        let suppressed = compute_is_suppressed(
            cfg,
            compositor,
            &self.output_name,
            self.logical_size,
        );
        if suppressed && !self.suppressed {
            self.hovered = false;
            self.drag_active = false;
            self.hide_deadline = None;
        }
        self.suppressed = suppressed;

        let want_revealed = !is_off
            && (!is_popup
                || (self.hovered && !suppressed && !suppress_hover)
                || bottom_overlay_open
                || self.drag_active)
            && (!suppressed || bottom_overlay_open);

        if want_revealed != self.revealed || is_popup != self.last_mode_popup {
            let prev = self.revealed;
            self.revealed = want_revealed;
            self.last_mode_popup = is_popup;
            if want_revealed {
                self.hide_started_at = None;
                self.reveal_spring.set_target(1.0);
                if !prev && is_popup {
                    emit_ui_interaction(UiInteractionEvent::PanelOpen);
                }
            } else {
                self.hide_from_p = self.reveal_spring.value().clamp(0.0, 1.0);
                self.hide_started_at = Some(now);
                if prev && is_popup {
                    emit_ui_interaction(UiInteractionEvent::PanelClose);
                }
            }
        }

        let clamped_w = target_pill_w.max(78.0);
        if (self.pill_width.value() - 240.0).abs() < 0.01 && self.pill_width.is_settled() {
            self.pill_width.snap(clamped_w);
        } else {
            self.pill_width.set_target(clamped_w);
        }
    }

    pub fn tick(&mut self, now: Instant, dt: f32, motion: MotionScale) -> bool {
        let mut state_changed = false;
        if let Some(dl) = self.hide_deadline
            && now >= dl
        {
            self.hide_deadline = None;
            if !self.drag_active {
                self.hovered = false;
                state_changed = true;
            }
        }

        if let Some(start) = self.hide_started_at {
            let dur = if motion.reduce_motion {
                1.0
            } else {
                (DOCK_HIDE_MS / motion.speed.clamp(0.25, 4.0)).max(1.0)
            };
            let t = (now.saturating_duration_since(start).as_secs_f32() * 1000.0 / dur).clamp(0.0, 1.0);
            let p = self.hide_from_p * (1.0 - ease_in_cubic(t));
            self.reveal_spring.snap(p);
            if t >= 1.0 {
                self.hide_started_at = None;
                self.reveal_spring.snap(0.0);
            }
        } else if dt > 0.0 {
            let _ = self.reveal_spring.step(dt, motion);
        }

        if dt > 0.0 {
            let _ = self.pill_width.step(dt, motion);
        }
        state_changed
    }

    pub fn compute_input_zone(&self, cfg: &ShellConfig, side_by_side: bool, target_pill_w: f32) -> InputRect {
        let is_popup = cfg.dock.mode == "popup";
        let vw = self.logical_size.0.max(1) as i32;
        let vh = if is_popup {
            DOCK_POPUP_SURFACE_H as i32
        } else {
            DOCK_ALWAYS_SURFACE_H as i32
        };

        if self.suppressed && !self.revealed {
            return InputRect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            };
        }
        if !is_popup {
            return InputRect {
                x: 0,
                y: 0,
                width: vw,
                height: vh,
            };
        }
        if self.revealed {
            let w = (target_pill_w.round() as i32 + 20).max(240).min(vw);
            let x = ((vw - w) / 2).max(0);
            InputRect {
                x,
                y: 0,
                width: w,
                height: vh,
            }
        } else {
            let strip_h = if side_by_side { 10 } else { 6 };
            InputRect {
                x: 0,
                y: (vh - strip_h).max(0),
                width: vw,
                height: strip_h,
            }
        }
    }

    pub fn take_input_zone_update(
        &mut self,
        cfg: &ShellConfig,
        side_by_side: bool,
        target_pill_w: f32,
    ) -> Option<InputRect> {
        let next = self.compute_input_zone(cfg, side_by_side, target_pill_w);
        if self.last_input_zone == Some(next) {
            return None;
        }
        self.last_input_zone = Some(next);
        Some(next)
    }
}

/// Shared cross-monitor dock model state (unpinned order + active dot history).
#[derive(Debug, Default)]
pub struct DockSharedState {
    pub unpinned_order: Vec<String>,
    pub last_cycled_window_by_app: HashMap<String, String>,
}

impl DockSharedState {
    pub fn sync_from_compositor(&mut self, cfg: &ShellConfig, compositor: &UmbrielState) {
        // Track last focused window per app_id for active dot index
        for w in &compositor.windows {
            if (w.active || w.focused) && !w.app_id.is_empty() && w.scratchpad.is_empty() {
                self.last_cycled_window_by_app
                    .insert(w.app_id.to_ascii_lowercase(), w.id.clone());
            }
        }

        // Maintain stable unpinned running order across focus changes & monitors
        let pin_set: HashSet<String> = cfg
            .dock
            .pinned_apps
            .iter()
            .map(|p| p.to_ascii_lowercase())
            .collect();

        let mut present: HashMap<String, String> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        for w in &compositor.windows {
            if w.app_id.is_empty() || !w.scratchpad.is_empty() {
                continue;
            }
            let lo = w.app_id.to_ascii_lowercase();
            if !pin_set.contains(&lo) && !present.contains_key(&lo) {
                present.insert(lo, w.app_id.clone());
                order.push(w.app_id.clone());
            }
        }

        let mut desired: Vec<String> = Vec::new();
        let mut added: HashSet<String> = HashSet::new();
        for existing in &self.unpinned_order {
            let lo = existing.to_ascii_lowercase();
            if let Some(real) = present.get(&lo)
                && added.insert(lo)
            {
                desired.push(real.clone());
            }
        }
        for app_id in order {
            let lo = app_id.to_ascii_lowercase();
            if added.insert(lo) {
                desired.push(app_id);
            }
        }
        self.unpinned_order = desired;
    }

    pub fn reorder_unpinned(&mut self, from_idx: usize, to_idx: usize) {
        if from_idx < self.unpinned_order.len()
            && to_idx < self.unpinned_order.len()
            && from_idx != to_idx
        {
            let item = self.unpinned_order.remove(from_idx);
            self.unpinned_order.insert(to_idx, item);
        }
    }
}

pub fn app_windows<'a>(compositor: &'a UmbrielState, app_id: &str) -> Vec<&'a WindowInfo> {
    let lo = app_id.to_ascii_lowercase();
    let mut out: Vec<&'a WindowInfo> = compositor
        .windows
        .iter()
        .filter(|w| w.scratchpad.is_empty() && w.app_id.to_ascii_lowercase() == lo)
        .collect();
    out.sort_by(|a, b| {
        match (a.id.parse::<i64>(), b.id.parse::<i64>()) {
            (Ok(na), Ok(nb)) => na.cmp(&nb),
            _ => a.id.cmp(&b.id),
        }
    });
    out
}

pub fn compute_is_suppressed(
    cfg: &ShellConfig,
    compositor: &UmbrielState,
    output_name: &str,
    logical_size: (u32, u32),
) -> bool {
    if cfg.dock.game_mode {
        return true;
    }
    let out_w = logical_size.0 as f64;
    let out_h = logical_size.1 as f64;

    let matches_output = |w: &WindowInfo| -> bool {
        output_name.is_empty() || w.output.is_empty() || w.output == output_name
    };

    for w in &compositor.windows {
        if !w.visible || w.minimized || !w.scratchpad.is_empty() || w.tab_hidden {
            continue;
        }
        if !matches_output(w) {
            continue;
        }
        if w.fullscreen || w.windowed_fullscreen {
            return true;
        }
        if out_w > 0.0
            && out_h > 0.0
            && w.w >= out_w - 2.0
            && w.h >= out_h - 2.0
            && w.x.abs() <= 2.0
            && w.y.abs() <= 2.0
        {
            return true;
        }
        if w.active && w.focused {
            if w.content_type.eq_ignore_ascii_case("game") {
                return true;
            }
            let app_lo = w.app_id.trim().to_ascii_lowercase();
            if !app_lo.is_empty()
                && cfg
                    .dock
                    .suppress_apps
                    .iter()
                    .any(|p| p.trim().to_ascii_lowercase() == app_lo)
            {
                return true;
            }
        }
    }
    false
}

pub fn target_pill_width(pinned_count: usize, unpinned_count: usize, viewport_w: f32) -> f32 {
    let mut row_w = LAUNCHER_W;
    if pinned_count > 0 {
        row_w += ROW_SPACING
            + DIVIDER_W
            + ROW_SPACING
            + (pinned_count as f32) * SLOT_W
            + (pinned_count.saturating_sub(1) as f32) * SLOT_SPACING;
    }
    if unpinned_count > 0 {
        row_w += ROW_SPACING
            + DIVIDER_W
            + ROW_SPACING
            + (unpinned_count as f32) * SLOT_W
            + (unpinned_count.saturating_sub(1) as f32) * SLOT_SPACING;
    }
    (row_w + 32.0).min((viewport_w - 32.0).max(78.0))
}

#[derive(Debug, Clone)]
struct DockSlotData {
    app_id: String,
    pid: u32,
    display_name: String,
    tooltip_text: Option<String>,
    pinned: bool,
    focused: bool,
    win_count: usize,
    active_dot: usize,
    win_ids: Vec<String>,
}

pub struct DockContext<'a> {
    pub output_key: Option<u32>,
    pub inst: &'a DockInstanceState,
    pub shared: &'a DockSharedState,
    pub cfg: &'a ShellConfig,
    pub theme: &'a ExpdTheme,
    pub compositor: &'a UmbrielState,
    pub apps: &'a AppCatalog,
    pub icon_cache: &'a RefCell<AppIconCache>,
    pub side_by_side: bool,
    pub motion_scale: MotionScale,
}

fn build_slot_data(
    app_id: &str,
    pinned: bool,
    ctx: &DockContext<'_>,
) -> DockSlotData {
    let wins = app_windows(ctx.compositor, app_id);
    let win_count = wins.len();
    let focused = wins.iter().any(|w| w.active || w.focused);
    let lo = app_id.to_ascii_lowercase();
    let active_dot = if win_count == 0 {
        0
    } else if let Some(idx) = wins.iter().position(|w| w.active || w.focused) {
        idx.min(2)
    } else if let Some(last_id) = ctx.shared.last_cycled_window_by_app.get(&lo) {
        wins.iter()
            .position(|w| &w.id == last_id)
            .unwrap_or(0)
            .min(2)
    } else {
        0
    };
    let pid = wins
        .iter()
        .find(|w| w.active || w.focused)
        .or_else(|| wins.first())
        .map(|w| w.pid)
        .unwrap_or(0);
    let display_name = ctx
        .apps
        .lookup_with_pid(app_id, pid)
        .map(|a| a.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| ctx.apps.display_name_for_app_id(app_id));
    let tooltip_text = match ctx.cfg.dock.tooltips.as_str() {
        "none" => None,
        "window" => {
            let active_title = wins
                .iter()
                .find(|w| w.active || w.focused)
                .or_else(|| wins.first())
                .map(|w| w.title.trim())
                .filter(|t| !t.is_empty());
            match active_title {
                Some(t) if !display_name.is_empty() && !t.eq_ignore_ascii_case(&display_name) => {
                    Some(format!("{display_name} — {t}"))
                }
                Some(t) => Some(t.to_string()),
                None if !display_name.is_empty() => Some(display_name.clone()),
                None => Some(app_id.to_string()),
            }
        }
        _ => {
            if !display_name.is_empty() {
                Some(display_name.clone())
            } else {
                Some(app_id.to_string())
            }
        }
    };
    let win_ids = wins.iter().map(|w| w.id.clone()).collect();
    DockSlotData {
        app_id: app_id.to_string(),
        pid,
        display_name,
        tooltip_text,
        pinned,
        focused,
        win_count,
        active_dot,
        win_ids,
    }
}

fn build_app_icon_element<'a>(
    app_id: &str,
    pid: u32,
    display_name: &str,
    selected: bool,
    apps: &AppCatalog,
    icon_cache: &RefCell<AppIconCache>,
    theme: &ExpdTheme,
) -> Element<'a, DockMessage> {
    let icon_name = apps.icon_for_window(app_id, pid);
    let resolved = icon_name
        .as_deref()
        .map(|n| icon_cache.borrow_mut().resolve(n))
        .unwrap_or(ResolvedIcon::Missing);
    match resolved {
        ResolvedIcon::Raster(h) => Image::new(h)
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .into(),
        ResolvedIcon::Svg(h) => Svg::new(h)
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .into(),
        ResolvedIcon::Missing => {
            let initial = initial_for_name(if display_name.is_empty() {
                app_id
            } else {
                display_name
            });
            let bg = if selected {
                theme.colors.primary
            } else {
                theme.colors.surface_container_highest
            };
            let fg = if selected {
                theme.colors.on_primary
            } else {
                theme.colors.primary
            };
            container(
                text(initial)
                    .size(11)
                    .line_height(text::LineHeight::Relative(1.0))
                    .font(theme.font_sans_bold)
                    .color(fg)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center)
                    .align_y(iced::alignment::Vertical::Center),
            )
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    radius: 7.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        }
    }
}

pub fn view<'a>(ctx: &DockContext<'a>) -> Element<'a, DockMessage> {
    let is_popup = ctx.cfg.dock.mode == "popup";
    let reveal_p = ctx.inst.reveal_progress();
    let pill_w = ctx.inst.pill_width.value();

    let pinned_slots: Vec<DockSlotData> = ctx
        .cfg
        .dock
        .pinned_apps
        .iter()
        .map(|id| build_slot_data(id, true, ctx))
        .collect();
    let unpinned_slots: Vec<DockSlotData> = ctx
        .shared
        .unpinned_order
        .iter()
        .map(|id| build_slot_data(id, false, ctx))
        .collect();

    let pinned_icons: Vec<Element<'a, DockMessage>> = pinned_slots
        .iter()
        .map(|s| {
            build_app_icon_element(
                &s.app_id,
                s.pid,
                &s.display_name,
                s.focused,
                ctx.apps,
                ctx.icon_cache,
                ctx.theme,
            )
        })
        .collect();
    let unpinned_icons: Vec<Element<'a, DockMessage>> = unpinned_slots
        .iter()
        .map(|s| {
            build_app_icon_element(
                &s.app_id,
                s.pid,
                &s.display_name,
                s.focused,
                ctx.apps,
                ctx.icon_cache,
                ctx.theme,
            )
        })
        .collect();

    let launcher_icon: Element<'a, DockMessage> =
        vector_icon(IconName::Apps, 16.0, ctx.theme.colors.on_primary).into();

    Element::new(DockCanvasWidget {
        output_key: ctx.output_key,
        is_popup,
        side_by_side: ctx.side_by_side,
        revealed: ctx.inst.revealed,
        suppressed: ctx.inst.suppressed,
        reveal_p,
        pill_w,
        launcher_icon,
        pinned_slots,
        pinned_icons,
        unpinned_slots,
        unpinned_icons,
        theme: ctx.theme.clone(),
        motion_scale: ctx.motion_scale,
    })
}

// ───────────────────── Custom Interactive Dock Widget ─────────────────────

#[derive(Debug)]
struct SlotAnim {
    x: Spring,
    y: Spring,
    scale: Spring,
    radius: Spring,
    hover_t: Spring,
    dot_widths: [Spring; 3],
}

impl SlotAnim {
    fn new(idx: usize) -> Self {
        Self {
            x: Spring::new(idx as f32 * SLOT_STEP, DOCK_SLOT_SPRING),
            y: Spring::new(0.0, DOCK_SLOT_SPRING),
            scale: Spring::new_normalized(1.0, SPATIAL_FAST),
            radius: Spring::new(17.0, EFFECTS_FAST),
            hover_t: Spring::new_normalized(0.0, EFFECTS_FAST),
            dot_widths: [
                Spring::new(6.0, SPATIAL_DEFAULT),
                Spring::new(4.0, SPATIAL_DEFAULT),
                Spring::new(4.0, SPATIAL_DEFAULT),
            ],
        }
    }

    fn is_animating(&self) -> bool {
        !self.x.is_settled()
            || !self.y.is_settled()
            || !self.scale.is_settled()
            || !self.radius.is_settled()
            || !self.hover_t.is_settled()
            || self.dot_widths.iter().any(|d| !d.is_settled())
    }

    fn step(&mut self, dt: f32, ms: MotionScale) -> bool {
        let mut m = false;
        m |= self.x.step(dt, ms);
        m |= self.y.step(dt, ms);
        m |= self.scale.step(dt, ms);
        m |= self.radius.step(dt, ms);
        m |= self.hover_t.step(dt, ms);
        for d in &mut self.dot_widths {
            m |= d.step(dt, ms);
        }
        m
    }
}

struct DragTracker {
    section: DockSection,
    from_idx: usize,
    to_idx: usize,
    app_id: String,
    press_x: f32,
    grab_offset_x: f32,
    pointer_x: f32,
    active: bool,
}

struct DockWidgetState {
    pointer_inside: bool,
    launcher_hovered: bool,
    launcher_pressed: bool,
    launcher_scale: Spring,
    launcher_radius: Spring,
    hovered_slot: Option<(DockSection, usize)>,
    pressed_slot: Option<(DockSection, usize)>,
    drag: Option<DragTracker>,
    pinned_anims: HashMap<String, SlotAnim>,
    unpinned_anims: HashMap<String, SlotAnim>,
    last_frame: Option<Instant>,
    last_vp_w: f32,
}

impl Default for DockWidgetState {
    fn default() -> Self {
        Self {
            pointer_inside: false,
            launcher_hovered: false,
            launcher_pressed: false,
            launcher_scale: Spring::new_normalized(1.0, SPATIAL_FAST),
            launcher_radius: Spring::new(17.0, EFFECTS_FAST),
            hovered_slot: None,
            pressed_slot: None,
            drag: None,
            pinned_anims: HashMap::new(),
            unpinned_anims: HashMap::new(),
            last_frame: None,
            last_vp_w: 0.0,
        }
    }
}

impl DockWidgetState {
    fn is_animating(&self) -> bool {
        !self.launcher_scale.is_settled()
            || !self.launcher_radius.is_settled()
            || self.pinned_anims.values().any(SlotAnim::is_animating)
            || self.unpinned_anims.values().any(SlotAnim::is_animating)
    }
}

struct DockCanvasWidget<'a> {
    output_key: Option<u32>,
    is_popup: bool,
    side_by_side: bool,
    revealed: bool,
    suppressed: bool,
    reveal_p: f32,
    pill_w: f32,
    launcher_icon: Element<'a, DockMessage>,
    pinned_slots: Vec<DockSlotData>,
    pinned_icons: Vec<Element<'a, DockMessage>>,
    unpinned_slots: Vec<DockSlotData>,
    unpinned_icons: Vec<Element<'a, DockMessage>>,
    theme: ExpdTheme,
    motion_scale: MotionScale,
}

#[derive(Clone, Copy)]
struct DockGeometry {
    surface_rect: Rectangle,
    row_x: f32,
    row_y: f32,
    launcher_rect: Rectangle,
    pinned_x: f32,
    unpinned_x: f32,
    pill_dy: f32,
    pill_scale: f32,
    icons_dy: f32,
}

impl<'a> DockCanvasWidget<'a> {
    fn geometry(&self, bounds: Rectangle) -> DockGeometry {
        let vw = bounds.width;
        let vh = bounds.height;

        let p = self.reveal_p.clamp(0.0, 1.15);
        let hide_dist = if self.is_popup { 74.0 } else { 56.0 };
        let pill_dy = hide_dist * (1.0 - p);
        let pill_scale = if self.is_popup {
            0.82 + 0.18 * p
        } else {
            1.0
        };
        let icons_dy = 12.0 * (1.0 - p.clamp(0.0, 1.0));

        let surf_w = if self.is_popup {
            self.pill_w.min((vw - 32.0).max(78.0))
        } else {
            vw
        };
        let surf_x = ((vw - surf_w) * 0.5).max(0.0);
        let bottom_margin = if self.is_popup {
            PILL_BOTTOM_MARGIN_POPUP
        } else {
            0.0
        };
        let surf_y = (vh - PILL_H - bottom_margin).max(0.0);
        let surface_rect = Rectangle {
            x: bounds.x + surf_x,
            y: bounds.y + surf_y,
            width: surf_w,
            height: PILL_H,
        };

        let mut total_row_w = LAUNCHER_W;
        if !self.pinned_slots.is_empty() {
            total_row_w += ROW_SPACING
                + DIVIDER_W
                + ROW_SPACING
                + self.pinned_slots.len() as f32 * SLOT_W
                + self.pinned_slots.len().saturating_sub(1) as f32 * SLOT_SPACING;
        }
        if !self.unpinned_slots.is_empty() {
            total_row_w += ROW_SPACING
                + DIVIDER_W
                + ROW_SPACING
                + self.unpinned_slots.len() as f32 * SLOT_W
                + self.unpinned_slots.len().saturating_sub(1) as f32 * SLOT_SPACING;
        }

        let row_x = surface_rect.x + (surface_rect.width - total_row_w) * 0.5;
        let row_y = surface_rect.y + (surface_rect.height - SLOT_H) * 0.5;

        let launcher_rect = Rectangle {
            x: row_x,
            y: surface_rect.y + (surface_rect.height - LAUNCHER_H) * 0.5,
            width: LAUNCHER_W,
            height: LAUNCHER_H,
        };

        let pinned_x = row_x + LAUNCHER_W + ROW_SPACING + DIVIDER_W + ROW_SPACING;
        let pinned_w = if self.pinned_slots.is_empty() {
            0.0
        } else {
            self.pinned_slots.len() as f32 * SLOT_W
                + self.pinned_slots.len().saturating_sub(1) as f32 * SLOT_SPACING
        };
        let unpinned_x = if self.pinned_slots.is_empty() {
            row_x + LAUNCHER_W + ROW_SPACING + DIVIDER_W + ROW_SPACING
        } else {
            pinned_x + pinned_w + ROW_SPACING + DIVIDER_W + ROW_SPACING
        };

        DockGeometry {
            surface_rect,
            row_x,
            row_y,
            launcher_rect,
            pinned_x,
            unpinned_x,
            pill_dy,
            pill_scale,
            icons_dy,
        }
    }

    fn sync_slot_anims(&self, state: &mut DockWidgetState) {
        let hovered_slot = state.hovered_slot;
        let pressed_slot = state.pressed_slot;
        let drag_snap = state.drag.as_ref().and_then(|d| {
            d.active.then_some((
                d.section,
                d.from_idx,
                d.to_idx,
                d.pointer_x,
                d.grab_offset_x,
            ))
        });

        let sync_section = |section: DockSection,
                            slots: &[DockSlotData],
                            anims: &mut HashMap<String, SlotAnim>| {
            let live: HashSet<String> = slots
                .iter()
                .map(|s| s.app_id.to_ascii_lowercase())
                .collect();
            anims.retain(|k, _| live.contains(k));

            for (idx, slot) in slots.iter().enumerate() {
                let key = slot.app_id.to_ascii_lowercase();
                let visual_idx = match drag_snap {
                    Some((dsec, from, to, _, _)) if dsec == section => {
                        if idx == from {
                            to
                        } else if from < to && idx > from && idx <= to {
                            idx - 1
                        } else if from > to && idx >= to && idx < from {
                            idx + 1
                        } else {
                            idx
                        }
                    }
                    _ => idx,
                };
                let is_dragging = matches!(
                    drag_snap,
                    Some((dsec, from, _, _, _)) if dsec == section && from == idx
                );
                let is_hovered = hovered_slot == Some((section, idx));
                let is_pressed = pressed_slot == Some((section, idx));

                let anim = anims.entry(key).or_insert_with(|| SlotAnim::new(visual_idx));
                let target_x = if is_dragging {
                    let max_x = ((slots.len().saturating_sub(1)) as f32) * SLOT_STEP;
                    let (_, _, _, ptr_x, grab_x) = drag_snap.unwrap();
                    (ptr_x - grab_x).clamp(-8.0, max_x + 8.0)
                } else {
                    visual_idx as f32 * SLOT_STEP
                };
                if is_dragging {
                    anim.x.snap(target_x);
                } else {
                    anim.x.set_target(target_x);
                }
                anim.y.set_target(if is_dragging { -3.0 } else { 0.0 });
                let target_scale = if is_dragging {
                    1.16
                } else if is_pressed {
                    0.88
                } else if is_hovered {
                    1.14
                } else {
                    1.0
                };
                anim.scale.set_target(target_scale);
                anim.radius
                    .set_target(if is_dragging || is_hovered { 12.0 } else { 17.0 });
                anim.hover_t
                    .set_target(if is_dragging || is_hovered { 1.0 } else { 0.0 });

                for (di, dot_spring) in anim.dot_widths.iter_mut().enumerate() {
                    let target_w = if slot.win_count > 1 {
                        if di == slot.active_dot {
                            if slot.focused { 12.0 } else { 8.0 }
                        } else {
                            4.0
                        }
                    } else if slot.focused {
                        16.0
                    } else {
                        6.0
                    };
                    dot_spring.set_target(target_w);
                }
            }
        };

        sync_section(DockSection::Pinned, &self.pinned_slots, &mut state.pinned_anims);
        sync_section(
            DockSection::Unpinned,
            &self.unpinned_slots,
            &mut state.unpinned_anims,
        );

        state.launcher_scale.set_target(if state.launcher_pressed {
            0.92
        } else if state.launcher_hovered {
            1.07
        } else {
            1.0
        });
        state
            .launcher_radius
            .set_target(if state.launcher_pressed { 14.0 } else { 17.0 });
    }
}

impl<'a> Widget<DockMessage, iced::Theme, iced::Renderer> for DockCanvasWidget<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DockWidgetState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(DockWidgetState::default())
    }

    fn children(&self) -> Vec<Tree> {
        let mut out = Vec::with_capacity(1 + self.pinned_icons.len() + self.unpinned_icons.len());
        out.push(Tree::new(&self.launcher_icon));
        for ic in &self.pinned_icons {
            out.push(Tree::new(ic));
        }
        for ic in &self.unpinned_icons {
            out.push(Tree::new(ic));
        }
        out
    }

    fn diff(&mut self, tree: &mut Tree) {
        let total = 1 + self.pinned_icons.len() + self.unpinned_icons.len();
        if tree.children.len() != total {
            tree.children = self.children();
            return;
        }
        tree.children[0].diff(&mut self.launcher_icon);
        let p_len = self.pinned_icons.len();
        for (i, ic) in self.pinned_icons.iter_mut().enumerate() {
            tree.children[1 + i].diff(ic);
        }
        for (i, ic) in self.unpinned_icons.iter_mut().enumerate() {
            tree.children[1 + p_len + i].diff(ic);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let sz = limits.max();
        let mut children = Vec::with_capacity(1 + self.pinned_icons.len() + self.unpinned_icons.len());
        let l_lim = Limits::new(Size::ZERO, Size::new(16.0, 16.0));
        children.push(
            self.launcher_icon
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &l_lim),
        );
        let ic_lim = Limits::new(Size::ZERO, Size::new(24.0, 24.0));
        let p_len = self.pinned_icons.len();
        for (i, ic) in self.pinned_icons.iter_mut().enumerate() {
            children.push(ic.as_widget_mut().layout(&mut tree.children[1 + i], renderer, &ic_lim));
        }
        for (i, ic) in self.unpinned_icons.iter_mut().enumerate() {
            children.push(ic.as_widget_mut().layout(
                &mut tree.children[1 + p_len + i],
                renderer,
                &ic_lim,
            ));
        }
        Node::with_children(sz, children)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, DockMessage>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<DockWidgetState>();
        let bounds = layout.bounds();

        if (bounds.width - state.last_vp_w).abs() > 1.0 && bounds.width > 100.0 {
            state.last_vp_w = bounds.width;
            shell.publish(DockMessage::ViewportWidthChanged {
                output_key: self.output_key,
                width: bounds.width,
            });
        }

        let geom = self.geometry(bounds);
        let strip_h = if self.side_by_side { 10.0 } else { 6.0 };
        let trigger_rect = Rectangle {
            x: bounds.x,
            y: bounds.y + (bounds.height - strip_h).max(0.0),
            width: bounds.width,
            height: strip_h,
        };
        let popup_zone = Rectangle {
            x: geom.surface_rect.x - 8.0,
            y: bounds.y + (bounds.height - 68.0).max(0.0),
            width: geom.surface_rect.width + 16.0,
            height: 68.0,
        };

        let hit_slot = |pos: Point| -> Option<(DockSection, usize)> {
            if !self.revealed || self.reveal_p < 0.5 {
                return None;
            }
            // Pinned slots
            for idx in 0..self.pinned_slots.len() {
                let x = geom.pinned_x + idx as f32 * SLOT_STEP;
                let r = Rectangle {
                    x,
                    y: geom.row_y,
                    width: SLOT_W,
                    height: SLOT_H,
                };
                if r.contains(pos) {
                    return Some((DockSection::Pinned, idx));
                }
            }
            // Unpinned slots
            for idx in 0..self.unpinned_slots.len() {
                let x = geom.unpinned_x + idx as f32 * SLOT_STEP;
                let r = Rectangle {
                    x,
                    y: geom.row_y,
                    width: SLOT_W,
                    height: SLOT_H,
                };
                if r.contains(pos) {
                    return Some((DockSection::Unpinned, idx));
                }
            }
            None
        };

        match event {
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.pointer_inside {
                    state.pointer_inside = false;
                    shell.publish(DockMessage::PointerLeave {
                        output_key: self.output_key,
                    });
                }
                if state.hovered_slot.is_some() || state.launcher_hovered {
                    state.hovered_slot = None;
                    state.launcher_hovered = false;
                    shell.publish(DockMessage::TooltipLeave);
                    shell.request_redraw();
                }
            }

            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let pos = *position;
                let inside = if self.revealed {
                    trigger_rect.contains(pos)
                        || popup_zone.contains(pos)
                        || geom.surface_rect.contains(pos)
                } else {
                    trigger_rect.contains(pos)
                };
                if inside != state.pointer_inside {
                    state.pointer_inside = inside;
                    if inside {
                        shell.publish(DockMessage::PointerEnter {
                            output_key: self.output_key,
                        });
                    } else {
                        shell.publish(DockMessage::PointerLeave {
                            output_key: self.output_key,
                        });
                    }
                }

                // Active or pending drag tracking
                if let Some(drag) = state.drag.as_mut() {
                    let sec_x = match drag.section {
                        DockSection::Pinned => geom.pinned_x,
                        DockSection::Unpinned => geom.unpinned_x,
                    };
                    let local_x = pos.x - sec_x;
                    let count = match drag.section {
                        DockSection::Pinned => self.pinned_slots.len(),
                        DockSection::Unpinned => self.unpinned_slots.len(),
                    };
                    if !drag.active {
                        if (local_x - drag.press_x).abs() >= 6.0 && count > 1 {
                            drag.active = true;
                            drag.pointer_x = local_x;
                            emit_ui_interaction(UiInteractionEvent::Hover);
                            shell.publish(DockMessage::DragStateChanged {
                                output_key: self.output_key,
                                active: true,
                            });
                            shell.publish(DockMessage::TooltipLeave);
                        }
                    } else if count > 0 {
                        drag.pointer_x = local_x;
                        let center_x = (local_x - drag.grab_offset_x) + SLOT_W * 0.5;
                        let raw = (center_x / SLOT_STEP).floor() as isize;
                        let next_idx = raw.clamp(0, count.saturating_sub(1) as isize) as usize;
                        if next_idx != drag.to_idx {
                            drag.to_idx = next_idx;
                            emit_ui_interaction(UiInteractionEvent::Hover);
                        }
                    }
                    shell.request_redraw();
                } else {
                    let l_hov = self.revealed && self.reveal_p >= 0.5 && geom.launcher_rect.contains(pos);
                    if l_hov != state.launcher_hovered {
                        state.launcher_hovered = l_hov;
                        if l_hov {
                            emit_ui_interaction(UiInteractionEvent::Hover);
                            shell.publish(DockMessage::TooltipHover {
                                label: "Applications".to_string(),
                                anchor_x: geom.launcher_rect.center_x() - bounds.x,
                                output_key: self.output_key,
                            });
                        } else if state.hovered_slot.is_none() {
                            shell.publish(DockMessage::TooltipLeave);
                        }
                        shell.request_redraw();
                    }

                    let prev_slot = state.hovered_slot;
                    let next_slot = hit_slot(pos);
                    if next_slot != prev_slot {
                        state.hovered_slot = next_slot;
                        if let Some((sec, idx)) = next_slot {
                            emit_ui_interaction(UiInteractionEvent::Hover);
                            let (slot, sec_x) = match sec {
                                DockSection::Pinned => (&self.pinned_slots[idx], geom.pinned_x),
                                DockSection::Unpinned => (&self.unpinned_slots[idx], geom.unpinned_x),
                            };
                            if let Some(tip) = &slot.tooltip_text {
                                let ax = (sec_x + idx as f32 * SLOT_STEP + SLOT_W * 0.5) - bounds.x;
                                shell.publish(DockMessage::TooltipHover {
                                    label: tip.clone(),
                                    anchor_x: ax,
                                    output_key: self.output_key,
                                });
                            } else {
                                shell.publish(DockMessage::TooltipLeave);
                            }
                        } else if !state.launcher_hovered {
                            shell.publish(DockMessage::TooltipLeave);
                        }
                        shell.request_redraw();
                    }
                }
            }

            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position() {
                    if self.revealed && geom.launcher_rect.contains(pos) {
                        state.launcher_pressed = true;
                        shell.capture_event();
                        shell.request_redraw();
                    } else if let Some((sec, idx)) = hit_slot(pos) {
                        state.pressed_slot = Some((sec, idx));
                        let (sec_x, slot, count) = match sec {
                            DockSection::Pinned => {
                                (geom.pinned_x, &self.pinned_slots[idx], self.pinned_slots.len())
                            }
                            DockSection::Unpinned => (
                                geom.unpinned_x,
                                &self.unpinned_slots[idx],
                                self.unpinned_slots.len(),
                            ),
                        };
                        if count > 1 {
                            let local_x = pos.x - sec_x;
                            let slot_x = idx as f32 * SLOT_STEP;
                            state.drag = Some(DragTracker {
                                section: sec,
                                from_idx: idx,
                                to_idx: idx,
                                app_id: slot.app_id.clone(),
                                press_x: local_x,
                                grab_offset_x: local_x - slot_x,
                                pointer_x: local_x,
                                active: false,
                            });
                        }
                        shell.capture_event();
                        shell.request_redraw();
                    }
                }
            }

            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.launcher_pressed {
                    state.launcher_pressed = false;
                    if let Some(pos) = cursor.position()
                        && geom.launcher_rect.contains(pos)
                    {
                        emit_ui_interaction(UiInteractionEvent::TileClick);
                        shell.publish(DockMessage::ToggleLauncher {
                            output_key: self.output_key,
                        });
                    }
                    shell.request_redraw();
                }

                let drag_finished = state.drag.take();
                let pressed = state.pressed_slot.take();

                if let Some(d) = drag_finished
                    && d.active
                {
                    shell.publish(DockMessage::DragStateChanged {
                        output_key: self.output_key,
                        active: false,
                    });
                    if d.from_idx != d.to_idx {
                        emit_ui_interaction(UiInteractionEvent::TileClick);
                        match d.section {
                            DockSection::Pinned => {
                                shell.publish(DockMessage::ReorderPinned {
                                    app_id: d.app_id,
                                    from_idx: d.from_idx,
                                    to_idx: d.to_idx,
                                });
                            }
                            DockSection::Unpinned => {
                                shell.publish(DockMessage::ReorderUnpinned {
                                    from_idx: d.from_idx,
                                    to_idx: d.to_idx,
                                });
                            }
                        }
                    }
                    shell.request_redraw();
                } else if let Some((sec, idx)) = pressed {
                    let slot_opt = match sec {
                        DockSection::Pinned => self.pinned_slots.get(idx),
                        DockSection::Unpinned => self.unpinned_slots.get(idx),
                    };
                    if let Some(slot) = slot_opt {
                        emit_ui_interaction(UiInteractionEvent::TileClick);
                        shell.publish(DockMessage::ActivateApp {
                            app_id: slot.app_id.clone(),
                        });
                    }
                    shell.request_redraw();
                }
            }

            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => {
                if let Some(pos) = cursor.position()
                    && let Some((sec, idx)) = hit_slot(pos)
                {
                    let slot_opt = match sec {
                        DockSection::Pinned => self.pinned_slots.get(idx),
                        DockSection::Unpinned => self.unpinned_slots.get(idx),
                    };
                    if let Some(slot) = slot_opt {
                        emit_ui_interaction(UiInteractionEvent::TileClick);
                        shell.publish(DockMessage::LaunchNewWindow {
                            app_id: slot.app_id.clone(),
                        });
                        shell.capture_event();
                    }
                }
            }

            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let Some(pos) = cursor.position()
                    && let Some((sec, idx)) = hit_slot(pos)
                {
                    let (sec_x, slot_opt) = match sec {
                        DockSection::Pinned => (geom.pinned_x, self.pinned_slots.get(idx)),
                        DockSection::Unpinned => (geom.unpinned_x, self.unpinned_slots.get(idx)),
                    };
                    if let Some(slot) = slot_opt {
                        emit_ui_interaction(UiInteractionEvent::TileClick);
                        let anchor_x = (sec_x + idx as f32 * SLOT_STEP + SLOT_W * 0.5) - bounds.x;
                        shell.publish(DockMessage::AppRightClicked {
                            app_id: slot.app_id.clone(),
                            pinned: slot.pinned,
                            win_ids: slot.win_ids.clone(),
                            anchor_x,
                            output_key: self.output_key,
                        });
                        shell.capture_event();
                    }
                }
            }

            Event::Window(window::Event::RedrawRequested(now)) => {
                self.sync_slot_anims(state);
                let dt = match state.last_frame {
                    Some(prev) => {
                        let el = now.saturating_duration_since(prev);
                        if el < Duration::from_millis(2) {
                            if state.is_animating() {
                                shell.request_redraw();
                            }
                            return;
                        }
                        el.as_secs_f32().min(0.05)
                    }
                    None => 1.0 / 60.0,
                };
                state.last_frame = Some(*now);
                let mut moving = false;
                moving |= state.launcher_scale.step(dt, self.motion_scale);
                moving |= state.launcher_radius.step(dt, self.motion_scale);
                for a in state.pinned_anims.values_mut() {
                    moving |= a.step(dt, self.motion_scale);
                }
                for a in state.unpinned_anims.values_mut() {
                    moving |= a.step(dt, self.motion_scale);
                }
                if moving || state.is_animating() {
                    shell.request_redraw();
                } else {
                    state.last_frame = None;
                }
            }
            _ => {}
        }

        self.sync_slot_anims(state);
        if state.is_animating() {
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<DockWidgetState>();
        if state.drag.as_ref().is_some_and(|d| d.active) {
            return mouse::Interaction::Grabbing;
        }
        if !self.revealed || self.reveal_p < 0.5 {
            return mouse::Interaction::default();
        }
        if let Some(pos) = cursor.position() {
            let geom = self.geometry(layout.bounds());
            if geom.launcher_rect.contains(pos) || state.hovered_slot.is_some() {
                return mouse::Interaction::Pointer;
            }
        }
        mouse::Interaction::default()
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        _layout: Layout<'_>,
        _renderer: &iced::Renderer,
        _operation: &mut dyn Operation,
    ) {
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
        use iced::advanced::text::{self as adv_text, Renderer as _};

        if self.suppressed && !self.revealed && self.reveal_p <= 0.01 {
            return;
        }
        if self.reveal_p <= 0.01 {
            return;
        }

        let state = tree.state.downcast_ref::<DockWidgetState>();
        let bounds = layout.bounds();
        let geom = self.geometry(bounds);
        let c = &self.theme.colors;
        let pivot_x = geom.surface_rect.center_x();
        let pivot_y = geom.surface_rect.y + geom.surface_rect.height;

        let dock_tx = Transformation::translate(pivot_x, pivot_y + geom.pill_dy)
            * Transformation::scale(geom.pill_scale)
            * Transformation::translate(-pivot_x, -pivot_y);

        renderer.with_transformation(dock_tx, |renderer| {
            // 1. Pill surface background + glass border
            let pill_radius = if self.is_popup { 27.0 } else { 0.0 };
            renderer.fill_quad(
                Quad {
                    bounds: geom.surface_rect,
                    border: Border {
                        color: c.glass_border(),
                        width: 1.0,
                        radius: pill_radius.into(),
                    },
                    shadow: Shadow {
                        color: with_alpha(Color::BLACK, if self.is_popup { 0.28 } else { 0.16 }),
                        offset: Vector::new(0.0, 6.0),
                        blur_radius: if self.is_popup { 20.0 } else { 10.0 },
                    },
                    snap: true,
                },
                Background::Color(c.glass_surface()),
            );

            // Inner row with subtle parallax
            let icons_tx = Transformation::translate(0.0, geom.icons_dy);
            renderer.with_transformation(icons_tx, |renderer| {
                // 2. Accent Pill Launcher Button (46x34)
                let l_scale = state.launcher_scale.value();
                let l_rad = state.launcher_radius.value().clamp(10.0, 17.0);
                let l_cx = geom.launcher_rect.center_x();
                let l_cy = geom.launcher_rect.center_y();
                let l_tx = Transformation::translate(l_cx, l_cy)
                    * Transformation::scale(l_scale)
                    * Transformation::translate(-l_cx, -l_cy);

                renderer.with_transformation(l_tx, |renderer| {
                    renderer.fill_quad(
                        Quad {
                            bounds: geom.launcher_rect,
                            border: Border {
                                radius: l_rad.into(),
                                ..Default::default()
                            },
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Background::Color(c.primary),
                    );
                    if let Some(child_layout) = layout.children().next() {
                        let ic_x = l_cx - 8.0;
                        let ic_y = l_cy - 8.0;
                        let ic_tx = Transformation::translate(
                            ic_x - child_layout.bounds().x,
                            ic_y - child_layout.bounds().y,
                        );
                        renderer.with_transformation(ic_tx, |renderer| {
                            self.launcher_icon.as_widget().draw(
                                &tree.children[0],
                                renderer,
                                theme,
                                style,
                                child_layout,
                                cursor,
                                viewport,
                            );
                        });
                    }
                });

                // 3. First divider (only when pinned apps exist)
                let div_y = geom.surface_rect.y + (geom.surface_rect.height - DIVIDER_H) * 0.5;
                if !self.pinned_slots.is_empty() {
                    let div1_x = geom.row_x + LAUNCHER_W + ROW_SPACING;
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle {
                                x: div1_x,
                                y: div_y,
                                width: DIVIDER_W,
                                height: DIVIDER_H,
                            },
                            border: Border::default(),
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Background::Color(with_alpha(c.outline_variant, 0.7)),
                    );
                }

                // Helper to draw a section's slots (non-dragged first, dragged on top!)
                let draw_section = |renderer: &mut iced::Renderer,
                                    section: DockSection,
                                    sec_x: f32,
                                    slots: &[DockSlotData],
                                    icons: &[Element<'a, DockMessage>],
                                    tree_offset: usize,
                                    anims: &HashMap<String, SlotAnim>| {
                    let mut draw_order: Vec<usize> = (0..slots.len()).collect();
                    if let Some(d) = &state.drag
                        && d.active
                        && d.section == section
                        && let Some(pos) = draw_order.iter().position(|&i| i == d.from_idx)
                    {
                        let item = draw_order.remove(pos);
                        draw_order.push(item);
                    }

                    for idx in draw_order {
                        let slot = &slots[idx];
                        let key = slot.app_id.to_ascii_lowercase();
                        let anim = anims.get(&key);
                        let sx = anim.map(|a| a.x.value()).unwrap_or(idx as f32 * SLOT_STEP);
                        let sy = anim.map(|a| a.y.value()).unwrap_or(0.0);
                        let s_scale = anim.map(|a| a.scale.value()).unwrap_or(1.0);
                        let s_rad = anim.map(|a| a.radius.value()).unwrap_or(17.0);
                        let hov_t = anim.map(|a| a.hover_t.value().clamp(0.0, 1.0)).unwrap_or(0.0);

                        let slot_x = sec_x + sx;
                        let slot_y = geom.row_y + sy;

                        // 34x34 rounded icon container
                        let pill_rect = Rectangle {
                            x: slot_x + (SLOT_W - 34.0) * 0.5,
                            y: slot_y + 2.0,
                            width: 34.0,
                            height: 34.0,
                        };
                        let bg_col = if slot.focused {
                            c.primary_container
                        } else {
                            lerp_color(
                                with_alpha(c.surface_container_high, 0.0),
                                c.surface_container_high,
                                hov_t,
                            )
                        };

                        let pcx = pill_rect.center_x();
                        let pcy = pill_rect.center_y();
                        let slot_tx = Transformation::translate(pcx, pcy)
                            * Transformation::scale(s_scale)
                            * Transformation::translate(-pcx, -pcy);

                        renderer.with_transformation(slot_tx, |renderer| {
                            if bg_col.a > 0.005 {
                                renderer.fill_quad(
                                    Quad {
                                        bounds: pill_rect,
                                        border: Border {
                                            radius: s_rad.into(),
                                            ..Default::default()
                                        },
                                        shadow: Shadow::default(),
                                        snap: true,
                                    },
                                    Background::Color(bg_col),
                                );
                            }

                            // 24x24 AppIcon centered
                            if let Some(child_layout) = layout.children().nth(tree_offset + idx) {
                                let ic_x = pcx - 12.0;
                                let ic_y = pcy - 12.0;
                                let ic_tx = Transformation::translate(
                                    ic_x - child_layout.bounds().x,
                                    ic_y - child_layout.bounds().y,
                                );
                                renderer.with_transformation(ic_tx, |renderer| {
                                    icons[idx].as_widget().draw(
                                        &tree.children[tree_offset + idx],
                                        renderer,
                                        theme,
                                        style,
                                        child_layout,
                                        cursor,
                                        viewport,
                                    );
                                });
                            }

                            // Top-right multi-window count badge (win_count > 1) — drawn in a nested
                            // layer so its pill quad always renders strictly ON TOP of the app icon!
                            if slot.win_count > 1 {
                                let label = if slot.win_count > 9 {
                                    "9+".to_string()
                                } else {
                                    slot.win_count.to_string()
                                };
                                let bw = if label.len() > 1 { 20.0 } else { 15.0 };
                                let bh = 15.0;
                                let badge_rect = Rectangle {
                                    x: pill_rect.x + pill_rect.width - bw + 4.0,
                                    y: pill_rect.y - 3.0,
                                    width: bw,
                                    height: bh,
                                };
                                let badge_bg = if slot.focused {
                                    c.primary
                                } else {
                                    c.surface_container_highest
                                };
                                let badge_fg = if slot.focused {
                                    c.on_primary
                                } else {
                                    c.on_surface
                                };
                                let layer_bounds = Rectangle {
                                    x: badge_rect.x - 2.0,
                                    y: badge_rect.y - 2.0,
                                    width: badge_rect.width + 4.0,
                                    height: badge_rect.height + 4.0,
                                };
                                renderer.with_layer(layer_bounds, |renderer| {
                                    renderer.fill_quad(
                                        Quad {
                                            bounds: badge_rect,
                                            border: Border {
                                                color: c.glass_border(),
                                                width: 1.0,
                                                radius: 7.5.into(),
                                            },
                                            shadow: Shadow::default(),
                                            snap: true,
                                        },
                                        Background::Color(badge_bg),
                                    );
                                    renderer.fill_text(
                                        adv_text::Text {
                                            content: label,
                                            bounds: Size::new(bw, bh),
                                            size: 9.0.into(),
                                            line_height: adv_text::LineHeight::default(),
                                            font: self.theme.font_sans_bold,
                                            align_x: adv_text::Alignment::Center,
                                            align_y: iced::alignment::Vertical::Center,
                                            shaping: adv_text::Shaping::Basic,
                                            wrapping: adv_text::Wrapping::None,
                                            ellipsize: adv_text::Ellipsize::None,
                                        },
                                        Point::new(badge_rect.center_x(), badge_rect.center_y()),
                                        badge_fg,
                                        badge_rect,
                                    );
                                });
                            }
                        });

                        // Bottom running indicator dots (up to 3)
                        let dot_count = slot.win_count.min(3);
                        if dot_count > 0 {
                            let mut dot_ws = [0.0f32; 3];
                            let mut total_dw = 0.0f32;
                            for di in 0..dot_count {
                                let w = anim
                                    .map(|a| a.dot_widths[di].value().max(3.0))
                                    .unwrap_or(6.0);
                                dot_ws[di] = w;
                                total_dw += w;
                            }
                            total_dw += (dot_count.saturating_sub(1) as f32) * 2.0;
                            let mut dx = slot_x + (SLOT_W - total_dw) * 0.5;
                            let dy = slot_y + SLOT_H - 4.0;
                            for di in 0..dot_count {
                                let is_active_dot = di == slot.active_dot;
                                let dot_col = if slot.win_count > 1 {
                                    if is_active_dot {
                                        if slot.focused {
                                            c.primary
                                        } else {
                                            with_alpha(c.primary, 0.72)
                                        }
                                    } else {
                                        c.on_surface_variant
                                    }
                                } else if slot.focused {
                                    c.primary
                                } else {
                                    c.on_surface_variant
                                };
                                renderer.fill_quad(
                                    Quad {
                                        bounds: Rectangle {
                                            x: dx,
                                            y: dy,
                                            width: dot_ws[di],
                                            height: 3.0,
                                        },
                                        border: Border {
                                            radius: 1.5.into(),
                                            ..Default::default()
                                        },
                                        shadow: Shadow::default(),
                                        snap: true,
                                    },
                                    Background::Color(dot_col),
                                );
                                dx += dot_ws[di] + 2.0;
                            }
                        }
                    }
                };

                // 4. Pinned slots
                if !self.pinned_slots.is_empty() {
                    draw_section(
                        renderer,
                        DockSection::Pinned,
                        geom.pinned_x,
                        &self.pinned_slots,
                        &self.pinned_icons,
                        1,
                        &state.pinned_anims,
                    );
                }

                // 5. Divider before unpinned running apps
                if !self.unpinned_slots.is_empty() {
                    let div2_x = geom.unpinned_x - ROW_SPACING - DIVIDER_W;
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle {
                                x: div2_x,
                                y: div_y,
                                width: DIVIDER_W,
                                height: DIVIDER_H,
                            },
                            border: Border::default(),
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Background::Color(with_alpha(c.outline_variant, 0.7)),
                    );

                    // 6. Unpinned running slots
                    draw_section(
                        renderer,
                        DockSection::Unpinned,
                        geom.unpinned_x,
                        &self.unpinned_slots,
                        &self.unpinned_icons,
                        1 + self.pinned_icons.len(),
                        &state.unpinned_anims,
                    );
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suppression_respects_game_mode_and_exact_app_id() {
        let mut cfg = ShellConfig::default();
        let mut comp = UmbrielState::default();
        assert!(!compute_is_suppressed(&cfg, &comp, "eDP-1", (1920, 1080)));

        cfg.dock.game_mode = true;
        assert!(compute_is_suppressed(&cfg, &comp, "eDP-1", (1920, 1080)));
        cfg.dock.game_mode = false;

        cfg.dock.suppress_apps = vec!["steam_app_123".into()];
        comp.windows.push(WindowInfo {
            id: "1".into(),
            pid: 0,
            app_id: "Steam_App_123".into(),
            title: "Game".into(),
            output: "eDP-1".into(),
            workspace: "1".into(),
            column: 0,
            row: 0,
            active: true,
            focused: true,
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
            x: 100.0,
            y: 100.0,
            w: 1280.0,
            h: 720.0,
            scratchpad: String::new(),
        });
        assert!(compute_is_suppressed(&cfg, &comp, "eDP-1", (1920, 1080)));
        assert!(!compute_is_suppressed(&cfg, &comp, "HDMI-A-1", (1920, 1080)));
    }

    #[test]
    fn unpinned_order_stays_stable_and_reorders() {
        let mut shared = DockSharedState::default();
        let cfg = ShellConfig::default();
        let mut comp = UmbrielState::default();
        let mk = |id: &str, app: &str| WindowInfo {
            id: id.into(),
            pid: 0,
            app_id: app.into(),
            title: app.into(),
            output: "eDP-1".into(),
            workspace: "1".into(),
            column: 0,
            row: 0,
            active: false,
            focused: false,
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
            scratchpad: String::new(),
        };
        comp.windows.push(mk("1", "firefox"));
        comp.windows.push(mk("2", "foot"));
        comp.windows.push(mk("3", "obsidian"));
        shared.sync_from_compositor(&cfg, &comp);
        assert_eq!(shared.unpinned_order, vec!["firefox", "foot", "obsidian"]);
        shared.reorder_unpinned(2, 0);
        assert_eq!(shared.unpinned_order, vec!["obsidian", "firefox", "foot"]);
        // Re-syncing keeps user order even if compositor order differs
        shared.sync_from_compositor(&cfg, &comp);
        assert_eq!(shared.unpinned_order, vec!["obsidian", "firefox", "foot"]);
    }
}
