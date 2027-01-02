//! Adaptive Expressive Hub + Spotlight/Raycast Hybrid App Launcher matching `v2.1.0`
//! `LauncherContent.qml` + `LauncherHelpers.js` (including every v2.1.0 animation):
//! - Pill search bar (`height: 46`, `radius: 23`) with dynamic mode badge (`BANG`/`CALC`/`RUN`/`WEB`)
//! - Smoothly collapsible category filter chip bar (`200ms OutCubic` height/margin + `160ms` fade,
//!   press squish `0.94`, active `1px primary(0.4)` border)
//! - 3 cross-fading / slide-up views (`110ms` Grid/List fade, `220ms` Search slide-up `14 -> 0` + `180ms` fade):
//!   - Browse Grid (virtualized 6 cols, `88px` cells, standalone gliding `gridHighlight`, cell hover
//!     lift `1.05` / press squish `0.92`, category-switch `add`/`move`/`remove` transitions, marquee label)
//!   - Browse List (virtualized `48px` rows, gliding `listHighlight`, press squish `0.97`, displaced Y glide)
//!   - Search Results (gliding `searchHighlight` with `58 <-> 50` height & pop scale, row enter
//!     `x -10 -> 0` / `scale 0.90 -> 1.0 OutBack` / `opacity 0 -> 1`, vertical rank glide, exit fade,
//!     and per-digit animated calculator display with prefix/suffix diffing)
//! - Right-click on any app cell/row opens M3E `ContextMenu` (`New Window`, `Pin`/`Unpin`)
//! - Animated rounded footer bar (`160ms` vertical hint cross-slide + `popSpring` `1.12`/`0.86` quick actions)

use expd_core::config::ShellConfig;
use expd_core::desktop::{AppCatalog, DesktopApp, initial_for_name};
use expd_core::runtime::LauncherEvalResult;
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, SPATIAL_DEFAULT, Spring, SpringPreset};
use expd_ui::theme::{ExpdTheme, lerp_color, with_alpha};
use expd_ui::widgets::marquee::MarqueeText;
use expd_ui::widgets::tile::smooth_pill_button;
use expd_ui::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{
    Id, Image, Space, Svg, column, container, rich_text, row, scrollable, span, stack, text,
    text_input,
};
use iced::{
    Alignment, Background, Border, Color, Element, Event, Length, Padding, Point, Rectangle, Shadow,
    Size, Transformation, mouse, window,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub const GRID_COLS: usize = 6;
const GRID_CELL_H: f32 = 88.0;
const LIST_ROW_H: f32 = 48.0;
const LIST_ROW_GAP: f32 = 4.0;
const LIST_ROW_STRIDE: f32 = LIST_ROW_H + LIST_ROW_GAP;
const SEARCH_CALC_H: f32 = 58.0;
const SEARCH_ROW_H: f32 = 50.0;
const SEARCH_ROW_GAP: f32 = 4.0;

/// Critically-damped `~150ms OutCubic` gliding spring for selection highlights & bars.
const GLIDE_SPRING: SpringPreset = SpringPreset {
    stiffness: 360.0,
    damping: 38.0,
};
/// Critically-damped `~200ms OutCubic` spring for category bar collapse & search slide-up.
const PANEL_SPRING: SpringPreset = SpringPreset {
    stiffness: 240.0,
    damping: 31.0,
};
/// Critically-damped `~110–150ms` cross-fade spring.
const FADE_SPRING: SpringPreset = SpringPreset {
    stiffness: 440.0,
    damping: 42.0,
};
/// Matches `v2.1.0` `Motion.popSpring` (`13.0 / 0.44`) for quick actions, search highlight & calc digits.
const POP_SPRING: SpringPreset = SpringPreset {
    stiffness: 510.0,
    damping: 24.0,
};

#[inline]
fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

#[inline]
fn ease_in_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

#[inline]
fn ease_out_back(t: f32, overshoot: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c3 = overshoot + 1.0;
    let u = t - 1.0;
    1.0 + c3 * u * u * u + overshoot * u * u
}

#[inline]
fn scaled_dur_ms(ms: f32, scale: MotionScale) -> f32 {
    if scale.reduce_motion {
        1.0
    } else {
        (ms / scale.speed.clamp(0.25, 4.0)).max(1.0)
    }
}

pub fn launcher_search_id() -> Id {
    Id::new("expd-launcher-search-input")
}

pub fn launcher_scroll_id() -> Id {
    Id::new("expd-launcher-scroll")
}

pub fn launcher_list_scroll_id() -> Id {
    Id::new("expd-launcher-list-scroll")
}

pub fn launcher_search_scroll_id() -> Id {
    Id::new("expd-launcher-search-scroll")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LauncherQueryMode {
    Search,
    Bang,
    Calc,
    Run,
    Web,
}

impl LauncherQueryMode {
    pub fn badge_label(self) -> Option<&'static str> {
        match self {
            Self::Search => None,
            Self::Bang => Some("BANG"),
            Self::Calc => Some("CALC"),
            Self::Run => Some("RUN"),
            Self::Web => Some("WEB"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LauncherRowKind {
    App,
    Calc,
    Shell,
    Url,
    BangSuggest,
    Cmd,
}

#[derive(Debug, Clone)]
pub struct LauncherRow {
    pub kind: LauncherRowKind,
    pub item_id: String,
    pub title: String,
    pub match_indices: Vec<usize>,
    pub subtitle: String,
    pub badge: String,
    pub icon: IconName,
    pub value: String,
    pub url: String,
    pub pinned: bool,
    pub category: String,
}

#[derive(Debug, Clone)]
pub enum LauncherMessage {
    QueryChanged(String),
    ClearQuery,
    SelectCategory(String),
    HoverIndex(usize),
    ActivateIndex { index: usize, shift: bool },
    ActivateSelected { shift: bool },
    AppRightClicked {
        app_id: String,
        pinned: bool,
        anchor_x: f32,
    },
    QuickCommand(String),
    Scrolled {
        offset_y: f32,
        viewport_h: f32,
    },
    SearchScrolled {
        offset_y: f32,
        viewport_h: f32,
    },
}

struct SystemCmdDef {
    id: &'static str,
    name: &'static str,
    desc: &'static str,
    icon: IconName,
    keywords: &'static str,
}

const SYSTEM_COMMANDS: &[SystemCmdDef] = &[
    SystemCmdDef {
        id: "cmd:settings",
        name: "Shell Settings",
        desc: "Open expd settings window",
        icon: IconName::Settings,
        keywords: "settings config preferences appearance dock",
    },
    SystemCmdDef {
        id: "cmd:screenshot",
        name: "Screenshot",
        desc: "Capture region or fullscreen screenshot",
        icon: IconName::Camera,
        keywords: "screenshot capture snip image",
    },
    SystemCmdDef {
        id: "cmd:record",
        name: "Screen Record",
        desc: "Record a screen region to MP4",
        icon: IconName::Record,
        keywords: "record video screen capture wf-recorder",
    },
    SystemCmdDef {
        id: "cmd:colorpicker",
        name: "Color Picker",
        desc: "Pick a pixel color hex from screen",
        icon: IconName::Pipette,
        keywords: "color picker hex pipette eyedropper",
    },
    SystemCmdDef {
        id: "cmd:wallpapers",
        name: "Wallpapers",
        desc: "Browse wallpapers & theme palette",
        icon: IconName::Wallpaper,
        keywords: "wallpaper background theme",
    },
    SystemCmdDef {
        id: "cmd:session",
        name: "Power & Session",
        desc: "Lock, suspend, reboot or shut down",
        icon: IconName::Power,
        keywords: "power session shutdown logout",
    },
    SystemCmdDef {
        id: "cmd:dnd",
        name: "Toggle Do Not Disturb",
        desc: "Mute or unmute notification toasts",
        icon: IconName::BellOff,
        keywords: "dnd notifications mute quiet",
    },
    SystemCmdDef {
        id: "cmd:dock",
        name: "Cycle Dock Mode",
        desc: "Switch between popup, always, and off",
        icon: IconName::Dock,
        keywords: "dock taskbar panel mode",
    },
    SystemCmdDef {
        id: "cmd:qs",
        name: "Quick Settings",
        desc: "Open controls, Wi-Fi, Bluetooth & audio",
        icon: IconName::Sliders,
        keywords: "settings quick controls wifi bluetooth audio",
    },
    SystemCmdDef {
        id: "cmd:notifications",
        name: "Notifications",
        desc: "Open notification center",
        icon: IconName::Bell,
        keywords: "notifications alerts history",
    },
    SystemCmdDef {
        id: "cmd:media",
        name: "Media Player",
        desc: "Open media controls & visualizer",
        icon: IconName::Music,
        keywords: "media music player audio",
    },
    SystemCmdDef {
        id: "cmd:calendar",
        name: "Calendar",
        desc: "Open calendar & agenda",
        icon: IconName::Calendar,
        keywords: "calendar date agenda schedule",
    },
    SystemCmdDef {
        id: "cmd:lock",
        name: "Lock Screen",
        desc: "Lock the current session",
        icon: IconName::Lock,
        keywords: "lock screen session",
    },
    SystemCmdDef {
        id: "cmd:suspend",
        name: "Suspend / Sleep",
        desc: "Put the computer to sleep",
        icon: IconName::Moon,
        keywords: "sleep suspend hibernate",
    },
    SystemCmdDef {
        id: "cmd:reboot",
        name: "Reboot",
        desc: "Restart the computer",
        icon: IconName::Restart,
        keywords: "reboot restart system",
    },
    SystemCmdDef {
        id: "cmd:poweroff",
        name: "Power Off",
        desc: "Shut down the computer",
        icon: IconName::Power,
        keywords: "shutdown poweroff turn off",
    },
];

// ───────────────────── Per-Item Animation State ─────────────────────

#[derive(Debug, Clone)]
struct GridItemAnim {
    from_col: f32,
    from_row: f32,
    to_col: f32,
    to_row: f32,
    cur_col: f32,
    cur_row: f32,
    move_at: Option<Instant>,
    add_at: Option<Instant>,
    scale: f32,
    opacity: f32,
}

#[derive(Debug, Clone)]
struct ExitingGridItem {
    row: LauncherRow,
    col: f32,
    grid_row: f32,
    started_at: Instant,
    scale: f32,
    opacity: f32,
}

#[derive(Debug, Clone)]
struct SearchRowAnim {
    from_y: f32,
    to_y: f32,
    cur_y: f32,
    move_at: Option<Instant>,
    add_at: Option<Instant>,
    dx: f32,
    scale: f32,
    opacity: f32,
}

#[derive(Debug, Clone)]
struct ExitingSearchRow {
    row: LauncherRow,
    y: f32,
    height: f32,
    started_at: Instant,
    scale: f32,
    opacity: f32,
}

#[derive(Debug, Clone)]
struct CalcDigit {
    ch: char,
    tick_at: Option<Instant>,
    dy: f32,
    opacity: f32,
    scale: Spring,
}

pub struct LauncherState {
    pub query: String,
    pub active_category: String,
    pub list_view_mode: bool,
    pub selected_idx: usize,
    pub eval_query: String,
    pub eval_result: Option<LauncherEvalResult>,
    pub categories: Vec<String>,
    pub browse_items: Vec<LauncherRow>,
    pub search_items: Vec<LauncherRow>,
    pub scroll_y: f32,
    pub viewport_h: f32,
    pub search_scroll_y: f32,
    pub search_viewport_h: f32,

    // View-level animations (matching v2.1.0 LauncherContent.qml)
    cat_bar_t: Spring,
    grid_op: Spring,
    list_op: Spring,
    search_op: Spring,
    search_slide_y: Spring,
    footer_search_t: Spring,

    // Gliding selection highlights
    grid_hl_col: Spring,
    grid_hl_row: Spring,
    grid_hl_op: Spring,
    list_hl_y: Spring,
    list_hl_op: Spring,
    search_hl_y: Spring,
    search_hl_h: Spring,
    search_hl_op: Spring,
    search_hl_scale: Spring,

    // Per-item add/move/remove animations
    grid_anims: HashMap<String, GridItemAnim>,
    exiting_grid: Vec<ExitingGridItem>,
    search_anims: HashMap<String, SearchRowAnim>,
    exiting_search: Vec<ExitingSearchRow>,

    // Per-digit animated calculator display
    calc_digits: Vec<CalcDigit>,
    calc_display_str: String,
}

impl Default for LauncherState {
    fn default() -> Self {
        Self {
            query: String::new(),
            active_category: "All".to_string(),
            list_view_mode: false,
            selected_idx: 0,
            eval_query: String::new(),
            eval_result: None,
            categories: vec!["All".to_string(), "Pinned".to_string()],
            browse_items: Vec::new(),
            search_items: Vec::new(),
            scroll_y: 0.0,
            viewport_h: 360.0,
            search_scroll_y: 0.0,
            search_viewport_h: 390.0,
            cat_bar_t: Spring::new_normalized(1.0, PANEL_SPRING),
            grid_op: Spring::new_normalized(1.0, FADE_SPRING),
            list_op: Spring::new_normalized(0.0, FADE_SPRING),
            search_op: Spring::new_normalized(0.0, PANEL_SPRING),
            search_slide_y: Spring::new(14.0, PANEL_SPRING),
            footer_search_t: Spring::new_normalized(0.0, GLIDE_SPRING),
            grid_hl_col: Spring::new_normalized(0.0, GLIDE_SPRING),
            grid_hl_row: Spring::new_normalized(0.0, GLIDE_SPRING),
            grid_hl_op: Spring::new_normalized(1.0, FADE_SPRING),
            list_hl_y: Spring::new(0.0, GLIDE_SPRING),
            list_hl_op: Spring::new_normalized(0.0, FADE_SPRING),
            search_hl_y: Spring::new(0.0, GLIDE_SPRING),
            search_hl_h: Spring::new(SEARCH_ROW_H, GLIDE_SPRING),
            search_hl_op: Spring::new_normalized(0.0, FADE_SPRING),
            search_hl_scale: Spring::new_normalized(0.94, POP_SPRING),
            grid_anims: HashMap::new(),
            exiting_grid: Vec::new(),
            search_anims: HashMap::new(),
            exiting_search: Vec::new(),
            calc_digits: Vec::new(),
            calc_display_str: String::new(),
        }
    }
}

fn search_row_y_and_h(rows: &[LauncherRow], idx: usize) -> (f32, f32) {
    let first_calc = rows
        .first()
        .is_some_and(|r| r.kind == LauncherRowKind::Calc);
    let h = if idx == 0 && first_calc {
        SEARCH_CALC_H
    } else {
        SEARCH_ROW_H
    };
    let y = if idx == 0 {
        0.0
    } else {
        let first_stride = if first_calc {
            SEARCH_CALC_H + SEARCH_ROW_GAP
        } else {
            SEARCH_ROW_H + SEARCH_ROW_GAP
        };
        first_stride + (idx - 1) as f32 * (SEARCH_ROW_H + SEARCH_ROW_GAP)
    };
    (y, h)
}

fn search_row_key(row: &LauncherRow) -> String {
    if row.kind == LauncherRowKind::Calc {
        "__calc__".to_string()
    } else {
        format!("{:?}:{}", row.kind, row.item_id)
    }
}

impl LauncherState {
    pub fn trimmed_query(&self) -> &str {
        self.query.trim()
    }

    pub fn is_search_mode(&self) -> bool {
        !self.trimmed_query().is_empty()
    }

    pub fn has_rust_math(&self) -> bool {
        let q = self.trimmed_query();
        self.eval_query.trim() == q
            && self
                .eval_result
                .as_ref()
                .and_then(|r| r.math.as_ref())
                .is_some_and(|m| !m.is_empty())
    }

    pub fn query_mode(&self) -> LauncherQueryMode {
        let q = self.trimmed_query();
        let has_bang = self.eval_query.trim() == q
            && self
                .eval_result
                .as_ref()
                .and_then(|r| r.bang.as_ref())
                .and_then(|b| b.entry.as_ref())
                .is_some();
        if q.starts_with('!') || has_bang {
            LauncherQueryMode::Bang
        } else if q.starts_with('=') || self.has_rust_math() {
            LauncherQueryMode::Calc
        } else if q.starts_with('>') {
            LauncherQueryMode::Run
        } else if q.starts_with('?') {
            LauncherQueryMode::Web
        } else {
            LauncherQueryMode::Search
        }
    }

    pub fn active_list(&self) -> &[LauncherRow] {
        if self.is_search_mode() {
            &self.search_items
        } else {
            &self.browse_items
        }
    }

    pub fn selected_row(&self) -> Option<&LauncherRow> {
        self.active_list().get(self.selected_idx)
    }

    pub fn on_open(&mut self, apps: &AppCatalog, cfg: &ShellConfig) {
        self.query.clear();
        self.eval_query.clear();
        self.eval_result = None;
        self.selected_idx = 0;
        self.scroll_y = 0.0;
        self.search_scroll_y = 0.0;
        self.exiting_grid.clear();
        self.exiting_search.clear();
        self.search_anims.clear();
        self.calc_digits.clear();
        self.calc_display_str.clear();

        self.rebuild_categories(apps);
        self.rebuild_browse_inner(apps, cfg, false);
        self.search_items.clear();

        // Snap view-level & highlight springs cleanly on fresh open
        self.cat_bar_t.snap(1.0);
        self.grid_op.snap(if self.list_view_mode { 0.0 } else { 1.0 });
        self.list_op.snap(if self.list_view_mode { 1.0 } else { 0.0 });
        self.search_op.snap(0.0);
        self.search_slide_y.snap(14.0);
        self.footer_search_t.snap(0.0);

        self.grid_hl_col.snap(0.0);
        self.grid_hl_row.snap(0.0);
        self.grid_hl_op.snap(if !self.list_view_mode && !self.browse_items.is_empty() {
            1.0
        } else {
            0.0
        });
        self.list_hl_y.snap(0.0);
        self.list_hl_op.snap(if self.list_view_mode && !self.browse_items.is_empty() {
            1.0
        } else {
            0.0
        });
        self.search_hl_y.snap(0.0);
        self.search_hl_h.snap(SEARCH_ROW_H);
        self.search_hl_op.snap(0.0);
        self.search_hl_scale.snap(0.94);
    }

    /// Synchronize all view-level & selection highlight spring targets to current state.
    pub fn sync_anim_targets(&mut self) {
        let search = self.is_search_mode();
        let grid_shown = !search && !self.list_view_mode;
        let list_shown = !search && self.list_view_mode;

        self.cat_bar_t.set_target(if search { 0.0 } else { 1.0 });
        self.grid_op.set_target(if grid_shown { 1.0 } else { 0.0 });
        self.list_op.set_target(if list_shown { 1.0 } else { 0.0 });
        self.search_op.set_target(if search { 1.0 } else { 0.0 });
        self.search_slide_y.set_target(if search { 0.0 } else { 14.0 });
        self.footer_search_t.set_target(if search { 1.0 } else { 0.0 });

        // Browse Grid highlight
        let grid_active =
            grid_shown && !self.browse_items.is_empty() && self.selected_idx < self.browse_items.len();
        self.grid_hl_op.set_target(if grid_active { 1.0 } else { 0.0 });
        if grid_active {
            let col = (self.selected_idx % GRID_COLS) as f32;
            let row = (self.selected_idx / GRID_COLS) as f32;
            if self.grid_hl_op.value() < 0.05 {
                self.grid_hl_col.snap(col);
                self.grid_hl_row.snap(row);
            } else {
                self.grid_hl_col.set_target(col);
                self.grid_hl_row.set_target(row);
            }
        }

        // Browse List highlight
        let list_active =
            list_shown && !self.browse_items.is_empty() && self.selected_idx < self.browse_items.len();
        self.list_hl_op.set_target(if list_active { 1.0 } else { 0.0 });
        if list_active {
            let target_y = self.selected_idx as f32 * LIST_ROW_STRIDE;
            if self.list_hl_op.value() < 0.05 {
                self.list_hl_y.snap(target_y);
            } else {
                self.list_hl_y.set_target(target_y);
            }
        }

        // Search Results highlight
        let search_active =
            search && !self.search_items.is_empty() && self.selected_idx < self.search_items.len();
        self.search_hl_op
            .set_target(if search_active { 1.0 } else { 0.0 });
        self.search_hl_scale
            .set_target(if search_active { 1.0 } else { 0.94 });
        if search_active {
            let (ty, th) = search_row_y_and_h(&self.search_items, self.selected_idx);
            if self.search_hl_op.value() < 0.05 {
                self.search_hl_y.snap(ty);
                self.search_hl_h.snap(th);
            } else {
                self.search_hl_y.set_target(ty);
                self.search_hl_h.set_target(th);
            }
        }
    }

    pub fn is_animating(&self) -> bool {
        !self.cat_bar_t.is_settled()
            || !self.grid_op.is_settled()
            || !self.list_op.is_settled()
            || !self.search_op.is_settled()
            || !self.search_slide_y.is_settled()
            || !self.footer_search_t.is_settled()
            || !self.grid_hl_col.is_settled()
            || !self.grid_hl_row.is_settled()
            || !self.grid_hl_op.is_settled()
            || !self.list_hl_y.is_settled()
            || !self.list_hl_op.is_settled()
            || !self.search_hl_y.is_settled()
            || !self.search_hl_h.is_settled()
            || !self.search_hl_op.is_settled()
            || !self.search_hl_scale.is_settled()
            || !self.exiting_grid.is_empty()
            || !self.exiting_search.is_empty()
            || self
                .grid_anims
                .values()
                .any(|a| a.move_at.is_some() || a.add_at.is_some())
            || self
                .search_anims
                .values()
                .any(|a| a.move_at.is_some() || a.add_at.is_some())
            || self
                .calc_digits
                .iter()
                .any(|d| d.tick_at.is_some() || !d.scale.is_settled())
    }

    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) {
        if dt > 0.0 {
            let _ = self.cat_bar_t.step(dt, scale);
            let _ = self.grid_op.step(dt, scale);
            let _ = self.list_op.step(dt, scale);
            let _ = self.search_op.step(dt, scale);
            let _ = self.search_slide_y.step(dt, scale);
            let _ = self.footer_search_t.step(dt, scale);

            let _ = self.grid_hl_col.step(dt, scale);
            let _ = self.grid_hl_row.step(dt, scale);
            let _ = self.grid_hl_op.step(dt, scale);
            let _ = self.list_hl_y.step(dt, scale);
            let _ = self.list_hl_op.step(dt, scale);
            let _ = self.search_hl_y.step(dt, scale);
            let _ = self.search_hl_h.step(dt, scale);
            let _ = self.search_hl_op.step(dt, scale);
            let _ = self.search_hl_scale.step(dt, scale);
        }

        // Step per-item Browse Grid transitions (`add`: 130ms op / 180ms OutBack(1.25); `move`: 160ms OutCubic)
        let grid_move_dur = scaled_dur_ms(160.0, scale);
        let grid_add_op_dur = scaled_dur_ms(130.0, scale);
        let grid_add_sc_dur = scaled_dur_ms(180.0, scale);
        for anim in self.grid_anims.values_mut() {
            if let Some(t0) = anim.move_at {
                let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / grid_move_dur)
                    .clamp(0.0, 1.0);
                let e = ease_out_cubic(raw);
                anim.cur_col = anim.from_col + (anim.to_col - anim.from_col) * e;
                anim.cur_row = anim.from_row + (anim.to_row - anim.from_row) * e;
                if raw >= 1.0 {
                    anim.cur_col = anim.to_col;
                    anim.cur_row = anim.to_row;
                    anim.move_at = None;
                }
            }
            if let Some(t0) = anim.add_at {
                let el = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                let op_raw = (el / grid_add_op_dur).clamp(0.0, 1.0);
                let sc_raw = (el / grid_add_sc_dur).clamp(0.0, 1.0);
                anim.opacity = ease_out_cubic(op_raw);
                anim.scale = 0.72 + 0.28 * ease_out_back(sc_raw, 1.25);
                if op_raw >= 1.0 && sc_raw >= 1.0 {
                    anim.opacity = 1.0;
                    anim.scale = 1.0;
                    anim.add_at = None;
                }
            }
        }

        // Step exiting Browse Grid cells (`90ms InCubic`, scale `1.0 -> 0.72`, opacity `1.0 -> 0.0`)
        let grid_rem_dur = scaled_dur_ms(90.0, scale);
        self.exiting_grid.retain_mut(|ex| {
            let raw = (now.saturating_duration_since(ex.started_at).as_secs_f32() * 1000.0
                / grid_rem_dur)
                .clamp(0.0, 1.0);
            let e = ease_in_cubic(raw);
            ex.opacity = (1.0 - e).max(0.0);
            ex.scale = 1.0 - 0.28 * e;
            raw < 1.0
        });

        // Step per-item Search Row transitions (`add`: 140ms op, 200ms OutBack(1.15) scale, 180ms x -10->0; `move`: 200ms y)
        let s_move_dur = scaled_dur_ms(200.0, scale);
        let s_add_op_dur = scaled_dur_ms(140.0, scale);
        let s_add_sc_dur = scaled_dur_ms(200.0, scale);
        let s_add_x_dur = scaled_dur_ms(180.0, scale);
        for anim in self.search_anims.values_mut() {
            if let Some(t0) = anim.move_at {
                let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / s_move_dur)
                    .clamp(0.0, 1.0);
                let e = ease_out_cubic(raw);
                anim.cur_y = anim.from_y + (anim.to_y - anim.from_y) * e;
                if raw >= 1.0 {
                    anim.cur_y = anim.to_y;
                    anim.move_at = None;
                }
            }
            if let Some(t0) = anim.add_at {
                let el = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                let op_raw = (el / s_add_op_dur).clamp(0.0, 1.0);
                let sc_raw = (el / s_add_sc_dur).clamp(0.0, 1.0);
                let x_raw = (el / s_add_x_dur).clamp(0.0, 1.0);
                anim.opacity = ease_out_cubic(op_raw);
                anim.scale = 0.90 + 0.10 * ease_out_back(sc_raw, 1.15);
                anim.dx = -10.0 * (1.0 - ease_out_cubic(x_raw));
                if op_raw >= 1.0 && sc_raw >= 1.0 && x_raw >= 1.0 {
                    anim.opacity = 1.0;
                    anim.scale = 1.0;
                    anim.dx = 0.0;
                    anim.add_at = None;
                }
            }
        }

        // Step exiting Search Rows (`100ms InCubic`, scale `1.0 -> 0.92`, opacity `1.0 -> 0.0`)
        let s_rem_dur = scaled_dur_ms(100.0, scale);
        self.exiting_search.retain_mut(|ex| {
            let raw = (now.saturating_duration_since(ex.started_at).as_secs_f32() * 1000.0
                / s_rem_dur)
                .clamp(0.0, 1.0);
            let e = ease_in_cubic(raw);
            ex.opacity = (1.0 - e).max(0.0);
            ex.scale = 1.0 - 0.08 * e;
            raw < 1.0
        });

        // Step per-digit calculator animations (`150ms dy 6->0`, `140ms op 0.25->1`, `POP_SPRING scale 0.82->1`)
        let dig_y_dur = scaled_dur_ms(150.0, scale);
        let dig_op_dur = scaled_dur_ms(140.0, scale);
        for d in &mut self.calc_digits {
            if dt > 0.0 && !d.scale.is_settled() {
                let _ = d.scale.step(dt, scale);
            }
            if let Some(t0) = d.tick_at {
                let el = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                let y_raw = (el / dig_y_dur).clamp(0.0, 1.0);
                let op_raw = (el / dig_op_dur).clamp(0.0, 1.0);
                d.dy = 6.0 * (1.0 - ease_out_cubic(y_raw));
                d.opacity = 0.25 + 0.75 * ease_out_cubic(op_raw);
                if y_raw >= 1.0 && op_raw >= 1.0 {
                    d.dy = 0.0;
                    d.opacity = 1.0;
                    d.tick_at = None;
                }
            }
        }
    }

    pub fn ensure_selected_visible(&mut self) -> Option<f32> {
        if self.is_search_mode() {
            if self.search_items.is_empty() || self.selected_idx >= self.search_items.len() {
                return None;
            }
            let (row_top, row_h) = search_row_y_and_h(&self.search_items, self.selected_idx);
            let vh = self.search_viewport_h.max(160.0);
            let next_y = if row_top < self.search_scroll_y {
                row_top
            } else if row_top + row_h > self.search_scroll_y + vh {
                (row_top + row_h - vh).max(0.0)
            } else {
                return None;
            };
            self.search_scroll_y = next_y;
            return Some(next_y);
        }
        let (row_top, row_h) = if self.list_view_mode {
            (self.selected_idx as f32 * LIST_ROW_STRIDE, LIST_ROW_STRIDE)
        } else {
            ((self.selected_idx / GRID_COLS) as f32 * GRID_CELL_H, GRID_CELL_H)
        };
        let vh = self.viewport_h.max(160.0);
        let next_y = if row_top < self.scroll_y {
            row_top
        } else if row_top + row_h > self.scroll_y + vh {
            (row_top + row_h - vh).max(0.0)
        } else {
            return None;
        };
        self.scroll_y = next_y;
        Some(next_y)
    }

    pub fn set_eval_result(
        &mut self,
        query: String,
        result: LauncherEvalResult,
        apps: &AppCatalog,
        cfg: &ShellConfig,
    ) {
        if query.trim() == self.trimmed_query() {
            self.eval_query = query;
            self.eval_result = Some(result);
            self.rebuild_search(apps, cfg);
        }
    }

    pub fn rebuild_all(&mut self, apps: &AppCatalog, cfg: &ShellConfig) {
        self.rebuild_categories(apps);
        self.rebuild_browse_inner(apps, cfg, false);
        if self.is_search_mode() {
            self.rebuild_search(apps, cfg);
        } else {
            self.search_items.clear();
            self.search_anims.clear();
            self.exiting_search.clear();
        }
        self.sync_anim_targets();
    }

    pub fn rebuild_categories(&mut self, apps: &AppCatalog) {
        let mut present: HashSet<&'static str> = HashSet::new();
        for app in &apps.apps {
            if app.no_display {
                continue;
            }
            if let Some(cat) = primary_xdg_category(app) {
                present.insert(cat);
            }
        }
        let ordered = [
            "Development",
            "Internet",
            "Multimedia",
            "Graphics",
            "Office",
            "Games",
            "System",
            "Utilities",
            "Settings",
            "Education",
            "Science",
        ];
        let mut cats = vec!["All".to_string(), "Pinned".to_string()];
        for c in ordered {
            if present.contains(c) {
                cats.push(c.to_string());
            }
        }
        if !cats.iter().any(|c| c == &self.active_category) {
            self.active_category = "All".to_string();
        }
        self.categories = cats;
    }

    pub fn rebuild_browse(&mut self, apps: &AppCatalog, cfg: &ShellConfig) {
        self.rebuild_browse_inner(apps, cfg, true);
        self.sync_anim_targets();
    }

    fn rebuild_browse_inner(&mut self, apps: &AppCatalog, cfg: &ShellConfig, animate: bool) {
        let now = Instant::now();
        let prev_items = std::mem::take(&mut self.browse_items);
        let prev_anims = std::mem::take(&mut self.grid_anims);

        let pin_set: HashSet<String> = cfg
            .dock
            .pinned_apps
            .iter()
            .map(|p| p.to_ascii_lowercase())
            .collect();
        let pin_rank: HashMap<String, usize> = cfg
            .dock
            .pinned_apps
            .iter()
            .enumerate()
            .map(|(i, p)| (p.to_ascii_lowercase(), i))
            .collect();

        let mut filtered: Vec<&DesktopApp> = apps
            .apps
            .iter()
            .filter(|a| !a.no_display && !a.name.trim().is_empty())
            .filter(|a| match self.active_category.as_str() {
                "All" => true,
                "Pinned" => pin_set.contains(&a.id.to_ascii_lowercase()),
                cat => primary_xdg_category(a) == Some(cat),
            })
            .collect();

        filtered.sort_by(|a, b| {
            if self.active_category == "Pinned" {
                let ra = pin_rank
                    .get(&a.id.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(usize::MAX);
                let rb = pin_rank
                    .get(&b.id.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(usize::MAX);
                return ra
                    .cmp(&rb)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            }
            if cfg.launcher.sort_by_usage {
                let ca = cfg.launcher.launch_counts.get(&a.id).copied().unwrap_or(0);
                let cb = cfg.launcher.launch_counts.get(&b.id).copied().unwrap_or(0);
                if ca != cb {
                    return cb.cmp(&ca);
                }
            }
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        });

        let next_items: Vec<LauncherRow> = filtered
            .into_iter()
            .map(|a| {
                let pinned = pin_set.contains(&a.id.to_ascii_lowercase());
                let cat = primary_xdg_category(a).unwrap_or("").to_string();
                let desc = if !a.comment.is_empty() {
                    a.comment.clone()
                } else {
                    a.generic_name.clone()
                };
                LauncherRow {
                    kind: LauncherRowKind::App,
                    item_id: a.id.clone(),
                    title: a.name.clone(),
                    match_indices: Vec::new(),
                    subtitle: desc,
                    badge: cat.clone(),
                    icon: IconName::Apps,
                    value: a.id.clone(),
                    url: String::new(),
                    pinned,
                    category: cat,
                }
            })
            .collect();

        let next_ids: HashSet<&str> = next_items.iter().map(|r| r.item_id.as_str()).collect();
        let mut next_anims = HashMap::with_capacity(next_items.len());

        // Spawn smooth `90ms InCubic` exits for visible removed grid items
        if animate && !self.list_view_mode && !prev_items.is_empty() {
            let vis_top = self.scroll_y - GRID_CELL_H;
            let vis_bot = self.scroll_y + self.viewport_h.max(320.0) + GRID_CELL_H;
            for (i, old_row) in prev_items.into_iter().enumerate() {
                if !next_ids.contains(old_row.item_id.as_str()) {
                    let (col, row) = prev_anims
                        .get(&old_row.item_id)
                        .map(|a| (a.cur_col, a.cur_row))
                        .unwrap_or(((i % GRID_COLS) as f32, (i / GRID_COLS) as f32));
                    let y = row * GRID_CELL_H;
                    if y >= vis_top && y <= vis_bot && self.exiting_grid.len() < 36 {
                        self.exiting_grid.push(ExitingGridItem {
                            row: old_row,
                            col,
                            grid_row: row,
                            started_at: now,
                            scale: 1.0,
                            opacity: 1.0,
                        });
                    }
                }
            }
        } else {
            self.exiting_grid.clear();
        }

        // Compute `add` & `move` transitions for next items
        for (i, row) in next_items.iter().enumerate() {
            let to_col = (i % GRID_COLS) as f32;
            let to_row = (i / GRID_COLS) as f32;
            if animate {
                if let Some(old) = prev_anims.get(&row.item_id) {
                    let moved = (old.cur_col - to_col).abs() > 0.01
                        || (old.cur_row - to_row).abs() > 0.01;
                    next_anims.insert(
                        row.item_id.clone(),
                        GridItemAnim {
                            from_col: old.cur_col,
                            from_row: old.cur_row,
                            to_col,
                            to_row,
                            cur_col: if moved { old.cur_col } else { to_col },
                            cur_row: if moved { old.cur_row } else { to_row },
                            move_at: moved.then_some(now),
                            add_at: old.add_at,
                            scale: old.scale,
                            opacity: old.opacity,
                        },
                    );
                } else {
                    next_anims.insert(
                        row.item_id.clone(),
                        GridItemAnim {
                            from_col: to_col,
                            from_row: to_row,
                            to_col,
                            to_row,
                            cur_col: to_col,
                            cur_row: to_row,
                            move_at: None,
                            add_at: Some(now),
                            scale: 0.72,
                            opacity: 0.0,
                        },
                    );
                }
            } else {
                next_anims.insert(
                    row.item_id.clone(),
                    GridItemAnim {
                        from_col: to_col,
                        from_row: to_row,
                        to_col,
                        to_row,
                        cur_col: to_col,
                        cur_row: to_row,
                        move_at: None,
                        add_at: None,
                        scale: 1.0,
                        opacity: 1.0,
                    },
                );
            }
        }

        self.browse_items = next_items;
        self.grid_anims = next_anims;

        if !self.is_search_mode() {
            if self.browse_items.is_empty() {
                self.selected_idx = 0;
            } else {
                self.selected_idx = self.selected_idx.min(self.browse_items.len() - 1);
            }
        }
    }

    pub fn rebuild_search(&mut self, apps: &AppCatalog, cfg: &ShellConfig) {
        let q = self.trimmed_query().to_string();
        if q.is_empty() {
            self.search_items.clear();
            self.search_anims.clear();
            self.exiting_search.clear();
            self.calc_digits.clear();
            self.calc_display_str.clear();
            self.selected_idx = 0;
            self.sync_anim_targets();
            return;
        }

        let pin_set: HashSet<String> = cfg
            .dock
            .pinned_apps
            .iter()
            .map(|p| p.to_ascii_lowercase())
            .collect();

        let mut rows: Vec<LauncherRow> = Vec::new();
        let eval = if self.eval_query.trim() == q {
            self.eval_result.as_ref()
        } else {
            None
        };

        // 1. Run shell mode (`>cmd`)
        if let Some(cmd) = q.strip_prefix('>').map(str::trim) {
            if !cmd.is_empty() {
                rows.push(LauncherRow {
                    kind: LauncherRowKind::Shell,
                    item_id: "shell".into(),
                    title: format!("Run `{cmd}`"),
                    match_indices: Vec::new(),
                    subtitle: "Enter to run in background  ·  Shift+Enter in terminal".into(),
                    badge: "RUN".into(),
                    icon: IconName::Terminal,
                    value: cmd.to_string(),
                    url: String::new(),
                    pinned: false,
                    category: String::new(),
                });
            }
            self.commit_search_rows(rows);
            return;
        }

        // 2. Web search mode (`?query`)
        if let Some(web_q) = q.strip_prefix('?').map(str::trim) {
            if !web_q.is_empty() {
                let encoded = url_encode(web_q);
                rows.push(LauncherRow {
                    kind: LauncherRowKind::Url,
                    item_id: "web".into(),
                    title: format!("Search web for \"{web_q}\""),
                    match_indices: Vec::new(),
                    subtitle: "Open in default browser".into(),
                    badge: "WEB".into(),
                    icon: IconName::Globe,
                    value: web_q.to_string(),
                    url: format!("https://www.google.com/search?q={encoded}"),
                    pinned: false,
                    category: String::new(),
                });
            }
            self.commit_search_rows(rows);
            return;
        }

        // 3. Calculator (`=expr` or Rust math result)
        if let Some(math_val) = eval.and_then(|e| e.math.as_ref()).filter(|m| !m.is_empty()) {
            let expr = q.strip_prefix('=').unwrap_or(&q).trim();
            rows.push(LauncherRow {
                kind: LauncherRowKind::Calc,
                item_id: math_val.clone(),
                title: math_val.clone(),
                match_indices: Vec::new(),
                subtitle: format!("{expr}  ·  Enter to copy result"),
                badge: "CALC".into(),
                icon: IconName::Calculator,
                value: math_val.clone(),
                url: String::new(),
                pinned: false,
                category: String::new(),
            });
            if q.starts_with('=') {
                self.commit_search_rows(rows);
                return;
            }
        } else if let Some(expr) = q.strip_prefix('=').map(str::trim) {
            rows.push(LauncherRow {
                kind: LauncherRowKind::Calc,
                item_id: "…".into(),
                title: "…".into(),
                match_indices: Vec::new(),
                subtitle: if expr.is_empty() {
                    "Type a math expression (e.g. =2^10 + 42)".into()
                } else {
                    format!("Evaluating {expr}…")
                },
                badge: "CALC".into(),
                icon: IconName::Calculator,
                value: String::new(),
                url: String::new(),
                pinned: false,
                category: String::new(),
            });
            self.commit_search_rows(rows);
            return;
        }

        // 4. DuckDuckGo-style !bangs
        if let Some(parsed) = eval.and_then(|e| e.bang.as_ref())
            && let Some(entry) = &parsed.entry
        {
            let encoded = url_encode(&parsed.query);
            let url = entry.url_template.replace("{{{s}}}", &encoded);
            let title = if parsed.query.is_empty() {
                format!("Open {}", entry.name)
            } else {
                format!("Search {} for \"{}\"", entry.name, parsed.query)
            };
            rows.push(LauncherRow {
                kind: LauncherRowKind::Url,
                item_id: format!("bang:{}", entry.trigger),
                title,
                match_indices: Vec::new(),
                subtitle: format!("!{}  ·  {}", entry.trigger, entry.name),
                badge: "BANG".into(),
                icon: IconName::Globe,
                value: parsed.query.clone(),
                url,
                pinned: false,
                category: String::new(),
            });
        }
        if q.starts_with('!') {
            if let Some(suggs) = eval.map(|e| &e.suggestions) {
                for s in suggs {
                    rows.push(LauncherRow {
                        kind: LauncherRowKind::BangSuggest,
                        item_id: format!("sugg:{}", s.trigger),
                        title: format!("!{} — {}", s.trigger, s.name),
                        match_indices: Vec::new(),
                        subtitle: "Press Enter to use this bang".into(),
                        badge: "BANG".into(),
                        icon: IconName::Sparkles,
                        value: format!("!{} ", s.trigger),
                        url: String::new(),
                        pinned: false,
                        category: String::new(),
                    });
                }
            }
            if rows.is_empty() {
                let encoded = url_encode(&q);
                rows.push(LauncherRow {
                    kind: LauncherRowKind::Url,
                    item_id: "__bang_fallback__".into(),
                    title: format!("Bang search: {q}"),
                    match_indices: Vec::new(),
                    subtitle: "Press Enter to open via DuckDuckGo".into(),
                    badge: "BANG".into(),
                    icon: IconName::Globe,
                    value: q.clone(),
                    url: format!("https://duckduckgo.com/?q={encoded}"),
                    pinned: false,
                    category: String::new(),
                });
            }
            self.commit_search_rows(rows);
            return;
        }

        // 5. Fuzzy-matched Desktop Apps + System Commands
        let mut scored: Vec<(f32, LauncherRow)> = Vec::new();
        for app in &apps.apps {
            if app.no_display || app.name.trim().is_empty() {
                continue;
            }
            let (mut score, indices) = fuzzy_score(&app.name, &q);
            if score <= 0.0 {
                let (s_id, _) = fuzzy_score(&app.id, &q);
                let (s_gen, _) = fuzzy_score(&app.generic_name, &q);
                let (s_com, _) = fuzzy_score(&app.comment, &q);
                score = (s_id * 0.85).max(s_gen * 0.75).max(s_com * 0.65);
            }
            if score > 0.0 {
                let uses = cfg.launcher.launch_counts.get(&app.id).copied().unwrap_or(0) as f32;
                let boost = (uses * 2.5).min(30.0);
                let pinned = pin_set.contains(&app.id.to_ascii_lowercase());
                let desc = if !app.comment.is_empty() {
                    app.comment.clone()
                } else {
                    app.generic_name.clone()
                };
                scored.push((
                    score + boost,
                    LauncherRow {
                        kind: LauncherRowKind::App,
                        item_id: app.id.clone(),
                        title: app.name.clone(),
                        match_indices: indices,
                        subtitle: desc,
                        badge: if pinned { "PINNED" } else { "APP" }.into(),
                        icon: IconName::Apps,
                        value: app.id.clone(),
                        url: String::new(),
                        pinned,
                        category: primary_xdg_category(app).unwrap_or("").to_string(),
                    },
                ));
            }
        }

        for cmd in SYSTEM_COMMANDS {
            let (mut score, indices) = fuzzy_score(cmd.name, &q);
            if score <= 0.0 {
                let (sk, _) = fuzzy_score(cmd.keywords, &q);
                score = sk * 0.8;
            }
            if score > 0.0 {
                scored.push((
                    score - 4.0,
                    LauncherRow {
                        kind: LauncherRowKind::Cmd,
                        item_id: cmd.id.to_string(),
                        title: cmd.name.to_string(),
                        match_indices: indices,
                        subtitle: cmd.desc.to_string(),
                        badge: "CMD".into(),
                        icon: cmd.icon,
                        value: cmd.id.to_string(),
                        url: String::new(),
                        pinned: false,
                        category: String::new(),
                    },
                ));
            }
        }

        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, row) in scored.into_iter().take(24) {
            rows.push(row);
        }

        // Fallback web search if no results
        if rows.is_empty() {
            let encoded = url_encode(&q);
            rows.push(LauncherRow {
                kind: LauncherRowKind::Url,
                item_id: "web-fallback".into(),
                title: format!("Search web for \"{q}\""),
                match_indices: Vec::new(),
                subtitle: "Open Google search in default browser".into(),
                badge: "WEB".into(),
                icon: IconName::Globe,
                value: q.clone(),
                url: format!("https://www.google.com/search?q={encoded}"),
                pinned: false,
                category: String::new(),
            });
        }

        self.commit_search_rows(rows);
    }

    /// Reconcile previous and next search rows with exact `v2.1.0` `add`/`move`/`remove` transitions
    /// plus per-digit calculator diffing.
    fn commit_search_rows(&mut self, rows: Vec<LauncherRow>) {
        let now = Instant::now();
        let prev_rows = std::mem::take(&mut self.search_items);
        let prev_anims = std::mem::take(&mut self.search_anims);

        let next_keys: HashSet<String> = rows.iter().map(search_row_key).collect();

        // Spawn `100ms InCubic` exits for departing search rows
        let vis_top = self.search_scroll_y - 60.0;
        let vis_bot = self.search_scroll_y + self.search_viewport_h.max(360.0) + 60.0;
        for (i, old_row) in prev_rows.iter().enumerate() {
            let k = search_row_key(old_row);
            if !next_keys.contains(&k) {
                let (default_y, h) = search_row_y_and_h(&prev_rows, i);
                let y = prev_anims.get(&k).map(|a| a.cur_y).unwrap_or(default_y);
                if y >= vis_top && y <= vis_bot && self.exiting_search.len() < 16 {
                    self.exiting_search.push(ExitingSearchRow {
                        row: old_row.clone(),
                        y,
                        height: h,
                        started_at: now,
                        scale: 1.0,
                        opacity: 1.0,
                    });
                }
            }
        }

        let mut next_anims = HashMap::with_capacity(rows.len());
        for (i, r) in rows.iter().enumerate() {
            let k = search_row_key(r);
            let (to_y, _) = search_row_y_and_h(&rows, i);
            if let Some(old) = prev_anims.get(&k) {
                let moved = (old.cur_y - to_y).abs() > 0.5;
                next_anims.insert(
                    k,
                    SearchRowAnim {
                        from_y: old.cur_y,
                        to_y,
                        cur_y: if moved { old.cur_y } else { to_y },
                        move_at: moved.then_some(now),
                        add_at: old.add_at,
                        dx: old.dx,
                        scale: old.scale,
                        opacity: old.opacity,
                    },
                );
            } else {
                next_anims.insert(
                    k,
                    SearchRowAnim {
                        from_y: to_y,
                        to_y,
                        cur_y: to_y,
                        move_at: None,
                        add_at: Some(now),
                        dx: -10.0,
                        scale: 0.90,
                        opacity: 0.0,
                    },
                );
            }
        }

        // Sync per-digit animated calculator display if first row is Calc
        if let Some(calc) = rows.first().filter(|r| r.kind == LauncherRowKind::Calc) {
            let disp = if calc.item_id.is_empty() {
                "…"
            } else {
                calc.item_id.as_str()
            };
            self.sync_calc_digits(disp, now);
        } else {
            self.calc_digits.clear();
            self.calc_display_str.clear();
        }

        self.search_items = rows;
        self.search_anims = next_anims;
        self.selected_idx = 0;
        self.sync_anim_targets();
    }

    /// Exact `v2.1.0` `calcDigitsRow.syncDigits` prefix/suffix character diffing.
    fn sync_calc_digits(&mut self, next: &str, now: Instant) {
        if self.calc_display_str == next {
            return;
        }
        let cur_chars: Vec<char> = self.calc_digits.iter().map(|d| d.ch).collect();
        let next_chars: Vec<char> = next.chars().collect();
        let min_len = cur_chars.len().min(next_chars.len());

        let mut pre = 0usize;
        while pre < min_len && cur_chars[pre] == next_chars[pre] {
            pre += 1;
        }

        let mut suf = 0usize;
        while suf < (min_len - pre)
            && cur_chars[cur_chars.len() - 1 - suf] == next_chars[next_chars.len() - 1 - suf]
        {
            suf += 1;
        }

        let old_mid = cur_chars.len() - pre - suf;
        let new_mid = next_chars.len() - pre - suf;
        let shared = old_mid.min(new_mid);

        for i in 0..shared {
            let d = &mut self.calc_digits[pre + i];
            d.ch = next_chars[pre + i];
            d.tick_at = Some(now);
            d.dy = 6.0;
            d.opacity = 0.25;
            d.scale.snap(0.82);
            d.scale.set_target(1.0);
        }
        if old_mid > new_mid {
            self.calc_digits
                .drain((pre + shared)..(pre + old_mid));
        }
        for i in shared..new_mid {
            let mut s = Spring::new_normalized(0.82, POP_SPRING);
            s.set_target(1.0);
            self.calc_digits.insert(
                pre + i,
                CalcDigit {
                    ch: next_chars[pre + i],
                    tick_at: Some(now),
                    dy: 6.0,
                    opacity: 0.25,
                    scale: s,
                },
            );
        }
        self.calc_display_str = next.to_string();
    }

    pub fn move_selection_vertical(&mut self, delta: i32) {
        let len = self.active_list().len();
        if len == 0 {
            self.selected_idx = 0;
            self.sync_anim_targets();
            return;
        }
        let step = if !self.is_search_mode() && !self.list_view_mode {
            GRID_COLS as i32
        } else {
            1
        };
        let next = (self.selected_idx as i32 + delta * step).clamp(0, (len - 1) as i32);
        self.selected_idx = next as usize;
        self.sync_anim_targets();
    }

    pub fn move_selection_horizontal(&mut self, delta: i32) -> bool {
        if self.is_search_mode() || self.list_view_mode {
            return false;
        }
        let len = self.browse_items.len();
        if len == 0 {
            return false;
        }
        let next = (self.selected_idx as i32 + delta).clamp(0, (len - 1) as i32);
        self.selected_idx = next as usize;
        self.sync_anim_targets();
        true
    }
}

/// Exact port of `v2.1.0` `LauncherHelpers.js` `fuzzyScore(text, q)`.
pub fn fuzzy_score(text: &str, q: &str) -> (f32, Vec<usize>) {
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let n: Vec<char> = q.to_lowercase().chars().collect();
    if n.is_empty() || t.is_empty() || n.len() > t.len() {
        return (0.0, Vec::new());
    }

    // Prefix match
    if t.starts_with(&n) {
        let idx = (0..n.len()).collect();
        return (120.0 + (n.len() as f32 / t.len() as f32) * 30.0, idx);
    }

    // Contiguous substring match
    if let Some(sub_pos) = t.windows(n.len()).position(|w| w == n.as_slice()) {
        let idx = (sub_pos..sub_pos + n.len()).collect();
        let word_boundary = if sub_pos == 0
            || matches!(t[sub_pos - 1], ' ' | '-' | '_' | '.')
        {
            25.0
        } else {
            0.0
        };
        return (85.0 + word_boundary - sub_pos as f32 * 0.5, idx);
    }

    // Subsequence fuzzy match
    let mut qi = 0usize;
    let mut indices = Vec::with_capacity(n.len());
    let mut consecutive = 0u32;
    let mut score = 0.0f32;
    for (ti, &ch) in t.iter().enumerate() {
        if qi < n.len() && ch == n[qi] {
            indices.push(ti);
            score += 8.0;
            if ti == 0 || matches!(t[ti - 1], ' ' | '-' | '_' | '.') {
                score += 12.0;
            }
            if consecutive > 0 {
                score += 6.0 * consecutive as f32;
            }
            consecutive += 1;
            qi += 1;
        } else {
            consecutive = 0;
        }
    }
    if qi < n.len() {
        return (0.0, Vec::new());
    }
    (score - (t.len() - n.len()) as f32 * 0.15, indices)
}

fn primary_xdg_category(app: &DesktopApp) -> Option<&'static str> {
    for raw in &app.categories {
        let mapped = match raw.as_str() {
            "Development" => Some("Development"),
            "Network" | "WebBrowser" | "Email" | "InstantMessaging" => Some("Internet"),
            "AudioVideo" | "Audio" | "Video" | "Music" => Some("Multimedia"),
            "Graphics" | "Photography" => Some("Graphics"),
            "Office" => Some("Office"),
            "Game" => Some("Games"),
            "System" | "TerminalEmulator" | "FileManager" => Some("System"),
            "Utility" | "Accessibility" | "Archiving" => Some("Utilities"),
            "Settings" | "DesktopSettings" => Some("Settings"),
            "Education" => Some("Education"),
            "Science" => Some("Science"),
            _ => None,
        };
        if mapped.is_some() {
            return mapped;
        }
    }
    None
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push_str(&format!("{b:02X}"));
            }
        }
    }
    out
}

fn app_icon_widget<'a>(
    app_id: &str,
    fallback_name: &str,
    size: f32,
    badge_radius: f32,
    font_size: f32,
    selected: bool,
    opacity: f32,
    apps: &AppCatalog,
    icon_cache: &RefCell<AppIconCache>,
    theme: &ExpdTheme,
) -> Element<'a, LauncherMessage> {
    let icon_name = apps.icon_for_app_id(app_id);
    let resolved = icon_name
        .as_deref()
        .map(|n| icon_cache.borrow_mut().resolve(n))
        .unwrap_or(ResolvedIcon::Missing);
    let op = opacity.clamp(0.0, 1.0);
    match resolved {
        ResolvedIcon::Raster(h) => Image::new(h)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .opacity(op)
            .into(),
        ResolvedIcon::Svg(h) => Svg::new(h)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .opacity(op)
            .into(),
        ResolvedIcon::Missing => {
            let init = initial_for_name(if fallback_name.is_empty() {
                app_id
            } else {
                fallback_name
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
                text(init)
                    .size(font_size)
                    .line_height(text::LineHeight::Relative(1.0))
                    .font(theme.font_sans_bold)
                    .color(with_alpha(fg, fg.a * op))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center)
                    .align_y(iced::alignment::Vertical::Center),
            )
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(bg, bg.a * op))),
                border: Border {
                    radius: badge_radius.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        }
    }
}

pub fn view<'a>(
    state: &'a LauncherState,
    apps: &'a AppCatalog,
    icon_cache: &'a RefCell<AppIconCache>,
    theme: &ExpdTheme,
) -> Element<'a, LauncherMessage> {
    let c = &theme.colors;
    let mode = state.query_mode();

    // ── 1. Search Bar (height: 46, radius: 23) ──
    let leading: Element<'a, LauncherMessage> = if let Some(lbl) = mode.badge_label() {
        let bg = c.primary_container;
        let fg = c.on_primary_container;
        container(
            text(lbl)
                .size(10)
                .font(theme.font_sans_bold)
                .color(fg),
        )
        .height(Length::Fixed(24.0))
        .padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 8.0,
        })
        .center_y(Length::Fixed(24.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        vector_icon(IconName::Search, 16.0, c.primary).into()
    };

    let fg_surf = c.on_surface;
    let fg_var = c.on_surface_variant;
    let prim_cont = c.primary_container;
    let input = text_input("Search apps, !bangs, =math, >cmd, ?web…", &state.query)
        .id(launcher_search_id())
        .size(14)
        .font(theme.font_sans)
        .padding(Padding::from(0.0))
        .width(Length::Fill)
        .on_input(LauncherMessage::QueryChanged)
        .on_submit(LauncherMessage::ActivateSelected { shift: false })
        .style(move |_t, _st| text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: fg_var,
            placeholder: fg_var,
            value: fg_surf,
            selection: prim_cont,
        });

    let mut search_row = row![leading, input]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if !state.query.is_empty() {
        search_row = search_row.push(smooth_pill_button(
            vector_icon(IconName::Close, 13.0, c.on_surface_variant),
            Length::Fixed(26.0),
            26.0,
            0.0,
            Color::TRANSPARENT,
            c.surface_container_highest,
            LauncherMessage::ClearQuery,
        ));
    }

    let surf_high = c.surface_container_high;
    let prim = c.primary;
    let search_bar = container(search_row)
        .width(Length::Fill)
        .height(Length::Fixed(46.0))
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 16.0,
        })
        .center_y(Length::Fixed(46.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(surf_high)),
            border: Border {
                color: with_alpha(prim, 0.75),
                width: 1.5,
                radius: 23.0.into(),
            },
            ..Default::default()
        });

    // ── 2. Smoothly Collapsible Category Filter Bar (200ms height + 160ms opacity) ──
    let mut main_col = column![search_bar]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill);
    main_col = main_col.push(Space::new().height(Length::Fixed(12.0)));

    let cat_t = state.cat_bar_t.value().clamp(0.0, 1.0);
    if cat_t > 0.01 {
        let cat_op = (cat_t * 1.25).clamp(0.0, 1.0);
        let cat_theme = theme.with_opacity(cat_op);
        let cc = &cat_theme.colors;

        let mut cat_row = row![].spacing(6).align_y(Alignment::Center);
        for cat in &state.categories {
            let sel = state.active_category == *cat;
            cat_row = cat_row.push(Element::new(CategoryChipBtn {
                label: text(cat.as_str())
                    .size(11)
                    .font(if sel {
                        theme.font_sans_semibold
                    } else {
                        theme.font_sans_medium
                    })
                    .color(if sel {
                        cc.on_primary_container
                    } else {
                        cc.on_surface_variant
                    })
                    .into(),
                bg_rest: if sel {
                    cc.primary_container
                } else {
                    cc.surface_container_high
                },
                bg_hover: if sel {
                    cc.primary_container
                } else {
                    cc.surface_container_highest
                },
                border_color: if sel {
                    with_alpha(cc.primary, 0.4 * cat_op)
                } else {
                    Color::TRANSPARENT
                },
                border_width: if sel { 1.0 } else { 0.0 },
                on_press: LauncherMessage::SelectCategory(cat.clone()),
            }));
        }

        let cat_scroll = scrollable(cat_row)
            .width(Length::Fill)
            .height(Length::Fixed(30.0))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::hidden(),
            ));

        let cur_h = (30.0 * cat_t).max(1.0);
        main_col = main_col.push(
            container(cat_scroll)
                .width(Length::Fill)
                .height(Length::Fixed(cur_h))
                .clip(true),
        );
        let gap_below = 12.0 * cat_t;
        if gap_below > 0.25 {
            main_col = main_col.push(Space::new().height(Length::Fixed(gap_below)));
        }
    }

    // ── 3. Main Content Area (3 Cross-Fading / Slide-Up Animated Views) ──
    let grid_op = state.grid_op.value().clamp(0.0, 1.0);
    let list_op = state.list_op.value().clamp(0.0, 1.0);
    let search_op = state.search_op.value().clamp(0.0, 1.0);
    let search_dy = state.search_slide_y.value();

    let mut content_layers: Vec<Element<'a, LauncherMessage>> = Vec::new();
    if grid_op > 0.01 {
        let gt = theme.with_opacity(grid_op);
        content_layers.push(view_browse_grid(state, apps, icon_cache, &gt, grid_op));
    }
    if list_op > 0.01 {
        let lt = theme.with_opacity(list_op);
        content_layers.push(view_browse_list(state, apps, icon_cache, &lt, list_op));
    }
    if search_op > 0.01 {
        let st = theme.with_opacity(search_op);
        let s_el = view_search_results(state, apps, icon_cache, &st, search_op);
        if search_dy.abs() > 0.15 {
            content_layers.push(Element::new(SlideWrap {
                child: s_el,
                dy: search_dy,
            }));
        } else {
            content_layers.push(s_el);
        }
    }

    let content_area: Element<'a, LauncherMessage> = if content_layers.is_empty() {
        Space::new().width(Length::Fill).height(Length::Fill).into()
    } else if content_layers.len() == 1 {
        content_layers.pop().unwrap()
    } else {
        stack(content_layers)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    main_col = main_col.push(
        container(content_area)
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true),
    );
    main_col = main_col.push(Space::new().height(Length::Fixed(12.0)));

    // ── 4. Animated Rounded Footer Bar (vertical cross-slide hints + popSpring quick actions) ──
    let f_t = state.footer_search_t.value().clamp(0.0, 1.0);
    let browse_hint = if state.list_view_mode {
        "↵ Launch   ·   Tab Grid   ·   Right-click Menu"
    } else {
        "↵ Launch   ·   Tab List   ·   Right-click Menu"
    };
    let search_hint = "↵ Run / Open   ·   ↑↓ Navigate   ·   Esc Clear";

    let hint_widget: Element<'a, LauncherMessage> = Element::new(FooterHintSlide {
        browse_text: text(browse_hint)
            .size(11)
            .font(theme.font_sans)
            .color(with_alpha(c.on_surface_variant, c.on_surface_variant.a * (1.0 - f_t)))
            .into(),
        search_text: text(search_hint)
            .size(11)
            .font(theme.font_sans)
            .color(with_alpha(c.on_surface_variant, c.on_surface_variant.a * f_t))
            .into(),
        t: f_t,
    });

    let quick_actions = row![
        quick_action_btn(IconName::Wallpaper, "cmd:wallpapers", theme),
        quick_action_btn(IconName::Settings, "cmd:settings", theme),
        quick_action_btn(IconName::Lock, "cmd:lock", theme),
        quick_action_btn(IconName::Power, "cmd:session", theme),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let footer_bg = with_alpha(c.surface_container_high, c.surface_container_high.a * 0.6);
    let footer = container(
        row![hint_widget, quick_actions]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(32.0))
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 12.0,
    })
    .center_y(Length::Fixed(32.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(footer_bg)),
        border: Border {
            radius: 12.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    main_col = main_col.push(footer);

    container(main_col)
        .padding(Padding::from(18.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn quick_action_btn<'a>(
    icon: IconName,
    cmd: &'static str,
    theme: &ExpdTheme,
) -> Element<'a, LauncherMessage> {
    let c = &theme.colors;
    Element::new(QuickActionCircleBtn {
        icon: vector_icon(icon, 13.0, c.on_surface_variant).into(),
        hover_bg: c.surface_container_highest,
        on_press: LauncherMessage::QuickCommand(cmd.to_string()),
    })
}

// ───────────────────── 1. Animated Virtualized Browse Grid ─────────────────────

fn build_grid_cell_content<'a>(
    item: &LauncherRow,
    sel: bool,
    opacity: f32,
    apps: &'a AppCatalog,
    icon_cache: &'a RefCell<AppIconCache>,
    theme: &ExpdTheme,
) -> Element<'a, LauncherMessage> {
    let c = &theme.colors;
    let icon = app_icon_widget(
        &item.item_id,
        &item.title,
        42.0,
        12.0,
        19.0,
        sel,
        opacity,
        apps,
        icon_cache,
        theme,
    );
    let base_fg = if sel {
        c.on_primary_container
    } else {
        c.on_surface
    };
    let fg = with_alpha(base_fg, base_fg.a * opacity);
    let label: Element<'a, LauncherMessage> = if sel {
        MarqueeText::new(
            text(item.title.clone())
                .size(11)
                .font(theme.font_sans_semibold)
                .color(fg)
                .wrapping(text::Wrapping::None),
            92.0,
            true,
        )
        .into()
    } else {
        text(item.title.clone())
            .size(11)
            .font(theme.font_sans)
            .color(fg)
            .width(Length::Fixed(92.0))
            .align_x(iced::alignment::Horizontal::Center)
            .wrapping(text::Wrapping::None)
            .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
            .into()
    };

    let cell_body = column![icon, label]
        .spacing(6)
        .align_x(Alignment::Center);

    if item.pinned {
        let base_dot = if sel {
            c.on_primary_container
        } else {
            c.primary
        };
        let dot_col = with_alpha(base_dot, base_dot.a * opacity);
        stack![
            container(cell_body)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            container(
                container(Space::new())
                    .width(Length::Fixed(5.0))
                    .height(Length::Fixed(5.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dot_col)),
                        border: Border {
                            radius: 2.5.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding::from(6.0))
            .align_x(iced::alignment::Horizontal::Right)
            .align_y(iced::alignment::Vertical::Top),
        ]
        .into()
    } else {
        container(cell_body)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    }
}

fn view_browse_grid<'a>(
    state: &'a LauncherState,
    apps: &'a AppCatalog,
    icon_cache: &'a RefCell<AppIconCache>,
    theme: &ExpdTheme,
    view_op: f32,
) -> Element<'a, LauncherMessage> {
    let c = &theme.colors;
    if state.browse_items.is_empty() && state.exiting_grid.is_empty() {
        return container(
            text("No apps in this category")
                .size(13)
                .color(c.on_surface_variant),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }

    const OVERSCAN: f32 = GRID_CELL_H * 2.0;
    let total_rows = state.browse_items.len().div_ceil(GRID_COLS);
    let total_h = (total_rows as f32 * GRID_CELL_H).max(GRID_CELL_H);
    let vis_top = (state.scroll_y - OVERSCAN).max(0.0);
    let vis_bot = state.scroll_y + state.viewport_h.max(320.0) + OVERSCAN;

    let mut placements: Vec<GridSlotItem<'a>> = Vec::with_capacity(48);

    // Exiting cells (category switch fade/shrink out)
    for ex in &state.exiting_grid {
        let y = ex.grid_row * GRID_CELL_H;
        if y + GRID_CELL_H < vis_top || y > vis_bot {
            continue;
        }
        let body = build_grid_cell_content(&ex.row, false, ex.opacity * view_op, apps, icon_cache, theme);
        placements.push(GridSlotItem {
            col: ex.col,
            row: ex.grid_row,
            scale: ex.scale,
            child: container(body)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding::from(4.0))
                .into(),
        });
    }

    // Live visible cells (virtualized by animated row position)
    for (idx, item) in state.browse_items.iter().enumerate() {
        let (col, row, item_scale, item_op) = state
            .grid_anims
            .get(&item.item_id)
            .map(|a| (a.cur_col, a.cur_row, a.scale, a.opacity))
            .unwrap_or(((idx % GRID_COLS) as f32, (idx / GRID_COLS) as f32, 1.0, 1.0));
        let y = row * GRID_CELL_H;
        if y + GRID_CELL_H < vis_top || y > vis_bot {
            continue;
        }
        let sel = idx == state.selected_idx;
        let body = build_grid_cell_content(item, sel, item_op * view_op, apps, icon_cache, theme);
        let cell_el: Element<'a, LauncherMessage> = Element::new(LauncherGridCell {
            child: body,
            selected: sel,
            hover_bg: with_alpha(c.surface_container_high, c.surface_container_high.a * 0.8),
            on_hover: LauncherMessage::HoverIndex(idx),
            on_click: LauncherMessage::ActivateIndex {
                index: idx,
                shift: false,
            },
            app_id: item.item_id.clone(),
            pinned: item.pinned,
        });
        placements.push(GridSlotItem {
            col,
            row,
            scale: item_scale,
            child: cell_el,
        });
    }

    let hl_op = state.grid_hl_op.value().clamp(0.0, 1.0);
    let hl_color = with_alpha(c.primary_container, c.primary_container.a * 0.85 * hl_op);

    let canvas = Element::new(AnimatedBrowseGrid {
        items: placements,
        total_height: total_h,
        hl_col: state.grid_hl_col.value(),
        hl_row: state.grid_hl_row.value(),
        hl_visible: hl_op > 0.01 && !state.browse_items.is_empty(),
        hl_color,
    });

    scrollable(canvas)
        .id(launcher_scroll_id())
        .width(Length::Fill)
        .height(Length::Fill)
        .on_scroll(|vp| LauncherMessage::Scrolled {
            offset_y: vp.absolute_offset().y,
            viewport_h: vp.bounds().height,
        })
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(5).scroller_width(5),
        ))
        .into()
}

// ───────────────────── 2. Animated Virtualized Browse List ─────────────────────

fn view_browse_list<'a>(
    state: &'a LauncherState,
    apps: &'a AppCatalog,
    icon_cache: &'a RefCell<AppIconCache>,
    theme: &ExpdTheme,
    view_op: f32,
) -> Element<'a, LauncherMessage> {
    let c = &theme.colors;
    if state.browse_items.is_empty() {
        return container(
            text("No apps in this category")
                .size(13)
                .color(c.on_surface_variant),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }

    const OVERSCAN: f32 = LIST_ROW_STRIDE * 2.0;
    let total = state.browse_items.len();
    let total_h = (total as f32 * LIST_ROW_STRIDE).max(LIST_ROW_H);
    let vis_top = (state.scroll_y - OVERSCAN).max(0.0);
    let vis_bot = state.scroll_y + state.viewport_h.max(320.0) + OVERSCAN;
    let first_idx = ((vis_top / LIST_ROW_STRIDE).floor() as usize).min(total);
    let last_idx = ((vis_bot / LIST_ROW_STRIDE).ceil() as usize).min(total);

    let mut items = Vec::with_capacity(last_idx.saturating_sub(first_idx));
    for (idx, item) in state.browse_items[first_idx..last_idx]
        .iter()
        .enumerate()
        .map(|(off, it)| (first_idx + off, it))
    {
        let sel = idx == state.selected_idx;
        let icon = app_icon_widget(
            &item.item_id,
            &item.title,
            30.0,
            9.0,
            14.0,
            sel,
            view_op,
            apps,
            icon_cache,
            theme,
        );
        let title_col = if sel {
            c.on_primary_container
        } else {
            c.on_surface
        };
        let sub_col = if sel {
            with_alpha(c.on_primary_container, c.on_primary_container.a * 0.8)
        } else {
            c.on_surface_variant
        };

        let mut text_col = column![
            text(item.title.as_str())
                .size(13)
                .font(theme.font_sans_semibold)
                .color(title_col)
                .wrapping(text::Wrapping::None)
                .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1))),
        ]
        .spacing(1)
        .width(Length::Fill);

        if !item.subtitle.is_empty() {
            text_col = text_col.push(
                text(item.subtitle.as_str())
                    .size(11)
                    .color(sub_col)
                    .wrapping(text::Wrapping::None)
                    .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1))),
            );
        }

        let mut r = row![icon, text_col]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);

        if !item.category.is_empty() {
            let badge_bg = with_alpha(c.surface_container_highest, c.surface_container_highest.a * 0.8);
            r = r.push(
                container(
                    text(item.category.as_str())
                        .size(10)
                        .font(theme.font_sans_medium)
                        .color(c.on_surface_variant),
                )
                .height(Length::Fixed(20.0))
                .padding(Padding {
                    top: 0.0,
                    right: 6.0,
                    bottom: 0.0,
                    left: 6.0,
                })
                .center_y(Length::Fixed(20.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(badge_bg)),
                    border: Border {
                        radius: 10.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            );
        }

        let row_el: Element<'a, LauncherMessage> = Element::new(LauncherListRow {
            child: container(r)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding {
                    top: 0.0,
                    right: 12.0,
                    bottom: 0.0,
                    left: 12.0,
                })
                .center_y(Length::Fill)
                .into(),
            selected: sel,
            rest_bg: Color::TRANSPARENT,
            hover_bg: with_alpha(c.surface_container_high, c.surface_container_high.a * 0.8),
            border_color: Color::TRANSPARENT,
            border_width: 0.0,
            on_hover: LauncherMessage::HoverIndex(idx),
            on_click: LauncherMessage::ActivateIndex {
                index: idx,
                shift: false,
            },
            right_click: Some((item.item_id.clone(), item.pinned)),
        });

        items.push(ListSlotItem {
            y: idx as f32 * LIST_ROW_STRIDE,
            height: LIST_ROW_H,
            dx: 0.0,
            scale: 1.0,
            child: row_el,
        });
    }

    let hl_op = state.list_hl_op.value().clamp(0.0, 1.0);
    let canvas = Element::new(AnimatedRowList {
        items,
        total_height: total_h,
        hl_y: state.list_hl_y.value(),
        hl_h: LIST_ROW_H,
        hl_scale: 1.0,
        hl_visible: hl_op > 0.01 && !state.browse_items.is_empty(),
        hl_color: with_alpha(c.primary_container, c.primary_container.a * 0.85 * hl_op),
    });

    scrollable(canvas)
        .id(launcher_list_scroll_id())
        .width(Length::Fill)
        .height(Length::Fill)
        .on_scroll(|vp| LauncherMessage::Scrolled {
            offset_y: vp.absolute_offset().y,
            viewport_h: vp.bounds().height,
        })
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(5).scroller_width(5),
        ))
        .into()
}

// ───────────────────── 3. Animated Search Results + Per-Digit Calc ─────────────────────

fn highlighted_title<'a>(
    title: &str,
    indices: &[usize],
    base_color: Color,
    hl_color: Color,
    theme: &ExpdTheme,
) -> Element<'a, LauncherMessage> {
    if indices.is_empty() {
        return text(title.to_string())
            .size(13)
            .font(theme.font_sans_medium)
            .color(base_color)
            .wrapping(text::Wrapping::None)
            .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
            .into();
    }
    let idx_set: HashSet<usize> = indices.iter().copied().collect();
    let mut spans = Vec::new();
    let mut buf = String::new();
    let mut cur_hl = false;
    let font_bold = theme.font_sans_bold;
    let font_med = theme.font_sans_medium;
    let flush = |buf: &mut String,
                 hl: bool,
                 spans: &mut Vec<iced::widget::text::Span<'a, ()>>| {
        if buf.is_empty() {
            return;
        }
        let s = std::mem::take(buf);
        spans.push(
            span(s)
                .color(if hl { hl_color } else { base_color })
                .font(if hl { font_bold } else { font_med }),
        );
    };
    for (i, ch) in title.chars().enumerate() {
        let is_hl = idx_set.contains(&i);
        if i > 0 && is_hl != cur_hl {
            flush(&mut buf, cur_hl, &mut spans);
        }
        cur_hl = is_hl;
        buf.push(ch);
    }
    flush(&mut buf, cur_hl, &mut spans);
    rich_text(spans)
        .size(13)
        .wrapping(text::Wrapping::None)
        .into()
}

fn build_search_row_body<'a>(
    state: &'a LauncherState,
    item: &LauncherRow,
    sel: bool,
    opacity: f32,
    apps: &'a AppCatalog,
    icon_cache: &'a RefCell<AppIconCache>,
    theme: &ExpdTheme,
) -> Element<'a, LauncherMessage> {
    let c = &theme.colors;
    let is_calc = item.kind == LauncherRowKind::Calc;

    let icon: Element<'a, LauncherMessage> = if item.kind == LauncherRowKind::App {
        app_icon_widget(
            &item.item_id,
            &item.title,
            32.0,
            10.0,
            15.0,
            sel,
            opacity,
            apps,
            icon_cache,
            theme,
        )
    } else {
        let ic_bg = if sel {
            with_alpha(c.on_primary_container, c.on_primary_container.a * 0.14 * opacity)
        } else {
            with_alpha(c.surface_container_highest, c.surface_container_highest.a * opacity)
        };
        let ic_fg = if sel {
            with_alpha(c.on_primary_container, c.on_primary_container.a * opacity)
        } else {
            with_alpha(c.primary, c.primary.a * opacity)
        };
        container(vector_icon(item.icon, 16.0, ic_fg))
            .width(Length::Fixed(32.0))
            .height(Length::Fixed(32.0))
            .center_x(Length::Fixed(32.0))
            .center_y(Length::Fixed(32.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(ic_bg)),
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    };

    let base_title = if sel {
        c.on_primary_container
    } else {
        c.on_surface
    };
    let title_col = with_alpha(base_title, base_title.a * opacity);
    let base_sub = if sel {
        with_alpha(c.on_primary_container, c.on_primary_container.a * 0.8)
    } else {
        c.on_surface_variant
    };
    let sub_col = with_alpha(base_sub, base_sub.a * opacity);

    let title_el: Element<'a, LauncherMessage> = if is_calc && !state.calc_digits.is_empty() {
        let digit_els: Vec<CalcDigitSlot<'a>> = state
            .calc_digits
            .iter()
            .map(|d| {
                let d_col = with_alpha(title_col, title_col.a * d.opacity);
                CalcDigitSlot {
                    child: text(d.ch.to_string())
                        .size(16)
                        .font(theme.font_sans_bold)
                        .color(d_col)
                        .wrapping(text::Wrapping::None)
                        .into(),
                    dy: d.dy,
                    scale: d.scale.value().clamp(0.75, 1.15),
                }
            })
            .collect();
        Element::new(CalcDigitsRow { digits: digit_els })
    } else if is_calc {
        text(item.title.clone())
            .size(16)
            .font(theme.font_sans_bold)
            .color(title_col)
            .wrapping(text::Wrapping::None)
            .into()
    } else {
        highlighted_title(
            &item.title,
            &item.match_indices,
            title_col,
            with_alpha(c.primary, c.primary.a * opacity),
            theme,
        )
    };

    let mut text_col = column![title_el].spacing(1).width(Length::Fill);
    if !item.subtitle.is_empty() {
        text_col = text_col.push(
            text(item.subtitle.clone())
                .size(11)
                .color(sub_col)
                .wrapping(text::Wrapping::None)
                .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1))),
        );
    }

    let badge_bg = if sel {
        with_alpha(c.primary, c.primary.a * 0.22 * opacity)
    } else {
        with_alpha(
            c.surface_container_highest,
            c.surface_container_highest.a * 0.85 * opacity,
        )
    };
    let badge_fg = if sel {
        with_alpha(c.on_primary_container, c.on_primary_container.a * opacity)
    } else {
        with_alpha(c.on_surface_variant, c.on_surface_variant.a * opacity)
    };

    let badge = container(
        text(item.badge.clone())
            .size(10)
            .font(theme.font_sans_bold)
            .color(badge_fg),
    )
    .height(Length::Fixed(20.0))
    .padding(Padding {
        top: 0.0,
        right: 6.0,
        bottom: 0.0,
        left: 6.0,
    })
    .center_y(Length::Fixed(20.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(badge_bg)),
        border: Border {
            radius: 10.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    container(
        row![icon, text_col, badge]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding {
        top: 0.0,
        right: 12.0,
        bottom: 0.0,
        left: 12.0,
    })
    .center_y(Length::Fill)
    .into()
}

fn view_search_results<'a>(
    state: &'a LauncherState,
    apps: &'a AppCatalog,
    icon_cache: &'a RefCell<AppIconCache>,
    theme: &ExpdTheme,
    view_op: f32,
) -> Element<'a, LauncherMessage> {
    let c = &theme.colors;
    if state.search_items.is_empty() && state.exiting_search.is_empty() {
        return container(
            text("No matching apps or commands")
                .size(13)
                .color(c.on_surface_variant),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }

    let total_h = if state.search_items.is_empty() {
        SEARCH_ROW_H
    } else {
        let last_idx = state.search_items.len() - 1;
        let (y, h) = search_row_y_and_h(&state.search_items, last_idx);
        y + h
    };

    let mut items = Vec::with_capacity(state.search_items.len() + state.exiting_search.len());

    // Exiting rows (`100ms InCubic`)
    for ex in &state.exiting_search {
        let body = build_search_row_body(
            state,
            &ex.row,
            false,
            ex.opacity * view_op,
            apps,
            icon_cache,
            theme,
        );
        items.push(ListSlotItem {
            y: ex.y,
            height: ex.height,
            dx: 0.0,
            scale: ex.scale,
            child: body,
        });
    }

    // Live search rows
    for (idx, item) in state.search_items.iter().enumerate() {
        let sel = idx == state.selected_idx;
        let is_calc = item.kind == LauncherRowKind::Calc;
        let (default_y, row_h) = search_row_y_and_h(&state.search_items, idx);
        let k = search_row_key(item);
        let (y, dx, item_scale, item_op) = state
            .search_anims
            .get(&k)
            .map(|a| (a.cur_y, a.dx, a.scale, a.opacity))
            .unwrap_or((default_y, 0.0, 1.0, 1.0));

        let body = build_search_row_body(
            state,
            item,
            sel,
            item_op * view_op,
            apps,
            icon_cache,
            theme,
        );

        let rest_bg = if !sel && is_calc {
            with_alpha(c.surface_container_high, c.surface_container_high.a * 0.9 * item_op)
        } else {
            Color::TRANSPARENT
        };
        let hover_bg = if is_calc {
            with_alpha(c.surface_container_high, c.surface_container_high.a * 0.95 * item_op)
        } else {
            with_alpha(c.surface_container_high, c.surface_container_high.a * 0.75 * item_op)
        };
        let border_col = if is_calc {
            with_alpha(c.primary, c.primary.a * 0.35 * item_op)
        } else {
            Color::TRANSPARENT
        };

        let row_el: Element<'a, LauncherMessage> = Element::new(LauncherListRow {
            child: body,
            selected: sel,
            rest_bg,
            hover_bg,
            border_color: border_col,
            border_width: if is_calc { 1.0 } else { 0.0 },
            on_hover: LauncherMessage::HoverIndex(idx),
            on_click: LauncherMessage::ActivateIndex {
                index: idx,
                shift: false,
            },
            right_click: (item.kind == LauncherRowKind::App)
                .then(|| (item.item_id.clone(), item.pinned)),
        });

        items.push(ListSlotItem {
            y,
            height: row_h,
            dx,
            scale: item_scale,
            child: row_el,
        });
    }

    let hl_op = state.search_hl_op.value().clamp(0.0, 1.0);
    let canvas = Element::new(AnimatedRowList {
        items,
        total_height: total_h,
        hl_y: state.search_hl_y.value(),
        hl_h: state.search_hl_h.value().clamp(44.0, 62.0),
        hl_scale: state.search_hl_scale.value().clamp(0.90, 1.06),
        hl_visible: hl_op > 0.01 && !state.search_items.is_empty(),
        hl_color: with_alpha(c.primary_container, c.primary_container.a * 0.9 * hl_op),
    });

    scrollable(canvas)
        .id(launcher_search_scroll_id())
        .width(Length::Fill)
        .height(Length::Fill)
        .on_scroll(|vp| LauncherMessage::SearchScrolled {
            offset_y: vp.absolute_offset().y,
            viewport_h: vp.bounds().height,
        })
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(5).scroller_width(5),
        ))
        .into()
}

// ───────────────────── Custom Animated Widgets ─────────────────────

struct SlideWrap<'a> {
    child: Element<'a, LauncherMessage>,
    dy: f32,
}

impl<'a> Widget<LauncherMessage, iced::Theme, iced::Renderer> for SlideWrap<'a> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.child));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let node = self
            .child
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        Node::with_children(node.size(), vec![node])
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, LauncherMessage>,
        viewport: &Rectangle,
    ) {
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.child.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.child.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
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
        let ch_l = layout.children().next().unwrap();
        renderer.with_transformation(Transformation::translate(0.0, self.dy), |renderer| {
            self.child.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                ch_l,
                cursor,
                viewport,
            );
        });
    }
}

/// Animated 6-column virtualized Browse Grid with standalone gliding highlight behind cells.
struct GridSlotItem<'a> {
    col: f32,
    row: f32,
    scale: f32,
    child: Element<'a, LauncherMessage>,
}

struct AnimatedBrowseGrid<'a> {
    items: Vec<GridSlotItem<'a>>,
    total_height: f32,
    hl_col: f32,
    hl_row: f32,
    hl_visible: bool,
    hl_color: Color,
}

impl<'a> Widget<LauncherMessage, iced::Theme, iced::Renderer> for AnimatedBrowseGrid<'a> {
    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(|i| Tree::new(&i.child)).collect()
    }
    fn diff(&mut self, tree: &mut Tree) {
        let mut els: Vec<&mut Element<'a, LauncherMessage>> =
            self.items.iter_mut().map(|i| &mut i.child).collect();
        tree.diff_children(&mut els);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.total_height))
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let w = limits.resolve(Length::Fill, Length::Fixed(self.total_height), Size::new(620.0, self.total_height)).width;
        let cell_w = (w / GRID_COLS as f32).max(40.0);
        let child_limits = Limits::new(Size::new(cell_w, GRID_CELL_H), Size::new(cell_w, GRID_CELL_H));

        let mut nodes = Vec::with_capacity(self.items.len());
        for (item, ch_tree) in self.items.iter_mut().zip(tree.children.iter_mut()) {
            let mut n = item.child.as_widget_mut().layout(ch_tree, renderer, &child_limits);
            n.move_to_mut(Point::new(item.col * cell_w, item.row * GRID_CELL_H));
            nodes.push(n);
        }
        Node::with_children(Size::new(w, self.total_height), nodes)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, LauncherMessage>,
        viewport: &Rectangle,
    ) {
        for ((item, ch_tree), ch_layout) in self
            .items
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            item.child.as_widget_mut().update(
                ch_tree, event, ch_layout, cursor, renderer, clipboard, shell, viewport,
            );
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
        for ((item, ch_tree), ch_layout) in self
            .items
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            let inter = item
                .child
                .as_widget()
                .mouse_interaction(ch_tree, ch_layout, cursor, viewport, renderer);
            if inter != mouse::Interaction::default() {
                return inter;
            }
        }
        mouse::Interaction::default()
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((item, ch_tree), ch_layout) in self
            .items
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            item.child
                .as_widget_mut()
                .operate(ch_tree, ch_layout, renderer, operation);
        }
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

        let b = layout.bounds();
        let cell_w = (b.width / GRID_COLS as f32).max(40.0);

        // 1. Standalone gliding selection highlight behind all cells
        if self.hl_visible && self.hl_color.a > 0.005 {
            let hl_bounds = Rectangle::new(
                Point::new(b.x + self.hl_col * cell_w + 4.0, b.y + self.hl_row * GRID_CELL_H + 4.0),
                Size::new((cell_w - 8.0).max(8.0), GRID_CELL_H - 8.0),
            );
            renderer.fill_quad(
                Quad {
                    bounds: hl_bounds,
                    border: Border {
                        radius: 14.0.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(self.hl_color),
            );
        }

        // 2. Cells (with optional add/remove scale transform)
        for ((item, ch_tree), ch_layout) in self
            .items
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            let cb = ch_layout.bounds();
            if cb.y + cb.height < viewport.y - 24.0 || cb.y > viewport.y + viewport.height + 24.0 {
                continue;
            }
            if (item.scale - 1.0).abs() > 0.003 {
                let cx = cb.center_x();
                let cy = cb.center_y();
                let tx = Transformation::translate(cx, cy)
                    * Transformation::scale(item.scale.clamp(0.5, 1.2))
                    * Transformation::translate(-cx, -cy);
                renderer.with_transformation(tx, |renderer| {
                    item.child.as_widget().draw(
                        ch_tree, renderer, theme, style, ch_layout, cursor, viewport,
                    );
                });
            } else {
                item.child.as_widget().draw(
                    ch_tree, renderer, theme, style, ch_layout, cursor, viewport,
                );
            }
        }
    }
}

/// Animated vertical row list (used by Browse List and Search Results) with standalone gliding highlight.
struct ListSlotItem<'a> {
    y: f32,
    height: f32,
    dx: f32,
    scale: f32,
    child: Element<'a, LauncherMessage>,
}

struct AnimatedRowList<'a> {
    items: Vec<ListSlotItem<'a>>,
    total_height: f32,
    hl_y: f32,
    hl_h: f32,
    hl_scale: f32,
    hl_visible: bool,
    hl_color: Color,
}

impl<'a> Widget<LauncherMessage, iced::Theme, iced::Renderer> for AnimatedRowList<'a> {
    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(|i| Tree::new(&i.child)).collect()
    }
    fn diff(&mut self, tree: &mut Tree) {
        let mut els: Vec<&mut Element<'a, LauncherMessage>> =
            self.items.iter_mut().map(|i| &mut i.child).collect();
        tree.diff_children(&mut els);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.total_height))
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let w = limits
            .resolve(
                Length::Fill,
                Length::Fixed(self.total_height),
                Size::new(620.0, self.total_height),
            )
            .width;
        let row_w = (w - 8.0).max(80.0);
        let mut nodes = Vec::with_capacity(self.items.len());
        for (item, ch_tree) in self.items.iter_mut().zip(tree.children.iter_mut()) {
            let child_limits = Limits::new(Size::new(row_w, item.height), Size::new(row_w, item.height));
            let mut n = item.child.as_widget_mut().layout(ch_tree, renderer, &child_limits);
            n.move_to_mut(Point::new(0.0, item.y));
            nodes.push(n);
        }
        Node::with_children(Size::new(w, self.total_height), nodes)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, LauncherMessage>,
        viewport: &Rectangle,
    ) {
        for ((item, ch_tree), ch_layout) in self
            .items
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            item.child.as_widget_mut().update(
                ch_tree, event, ch_layout, cursor, renderer, clipboard, shell, viewport,
            );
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
        for ((item, ch_tree), ch_layout) in self
            .items
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            let inter = item
                .child
                .as_widget()
                .mouse_interaction(ch_tree, ch_layout, cursor, viewport, renderer);
            if inter != mouse::Interaction::default() {
                return inter;
            }
        }
        mouse::Interaction::default()
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((item, ch_tree), ch_layout) in self
            .items
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            item.child
                .as_widget_mut()
                .operate(ch_tree, ch_layout, renderer, operation);
        }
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

        let b = layout.bounds();
        let row_w = (b.width - 8.0).max(80.0);

        // 1. Standalone gliding selection highlight behind rows
        if self.hl_visible && self.hl_color.a > 0.005 {
            let hl_bounds = Rectangle::new(
                Point::new(b.x, b.y + self.hl_y),
                Size::new(row_w, self.hl_h),
            );
            let draw_hl = |renderer: &mut iced::Renderer| {
                renderer.fill_quad(
                    Quad {
                        bounds: hl_bounds,
                        border: Border {
                            radius: 14.0.into(),
                            ..Default::default()
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(self.hl_color),
                );
            };
            if (self.hl_scale - 1.0).abs() > 0.003 {
                let cx = hl_bounds.center_x();
                let cy = hl_bounds.center_y();
                let tx = Transformation::translate(cx, cy)
                    * Transformation::scale(self.hl_scale)
                    * Transformation::translate(-cx, -cy);
                renderer.with_transformation(tx, draw_hl);
            } else {
                draw_hl(renderer);
            }
        }

        // 2. Rows (with optional enter/exit dx & scale transform)
        for ((item, ch_tree), ch_layout) in self
            .items
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            let cb = ch_layout.bounds();
            if cb.y + cb.height < viewport.y - 24.0 || cb.y > viewport.y + viewport.height + 24.0 {
                continue;
            }
            if (item.scale - 1.0).abs() > 0.003 || item.dx.abs() > 0.15 {
                let cx = cb.center_x();
                let cy = cb.center_y();
                let tx = Transformation::translate(cx + item.dx, cy)
                    * Transformation::scale(item.scale.clamp(0.75, 1.15))
                    * Transformation::translate(-cx, -cy);
                renderer.with_transformation(tx, |renderer| {
                    item.child.as_widget().draw(
                        ch_tree, renderer, theme, style, ch_layout, cursor, viewport,
                    );
                });
            } else {
                item.child.as_widget().draw(
                    ch_tree, renderer, theme, style, ch_layout, cursor, viewport,
                );
            }
        }
    }
}

/// Tactile Browse Grid app cell matching `v2.1.0` `appCell`:
/// hover lift `1.05`, press squish `0.92` (`SPATIAL_DEFAULT`), `160ms` smooth unselected hover tint.
struct GridCellState {
    hovered: bool,
    pressed: bool,
    hover_t: Spring,
    scale_s: Spring,
    last_frame: Option<Instant>,
}

impl Default for GridCellState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            hover_t: Spring::new_normalized(0.0, EFFECTS_FAST),
            scale_s: Spring::new_normalized(1.0, SPATIAL_DEFAULT),
            last_frame: None,
        }
    }
}

impl GridCellState {
    fn is_moving(&self) -> bool {
        !self.hover_t.is_settled() || !self.scale_s.is_settled()
    }
}

struct LauncherGridCell<'a> {
    child: Element<'a, LauncherMessage>,
    selected: bool,
    hover_bg: Color,
    on_hover: LauncherMessage,
    on_click: LauncherMessage,
    app_id: String,
    pinned: bool,
}

impl<'a> Widget<LauncherMessage, iced::Theme, iced::Renderer> for LauncherGridCell<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<GridCellState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(GridCellState::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.child));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let sz = limits.resolve(Length::Fill, Length::Fill, Size::new(100.0, GRID_CELL_H));
        let inner = Size::new((sz.width - 8.0).max(8.0), (sz.height - 8.0).max(8.0));
        let mut node = self.child.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &Limits::new(inner, inner),
        );
        node.move_to_mut(Point::new(4.0, 4.0));
        Node::with_children(sz, vec![node])
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, LauncherMessage>,
        viewport: &Rectangle,
    ) {
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let st = tree.state.downcast_mut::<GridCellState>();
        let bounds = layout.bounds();
        let over = cursor.is_over(bounds);

        if over != st.hovered {
            st.hovered = over;
            st.hover_t.set_target(if over { 1.0 } else { 0.0 });
            if over {
                st.scale_s.set_target(if st.pressed { 0.92 } else { 1.05 });
                emit_ui_interaction(UiInteractionEvent::Hover);
                shell.publish(self.on_hover.clone());
            } else {
                st.pressed = false;
                st.scale_s.set_target(1.0);
            }
            shell.request_redraw();
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                st.pressed = true;
                st.scale_s.set_target(0.92);
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if st.pressed => {
                st.pressed = false;
                st.scale_s.set_target(if over { 1.05 } else { 1.0 });
                if over {
                    emit_ui_interaction(UiInteractionEvent::TileClick);
                    shell.publish(self.on_click.clone());
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if over => {
                shell.publish(LauncherMessage::AppRightClicked {
                    app_id: self.app_id.clone(),
                    pinned: self.pinned,
                    anchor_x: bounds.center_x(),
                });
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if st.hovered || st.pressed {
                    st.hovered = false;
                    st.pressed = false;
                    st.hover_t.set_target(0.0);
                    st.scale_s.set_target(1.0);
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if st.is_moving() {
                    let dt = match st.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32().min(0.05)
                        }
                        None => 1.0 / 60.0,
                    };
                    st.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let a = st.hover_t.step(dt, ms);
                    let b = st.scale_s.step(dt, ms);
                    if a || b {
                        shell.request_redraw();
                    } else {
                        st.last_frame = None;
                    }
                } else {
                    st.last_frame = None;
                }
            }
            _ => {
                if st.is_moving() {
                    shell.request_redraw();
                }
            }
        }
    }
    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.child.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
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

        let st = tree.state.downcast_ref::<GridCellState>();
        let ch_l = layout.children().next().unwrap();
        let card_bounds = ch_l.bounds();
        let ht = st.hover_t.value().clamp(0.0, 1.0);
        let scale = st.scale_s.value().clamp(0.86, 1.12);

        let draw_inner = |renderer: &mut iced::Renderer| {
            if !self.selected && ht > 0.01 && self.hover_bg.a > 0.005 {
                let bg = with_alpha(self.hover_bg, self.hover_bg.a * ht);
                renderer.fill_quad(
                    Quad {
                        bounds: card_bounds,
                        border: Border {
                            radius: 14.0.into(),
                            ..Default::default()
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(bg),
                );
            }
            self.child.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                ch_l,
                cursor,
                viewport,
            );
        };

        if (scale - 1.0).abs() > 0.002 {
            let cx = card_bounds.center_x();
            let cy = card_bounds.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(scale)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, draw_inner);
        } else {
            draw_inner(renderer);
        }
    }
}

/// Tactile List / Search Row matching `v2.1.0` `bRow` / `sRow`:
/// press squish `0.97` (`SPATIAL_DEFAULT`), `160ms` smooth unselected hover background, right-click menu.
struct RowItemState {
    hovered: bool,
    pressed: bool,
    hover_t: Spring,
    scale_s: Spring,
    last_frame: Option<Instant>,
}

impl Default for RowItemState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            hover_t: Spring::new_normalized(0.0, EFFECTS_FAST),
            scale_s: Spring::new_normalized(1.0, SPATIAL_DEFAULT),
            last_frame: None,
        }
    }
}

impl RowItemState {
    fn is_moving(&self) -> bool {
        !self.hover_t.is_settled() || !self.scale_s.is_settled()
    }
}

struct LauncherListRow<'a> {
    child: Element<'a, LauncherMessage>,
    selected: bool,
    rest_bg: Color,
    hover_bg: Color,
    border_color: Color,
    border_width: f32,
    on_hover: LauncherMessage,
    on_click: LauncherMessage,
    right_click: Option<(String, bool)>,
}

impl<'a> Widget<LauncherMessage, iced::Theme, iced::Renderer> for LauncherListRow<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<RowItemState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(RowItemState::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.child));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let node = self
            .child
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        Node::with_children(node.size(), vec![node])
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, LauncherMessage>,
        viewport: &Rectangle,
    ) {
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let st = tree.state.downcast_mut::<RowItemState>();
        let bounds = layout.bounds();
        let over = cursor.is_over(bounds);

        if over != st.hovered {
            st.hovered = over;
            st.hover_t.set_target(if over { 1.0 } else { 0.0 });
            if over {
                emit_ui_interaction(UiInteractionEvent::Hover);
                shell.publish(self.on_hover.clone());
            } else {
                st.pressed = false;
                st.scale_s.set_target(1.0);
            }
            shell.request_redraw();
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                st.pressed = true;
                st.scale_s.set_target(0.97);
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if st.pressed => {
                st.pressed = false;
                st.scale_s.set_target(1.0);
                if over {
                    emit_ui_interaction(UiInteractionEvent::TileClick);
                    shell.publish(self.on_click.clone());
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if over => {
                if let Some((app_id, pinned)) = &self.right_click {
                    shell.publish(LauncherMessage::AppRightClicked {
                        app_id: app_id.clone(),
                        pinned: *pinned,
                        anchor_x: bounds.center_x(),
                    });
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if st.hovered || st.pressed {
                    st.hovered = false;
                    st.pressed = false;
                    st.hover_t.set_target(0.0);
                    st.scale_s.set_target(1.0);
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if st.is_moving() {
                    let dt = match st.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32().min(0.05)
                        }
                        None => 1.0 / 60.0,
                    };
                    st.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let a = st.hover_t.step(dt, ms);
                    let b = st.scale_s.step(dt, ms);
                    if a || b {
                        shell.request_redraw();
                    } else {
                        st.last_frame = None;
                    }
                } else {
                    st.last_frame = None;
                }
            }
            _ => {
                if st.is_moving() {
                    shell.request_redraw();
                }
            }
        }
    }
    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.child.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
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

        let st = tree.state.downcast_ref::<RowItemState>();
        let bounds = layout.bounds();
        let ch_l = layout.children().next().unwrap();
        let ht = st.hover_t.value().clamp(0.0, 1.0);
        let scale = st.scale_s.value().clamp(0.92, 1.04);

        let draw_inner = |renderer: &mut iced::Renderer| {
            let bg = if self.selected {
                Color::TRANSPARENT
            } else {
                lerp_color(self.rest_bg, self.hover_bg, ht)
            };
            if bg.a > 0.005 || self.border_width > 0.0 {
                renderer.fill_quad(
                    Quad {
                        bounds,
                        border: Border {
                            color: self.border_color,
                            width: self.border_width,
                            radius: 14.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(bg),
                );
            }
            self.child.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                ch_l,
                cursor,
                viewport,
            );
        };

        if (scale - 1.0).abs() > 0.002 {
            let cx = bounds.center_x();
            let cy = bounds.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(scale)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, draw_inner);
        } else {
            draw_inner(renderer);
        }
    }
}

/// Per-digit animated calculator row (`dy: 6 -> 0`, `scale: 0.82 -> 1.0` pop spring).
struct CalcDigitSlot<'a> {
    child: Element<'a, LauncherMessage>,
    dy: f32,
    scale: f32,
}

struct CalcDigitsRow<'a> {
    digits: Vec<CalcDigitSlot<'a>>,
}

impl<'a> Widget<LauncherMessage, iced::Theme, iced::Renderer> for CalcDigitsRow<'a> {
    fn children(&self) -> Vec<Tree> {
        self.digits.iter().map(|d| Tree::new(&d.child)).collect()
    }
    fn diff(&mut self, tree: &mut Tree) {
        let mut els: Vec<&mut Element<'a, LauncherMessage>> =
            self.digits.iter_mut().map(|d| &mut d.child).collect();
        tree.diff_children(&mut els);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let mut x = 0.0_f32;
        let mut max_h = 20.0_f32;
        let ch_limits = Limits::new(Size::ZERO, Size::new(64.0, 32.0));
        let mut nodes = Vec::with_capacity(self.digits.len());
        for (d, ch_tree) in self.digits.iter_mut().zip(tree.children.iter_mut()) {
            let mut n = d.child.as_widget_mut().layout(ch_tree, renderer, &ch_limits);
            let sz = n.size();
            n.move_to_mut(Point::new(x, 0.0));
            x += sz.width;
            max_h = max_h.max(sz.height);
            nodes.push(n);
        }
        let w = limits.resolve(Length::Fill, Length::Shrink, Size::new(x, max_h)).width;
        Node::with_children(Size::new(w, max_h), nodes)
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

        for ((d, ch_tree), ch_layout) in self
            .digits
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            if (d.scale - 1.0).abs() > 0.003 || d.dy.abs() > 0.1 {
                let b = ch_layout.bounds();
                let cx = b.center_x();
                let cy = b.center_y();
                let tx = Transformation::translate(cx, cy + d.dy)
                    * Transformation::scale(d.scale)
                    * Transformation::translate(-cx, -cy);
                renderer.with_transformation(tx, |renderer| {
                    d.child.as_widget().draw(
                        ch_tree, renderer, theme, style, ch_layout, cursor, viewport,
                    );
                });
            } else {
                d.child.as_widget().draw(
                    ch_tree, renderer, theme, style, ch_layout, cursor, viewport,
                );
            }
        }
    }
}

/// Footer hint cross-slide (`160ms OutCubic`, `±6px` vertical slide + opacity fade).
struct FooterHintSlide<'a> {
    browse_text: Element<'a, LauncherMessage>,
    search_text: Element<'a, LauncherMessage>,
    t: f32,
}

impl<'a> Widget<LauncherMessage, iced::Theme, iced::Renderer> for FooterHintSlide<'a> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.browse_text), Tree::new(&self.search_text)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.browse_text, &mut self.search_text]);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(16.0))
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let sz = limits.resolve(Length::Fill, Length::Fixed(16.0), Size::new(300.0, 16.0));
        let ch_lim = Limits::new(Size::ZERO, Size::new(sz.width, 16.0));
        let mut n0 = self
            .browse_text
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &ch_lim);
        n0.move_to_mut(Point::new(0.0, (sz.height - n0.size().height) * 0.5));
        let mut n1 = self
            .search_text
            .as_widget_mut()
            .layout(&mut tree.children[1], renderer, &ch_lim);
        n1.move_to_mut(Point::new(0.0, (sz.height - n1.size().height) * 0.5));
        Node::with_children(sz, vec![n0, n1])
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

        let bounds = layout.bounds();
        let mut ch = layout.children();
        let l0 = ch.next().unwrap();
        let l1 = ch.next().unwrap();
        let clip = bounds.intersection(viewport).unwrap_or(bounds);

        let draw_texts = |renderer: &mut iced::Renderer, clip_vp: &Rectangle| {
            if self.t < 0.99 {
                let dy = -6.0 * self.t;
                renderer.with_transformation(Transformation::translate(0.0, dy), |renderer| {
                    self.browse_text.as_widget().draw(
                        &tree.children[0],
                        renderer,
                        theme,
                        style,
                        l0,
                        cursor,
                        clip_vp,
                    );
                });
            }
            if self.t > 0.01 {
                let dy = 6.0 * (1.0 - self.t);
                renderer.with_transformation(Transformation::translate(0.0, dy), |renderer| {
                    self.search_text.as_widget().draw(
                        &tree.children[1],
                        renderer,
                        theme,
                        style,
                        l1,
                        cursor,
                        clip_vp,
                    );
                });
            }
        };

        if self.t > 0.01 && self.t < 0.99 {
            renderer.with_layer(clip, |renderer| draw_texts(renderer, &clip));
        } else {
            draw_texts(renderer, viewport);
        }
    }
}

/// Exact `v2.1.0` category filter pill (`height: 28`, `radius: 14`, `0.94` press squish, active border).
struct ChipBtnState {
    hovered: bool,
    pressed: bool,
    hover_t: Spring,
    scale_s: Spring,
    last_frame: Option<Instant>,
}

impl Default for ChipBtnState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            hover_t: Spring::new_normalized(0.0, EFFECTS_FAST),
            scale_s: Spring::new_normalized(1.0, SPATIAL_DEFAULT),
            last_frame: None,
        }
    }
}

struct CategoryChipBtn<'a> {
    label: Element<'a, LauncherMessage>,
    bg_rest: Color,
    bg_hover: Color,
    border_color: Color,
    border_width: f32,
    on_press: LauncherMessage,
}

impl<'a> Widget<LauncherMessage, iced::Theme, iced::Renderer> for CategoryChipBtn<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ChipBtnState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(ChipBtnState::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.label)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.label));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Fixed(28.0))
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let mut lbl_n = self.label.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &Limits::new(Size::ZERO, Size::new(limits.max().width, 28.0)),
        );
        let lsz = lbl_n.size();
        let w = lsz.width + 22.0;
        lbl_n.move_to_mut(Point::new(11.0, (28.0 - lsz.height) * 0.5));
        Node::with_children(Size::new(w, 28.0), vec![lbl_n])
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, LauncherMessage>,
        _viewport: &Rectangle,
    ) {
        let st = tree.state.downcast_mut::<ChipBtnState>();
        let over = cursor.is_over(layout.bounds());
        if over != st.hovered {
            st.hovered = over;
            st.hover_t.set_target(if over { 1.0 } else { 0.0 });
            if over {
                emit_ui_interaction(UiInteractionEvent::Hover);
            } else {
                st.pressed = false;
                st.scale_s.set_target(1.0);
            }
            shell.request_redraw();
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                st.pressed = true;
                st.scale_s.set_target(0.94);
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if st.pressed => {
                st.pressed = false;
                st.scale_s.set_target(1.0);
                if over {
                    emit_ui_interaction(UiInteractionEvent::TileClick);
                    shell.publish(self.on_press.clone());
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if st.hovered || st.pressed {
                    st.hovered = false;
                    st.pressed = false;
                    st.hover_t.set_target(0.0);
                    st.scale_s.set_target(1.0);
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if !st.hover_t.is_settled() || !st.scale_s.is_settled() {
                    let dt = match st.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32().min(0.05)
                        }
                        None => 1.0 / 60.0,
                    };
                    st.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let a = st.hover_t.step(dt, ms);
                    let b = st.scale_s.step(dt, ms);
                    if a || b {
                        shell.request_redraw();
                    } else {
                        st.last_frame = None;
                    }
                } else {
                    st.last_frame = None;
                }
            }
            _ => {
                if !st.hover_t.is_settled() || !st.scale_s.is_settled() {
                    shell.request_redraw();
                }
            }
        }
    }
    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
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

        let st = tree.state.downcast_ref::<ChipBtnState>();
        let b = layout.bounds();
        let ht = st.hover_t.value().clamp(0.0, 1.0);
        let scale = st.scale_s.value().clamp(0.90, 1.05);
        let bg = lerp_color(self.bg_rest, self.bg_hover, ht);
        let ch_l = layout.children().next().unwrap();

        let draw_inner = |renderer: &mut iced::Renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: b,
                    border: Border {
                        color: self.border_color,
                        width: self.border_width,
                        radius: 14.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(bg),
            );
            self.label.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                ch_l,
                cursor,
                viewport,
            );
        };

        if (scale - 1.0).abs() > 0.002 {
            let cx = b.center_x();
            let cy = b.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(scale)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, draw_inner);
        } else {
            draw_inner(renderer);
        }
    }
}

/// Exact `v2.1.0` footer quick action button (`24×24`, `popSpring` hover `1.12` / press `0.86`).
struct QuickActState {
    hovered: bool,
    pressed: bool,
    hover_t: Spring,
    scale_s: Spring,
    last_frame: Option<Instant>,
}

impl Default for QuickActState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            hover_t: Spring::new_normalized(0.0, EFFECTS_FAST),
            scale_s: Spring::new_normalized(1.0, POP_SPRING),
            last_frame: None,
        }
    }
}

struct QuickActionCircleBtn<'a> {
    icon: Element<'a, LauncherMessage>,
    hover_bg: Color,
    on_press: LauncherMessage,
}

impl<'a> Widget<LauncherMessage, iced::Theme, iced::Renderer> for QuickActionCircleBtn<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<QuickActState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(QuickActState::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.icon)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.icon));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(24.0), Length::Fixed(24.0))
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, _limits: &Limits) -> Node {
        let mut ic = self.icon.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &Limits::new(Size::ZERO, Size::new(24.0, 24.0)),
        );
        let isz = ic.size();
        ic.move_to_mut(Point::new((24.0 - isz.width) * 0.5, (24.0 - isz.height) * 0.5));
        Node::with_children(Size::new(24.0, 24.0), vec![ic])
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, LauncherMessage>,
        _viewport: &Rectangle,
    ) {
        let st = tree.state.downcast_mut::<QuickActState>();
        let over = cursor.is_over(layout.bounds());
        if over != st.hovered {
            st.hovered = over;
            st.hover_t.set_target(if over { 1.0 } else { 0.0 });
            if over {
                st.scale_s.set_target(if st.pressed { 0.86 } else { 1.12 });
                emit_ui_interaction(UiInteractionEvent::Hover);
            } else {
                st.pressed = false;
                st.scale_s.set_target(1.0);
            }
            shell.request_redraw();
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                st.pressed = true;
                st.scale_s.set_target(0.86);
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if st.pressed => {
                st.pressed = false;
                st.scale_s.set_target(if over { 1.12 } else { 1.0 });
                if over {
                    emit_ui_interaction(UiInteractionEvent::TileClick);
                    shell.publish(self.on_press.clone());
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if st.hovered || st.pressed {
                    st.hovered = false;
                    st.pressed = false;
                    st.hover_t.set_target(0.0);
                    st.scale_s.set_target(1.0);
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if !st.hover_t.is_settled() || !st.scale_s.is_settled() {
                    let dt = match st.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32().min(0.05)
                        }
                        None => 1.0 / 60.0,
                    };
                    st.last_frame = Some(*now);
                    let ms = MotionScale::default();
                    let a = st.hover_t.step(dt, ms);
                    let b = st.scale_s.step(dt, ms);
                    if a || b {
                        shell.request_redraw();
                    } else {
                        st.last_frame = None;
                    }
                } else {
                    st.last_frame = None;
                }
            }
            _ => {
                if !st.hover_t.is_settled() || !st.scale_s.is_settled() {
                    shell.request_redraw();
                }
            }
        }
    }
    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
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

        let st = tree.state.downcast_ref::<QuickActState>();
        let b = layout.bounds();
        let ht = st.hover_t.value().clamp(0.0, 1.0);
        let scale = st.scale_s.value().clamp(0.80, 1.20);
        let ch_l = layout.children().next().unwrap();

        let draw_inner = |renderer: &mut iced::Renderer| {
            if ht > 0.01 && self.hover_bg.a > 0.005 {
                renderer.fill_quad(
                    Quad {
                        bounds: b,
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(with_alpha(self.hover_bg, self.hover_bg.a * ht)),
                );
            }
            self.icon.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                ch_l,
                cursor,
                viewport,
            );
        };

        if (scale - 1.0).abs() > 0.002 {
            let cx = b.center_x();
            let cy = b.center_y();
            let tx = Transformation::translate(cx, cy)
                * Transformation::scale(scale)
                * Transformation::translate(-cx, -cy);
            renderer.with_transformation(tx, draw_inner);
        } else {
            draw_inner(renderer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_scoring_ranks_prefix_above_substring_above_subsequence() {
        let (p, pi) = fuzzy_score("Firefox", "fire");
        let (s, si) = fuzzy_score("Mozilla Firefox", "fire");
        let (q, qi) = fuzzy_score("File Manager", "fm");
        assert!(p > s);
        assert!(s > q);
        assert_eq!(pi, vec![0, 1, 2, 3]);
        assert_eq!(si, vec![8, 9, 10, 11]);
        assert_eq!(qi, vec![0, 5]);
        assert_eq!(fuzzy_score("Firefox", "xyz").0, 0.0);
    }
}
