//! Full multi-monitor Material 3 Expressive `TopBar` matching `v2.1.0` visual design & springs:
//! - Exact v2 pill surface rules (`workspaces` & `media` filled in `"default"` mode;
//!   `clock`, `pss`, `tray`, `keyboard`, `notifications`, `status` transparent until hovered/active)
//! - Exact v2 typography (`cfg.appearance.font_sans` = `Poppins`, `font_mono` = `JetBrainsMono Nerd Font`)
//! - Tight borderless tray icon row (`22x22` circular hover buttons, `icon_size + 11` slot stride)
//! - Spring-animated `27x16` Canvas battery capsule (`fill_frac` + `bolt_t` pop spring + cutout bolt halo)
//! - Spring-morphing workspace pills + gliding `18x18` window focus halo
//! - Media pill with player `AppIcon` -> hover Play/Pause morph, rounded Canvas visualizer & `MarqueeText`

use expd_core::audio::AudioState;
use expd_core::audio_viz::BAND_COUNT;
use expd_core::bluetooth::BluetoothState;
use expd_core::config::{BarConfig, PillOverride, ShellConfig};
use expd_core::desktop::AppCatalog;
use expd_core::mpris::MediaState;
use expd_core::network::NetworkState;
use expd_core::runtime::MemoryStats;
use expd_core::tray::TrayItem;
use expd_core::umbriel::UmbrielState;
use expd_core::upower::BatteryState;
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, SPATIAL_DEFAULT, SPATIAL_FAST, Spring};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::transform::AnchorHover;
use expd_ui::widgets::MarqueeText;
use iced::gradient::Linear;
use iced::widget::canvas::{self, Canvas, Geometry, Path};
use iced::widget::{Space, container, image, mouse_area, row, stack, svg, text};
use iced::{
    Alignment, Background, Border, Color, Element, Event, Length, Point, Rectangle, Renderer,
    Shadow, Size, Theme, Transformation, mouse,
};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum TopBarMessage {
    ToggleShade {
        name: String,
        output_key: Option<u32>,
    },
    CloseOverlays,
    FocusWorkspace { index: i32, output: String },
    PrevWorkspace,
    NextWorkspace,
    ToggleOverview,
    FocusWindow(String),
    ToggleScratchpad(String),
    MediaTogglePlay,
    MediaEnter(f32),
    MediaExit,
    NextKeyboardLayout,
    TrayActivate { service: String, object_path: String },
    TrayMenu {
        service: String,
        menu_path: String,
        anchor_x: f32,
        output_key: Option<u32>,
    },
    PillHover(Option<String>),
    TrayEnter {
        key: String,
        label: String,
        anchor_x: f32,
        output_key: Option<u32>,
    },
    TrayExit(String),
}

/// Per-window spring animation state inside an active workspace pill (glide on reorder,
/// pop-in on open, shrink-out on close — matching `v2.1.0` `TopBarCenterPill.qml`).
#[derive(Debug, Clone)]
pub struct WsWindowAnim {
    pub id: String,
    pub app_id: String,
    pub pid: u32,
    pub x: Spring,
    pub scale: Spring,
    pub opacity: Spring,
    pub exiting: bool,
}

impl WsWindowAnim {
    fn is_animating(&self) -> bool {
        self.exiting
            || !self.x.is_settled()
            || !self.scale.is_settled()
            || !self.opacity.is_settled()
    }
}

/// Recently removed workspace dot kept mounted until its shrink spring reaches `0px`.
#[derive(Debug, Clone)]
pub struct ExitingWsDot {
    pub id: String,
    pub index: i32,
    pub output: String,
    pub w: Spring,
    pub h: Spring,
}

/// Live spring animation state for `TopBar` elements (0% idle CPU when settled).
pub struct TopBarAnimState {
    pub bat_fill: Spring,
    pub bat_bolt: Spring,
    pub media_viz_opacity: Spring,
    /// Per-workspace smooth morph progress (`0.0` dot -> `1.0` active pill).
    ws_morph: HashMap<String, Spring>,
    /// Per-workspace smooth pill width in pixels (`0` -> `6`/`8` dot -> `max(26, content+10)`).
    ws_width: HashMap<String, Spring>,
    /// Per-workspace smooth pill height in pixels (`0` -> `6`/`8` dot -> `22`).
    ws_height: HashMap<String, Spring>,
    /// Last known `(index, output)` per workspace ID so removed workspaces shrink out in-place.
    ws_meta: HashMap<String, (i32, String)>,
    /// Workspaces currently shrinking out after removal.
    ws_exiting: Vec<ExitingWsDot>,
    /// Per-workspace animated window icon slots (reorder glide + open/close pop).
    ws_windows: HashMap<String, Vec<WsWindowAnim>>,
    /// Smooth outer workspace-container edge padding (`2.0` when edge pill active <-> `9.0`).
    ws_pad_left: Spring,
    ws_pad_right: Spring,
    /// Per-scratchpad smooth morph (`0.0` hidden icon <-> `1.0` visible pill) & width in pixels.
    sp_morph: HashMap<String, Spring>,
    sp_width: HashMap<String, Spring>,
    /// Gliding focus halo X position (in window slot units) per active workspace.
    focus_halo_x: HashMap<String, Spring>,
    /// Smooth hover opacity (`0.0..1.0`) per TopBar pill module.
    pill_hover: HashMap<String, Spring>,
    /// Smooth hover opacity (`0.0..1.0`) per tray item key.
    tray_hover: HashMap<String, Spring>,
    pub hovered_pill: Option<String>,
    pub hovered_tray: Option<String>,
}

impl Default for TopBarAnimState {
    fn default() -> Self {
        Self {
            bat_fill: Spring::new_normalized(1.0, SPATIAL_DEFAULT),
            bat_bolt: Spring::new_normalized(0.0, SPATIAL_FAST),
            media_viz_opacity: Spring::new_normalized(0.0, EFFECTS_FAST),
            ws_morph: HashMap::new(),
            ws_width: HashMap::new(),
            ws_height: HashMap::new(),
            ws_meta: HashMap::new(),
            ws_exiting: Vec::new(),
            ws_windows: HashMap::new(),
            ws_pad_left: Spring::new(9.0, SPATIAL_DEFAULT),
            ws_pad_right: Spring::new(9.0, SPATIAL_DEFAULT),
            sp_morph: HashMap::new(),
            sp_width: HashMap::new(),
            focus_halo_x: HashMap::new(),
            pill_hover: HashMap::new(),
            tray_hover: HashMap::new(),
            hovered_pill: None,
            hovered_tray: None,
        }
    }
}

impl TopBarAnimState {
    pub fn set_hovered_pill(&mut self, pill: Option<String>) {
        if let Some(prev) = &self.hovered_pill {
            self.pill_hover
                .entry(prev.clone())
                .or_insert_with(|| Spring::new_normalized(1.0, EFFECTS_FAST))
                .set_target(0.0);
        }
        if let Some(next) = &pill {
            self.pill_hover
                .entry(next.clone())
                .or_insert_with(|| Spring::new_normalized(0.0, EFFECTS_FAST))
                .set_target(1.0);
        }
        self.hovered_pill = pill;
    }

    pub fn set_hovered_tray(&mut self, key: Option<String>) {
        if let Some(prev) = &self.hovered_tray {
            self.tray_hover
                .entry(prev.clone())
                .or_insert_with(|| Spring::new_normalized(1.0, EFFECTS_FAST))
                .set_target(0.0);
        }
        if let Some(next) = &key {
            self.tray_hover
                .entry(next.clone())
                .or_insert_with(|| Spring::new_normalized(0.0, EFFECTS_FAST))
                .set_target(1.0);
        }
        self.hovered_tray = key;
    }

    pub fn pill_hover_t(&self, module_id: &str) -> f32 {
        self.pill_hover
            .get(module_id)
            .map(|s| s.value().clamp(0.0, 1.0))
            .unwrap_or_else(|| {
                if self.hovered_pill.as_deref() == Some(module_id) {
                    1.0
                } else {
                    0.0
                }
            })
    }

    pub fn tray_hover_t(&self, key: &str) -> f32 {
        self.tray_hover
            .get(key)
            .map(|s| s.value().clamp(0.0, 1.0))
            .unwrap_or_else(|| {
                if self.hovered_tray.as_deref() == Some(key) {
                    1.0
                } else {
                    0.0
                }
            })
    }

    pub fn sync_targets(
        &mut self,
        battery: &BatteryState,
        compositor: &UmbrielState,
        media_playing: bool,
        viz_enabled: bool,
        snap_initial: bool,
    ) {
        let target_fill = (battery.percent.min(100) as f32) / 100.0;
        let target_bolt = if battery.charging { 1.0 } else { 0.0 };
        let target_viz = if media_playing && viz_enabled { 1.0 } else { 0.0 };

        if snap_initial {
            self.bat_fill.snap(target_fill);
            self.bat_bolt.snap(target_bolt);
            self.media_viz_opacity.snap(target_viz);
        } else {
            self.bat_fill.set_target(target_fill);
            self.bat_bolt.set_target(target_bolt);
            self.media_viz_opacity.set_target(target_viz);
        }

        // Sync workspace morph, pixel width/height & gliding window focus halo springs.
        let had_any_ws = !self.ws_width.is_empty();
        let mut live_ids = std::collections::HashSet::with_capacity(compositor.workspaces.len());
        for ws in &compositor.workspaces {
            live_ids.insert(ws.id.clone());
            self.ws_exiting.retain(|e| e.id != ws.id);
            self.ws_meta
                .insert(ws.id.clone(), (ws.index, ws.output.clone()));
            let is_active = ws.active || ws.focused;
            let target_t = if is_active { 1.0 } else { 0.0 };
            let wins = compositor.windows_in_workspace(&ws.id);
            let shown_count = wins.len().min(6);
            let dot_sz = if ws.occupied { 8.0 } else { 6.0 };
            let active_w = if shown_count == 0 {
                26.0
            } else {
                let icons_w = (shown_count as f32) * 18.0
                    + ((shown_count.saturating_sub(1)) as f32) * 4.0;
                (icons_w + 10.0).max(26.0)
            };
            let target_w = if is_active { active_w } else { dot_sz };
            let target_h = if is_active { 22.0 } else { dot_sz };

            // Brand-new workspaces appearing dynamically pop in from `0×0`!
            let instant_spawn = snap_initial || !had_any_ws;
            let init_t = if instant_spawn { target_t } else { 0.0 };
            let init_w = if instant_spawn { target_w } else { 0.0 };
            let init_h = if instant_spawn { target_h } else { 0.0 };

            let entry = self
                .ws_morph
                .entry(ws.id.clone())
                .or_insert_with(|| Spring::new_normalized(init_t, SPATIAL_DEFAULT));
            let w_entry = self
                .ws_width
                .entry(ws.id.clone())
                .or_insert_with(|| Spring::new(init_w, SPATIAL_DEFAULT));
            let h_entry = self
                .ws_height
                .entry(ws.id.clone())
                .or_insert_with(|| Spring::new(init_h, SPATIAL_DEFAULT));
            if instant_spawn {
                entry.snap(target_t);
                w_entry.snap(target_w);
                h_entry.snap(target_h);
            } else {
                entry.set_target(target_t);
                w_entry.set_target(target_w);
                h_entry.set_target(target_h);
            }

            if is_active {
                if let Some(fidx) = wins.iter().position(|w| w.focused) {
                    let fx = fidx as f32 * 22.0; // 18px chip + 4px spacing
                    let halo = self
                        .focus_halo_x
                        .entry(ws.id.clone())
                        .or_insert_with(|| Spring::new(fx, SPATIAL_FAST));
                    if snap_initial {
                        halo.snap(fx);
                    } else {
                        halo.set_target(fx);
                    }
                }
            }

            // Sync per-window reorder glide + open/close pop springs.
            let was_tracked = self.ws_windows.contains_key(&ws.id);
            let slot_list = self.ws_windows.entry(ws.id.clone()).or_default();
            let shown: Vec<_> = wins.iter().take(6).collect();
            let live_win_ids: std::collections::HashSet<&str> =
                shown.iter().map(|w| w.id.as_str()).collect();

            if snap_initial || !is_active {
                slot_list.retain(|s| live_win_ids.contains(s.id.as_str()));
            } else {
                for slot in slot_list.iter_mut() {
                    if !live_win_ids.contains(slot.id.as_str()) && !slot.exiting {
                        slot.exiting = true;
                        slot.scale.set_target(0.35);
                        slot.opacity.set_target(0.0);
                    }
                }
            }

            for (idx, w) in shown.iter().enumerate() {
                let target_x = idx as f32 * 22.0;
                if let Some(existing) = slot_list.iter_mut().find(|s| s.id == w.id) {
                    existing.app_id = w.app_id.clone();
                    existing.pid = w.pid;
                    existing.exiting = false;
                    if snap_initial || !is_active {
                        existing.x.snap(target_x);
                        existing.scale.snap(1.0);
                        existing.opacity.snap(1.0);
                    } else {
                        existing.x.set_target(target_x);
                        existing.scale.set_target(1.0);
                        existing.opacity.set_target(1.0);
                    }
                } else {
                    let instant = snap_initial || !was_tracked || !is_active;
                    let mut sc =
                        Spring::new_normalized(if instant { 1.0 } else { 0.4 }, SPATIAL_DEFAULT);
                    let mut op =
                        Spring::new_normalized(if instant { 1.0 } else { 0.0 }, EFFECTS_FAST);
                    if !instant {
                        sc.set_target(1.0);
                        op.set_target(1.0);
                    }
                    slot_list.push(WsWindowAnim {
                        id: w.id.clone(),
                        app_id: w.app_id.clone(),
                        pid: w.pid,
                        x: Spring::new(target_x, SPATIAL_DEFAULT),
                        scale: sc,
                        opacity: op,
                        exiting: false,
                    });
                }
            }
        }
        if !snap_initial {
            for (old_id, (idx, out)) in &self.ws_meta {
                if !live_ids.contains(old_id)
                    && !self.ws_exiting.iter().any(|e| &e.id == old_id)
                {
                    let cur_w = self
                        .ws_width
                        .get(old_id)
                        .map(|s| s.value())
                        .unwrap_or(6.0);
                    let cur_h = self
                        .ws_height
                        .get(old_id)
                        .map(|s| s.value())
                        .unwrap_or(6.0);
                    if cur_w > 0.5 || cur_h > 0.5 {
                        let mut sw = Spring::new(cur_w, SPATIAL_DEFAULT);
                        let mut sh = Spring::new(cur_h, SPATIAL_DEFAULT);
                        sw.set_target(0.0);
                        sh.set_target(0.0);
                        self.ws_exiting.push(ExitingWsDot {
                            id: old_id.clone(),
                            index: *idx,
                            output: out.clone(),
                            w: sw,
                            h: sh,
                        });
                    }
                }
            }
        } else {
            self.ws_exiting.clear();
        }
        self.ws_morph.retain(|k, _| live_ids.contains(k));
        self.ws_width.retain(|k, _| live_ids.contains(k));
        self.ws_height.retain(|k, _| live_ids.contains(k));
        self.ws_meta.retain(|k, _| live_ids.contains(k));
        self.ws_windows.retain(|k, _| live_ids.contains(k));
        self.focus_halo_x.retain(|k, _| live_ids.contains(k));

        // Sync scratchpad pill morph & pixel-width springs (exact v2.1.0 TopBarCenterPill parity).
        let pads = compositor.scratchpads();
        let mut live_pads = std::collections::HashSet::with_capacity(pads.len());
        for sp in &pads {
            live_pads.insert(sp.name.clone());
            let target_t = if sp.visible { 1.0 } else { 0.0 };
            let expanded_w = scratchpad_expanded_width(&sp.name);
            let target_w = if sp.visible { expanded_w } else { 22.0 };
            let init_t = if snap_initial { target_t } else { 0.0 };
            let init_w = if snap_initial { target_w } else { 22.0 };

            let m_entry = self
                .sp_morph
                .entry(sp.name.clone())
                .or_insert_with(|| Spring::new_normalized(init_t, EFFECTS_FAST));
            let w_entry = self
                .sp_width
                .entry(sp.name.clone())
                .or_insert_with(|| Spring::new(init_w, SPATIAL_DEFAULT));
            if snap_initial {
                m_entry.snap(target_t);
                w_entry.snap(target_w);
            } else {
                m_entry.set_target(target_t);
                w_entry.set_target(target_w);
            }
        }
        self.sp_morph.retain(|k, _| live_pads.contains(k));
        self.sp_width.retain(|k, _| live_pads.contains(k));

        // Sync workspace container left/right edge padding springs (`2px` vs `9px`).
        let mut sorted_ws: Vec<_> = compositor.workspaces.iter().collect();
        sorted_ws.sort_by_key(|w| w.index);
        let first_active = sorted_ws.first().is_some_and(|w| w.active || w.focused);
        let last_edge_active = pads
            .last()
            .map(|s| s.visible)
            .unwrap_or_else(|| sorted_ws.last().is_some_and(|w| w.active || w.focused));
        let target_pl = if first_active { 2.0 } else { 9.0 };
        let target_pr = if last_edge_active { 2.0 } else { 9.0 };
        if snap_initial {
            self.ws_pad_left.snap(target_pl);
            self.ws_pad_right.snap(target_pr);
        } else {
            self.ws_pad_left.set_target(target_pl);
            self.ws_pad_right.set_target(target_pr);
        }
    }

    pub fn is_animating(&self) -> bool {
        !self.bat_fill.is_settled()
            || !self.bat_bolt.is_settled()
            || !self.media_viz_opacity.is_settled()
            || !self.ws_pad_left.is_settled()
            || !self.ws_pad_right.is_settled()
            || self.ws_morph.values().any(|s| !s.is_settled())
            || self.ws_width.values().any(|s| !s.is_settled())
            || self.ws_height.values().any(|s| !s.is_settled())
            || !self.ws_exiting.is_empty()
            || self
                .ws_windows
                .values()
                .any(|list| list.iter().any(WsWindowAnim::is_animating))
            || self.sp_morph.values().any(|s| !s.is_settled())
            || self.sp_width.values().any(|s| !s.is_settled())
            || self.focus_halo_x.values().any(|s| !s.is_settled())
            || self.pill_hover.values().any(|s| !s.is_settled())
            || self.tray_hover.values().any(|s| !s.is_settled())
    }

    pub fn tick(&mut self, dt: f32, scale: MotionScale) {
        self.bat_fill.step(dt, scale);
        self.bat_bolt.step(dt, scale);
        self.media_viz_opacity.step(dt, scale);
        self.ws_pad_left.step(dt, scale);
        self.ws_pad_right.step(dt, scale);
        for s in self.ws_morph.values_mut() {
            s.step(dt, scale);
        }
        for s in self.ws_width.values_mut() {
            s.step(dt, scale);
        }
        for s in self.ws_height.values_mut() {
            s.step(dt, scale);
        }
        for ex in &mut self.ws_exiting {
            ex.w.step(dt, scale);
            ex.h.step(dt, scale);
        }
        self.ws_exiting
            .retain(|ex| ex.w.value() > 0.35 || ex.h.value() > 0.35);
        for s in self.sp_morph.values_mut() {
            s.step(dt, scale);
        }
        for s in self.sp_width.values_mut() {
            s.step(dt, scale);
        }
        for s in self.focus_halo_x.values_mut() {
            s.step(dt, scale);
        }
        for list in self.ws_windows.values_mut() {
            for slot in list.iter_mut() {
                slot.x.step(dt, scale);
                slot.scale.step(dt, scale);
                slot.opacity.step(dt, scale);
            }
            list.retain(|s| {
                !s.exiting
                    || (s.opacity.value() > 0.02
                        && !(s.opacity.is_settled() && s.scale.is_settled()))
            });
        }
        for s in self.pill_hover.values_mut() {
            s.step(dt, scale);
        }
        for s in self.tray_hover.values_mut() {
            s.step(dt, scale);
        }
        self.pill_hover.retain(|k, s| {
            !s.is_settled() || s.value() > 0.01 || self.hovered_pill.as_deref() == Some(k)
        });
        self.tray_hover.retain(|k, s| {
            !s.is_settled() || s.value() > 0.01 || self.hovered_tray.as_deref() == Some(k)
        });
    }

    pub fn ws_t(&self, ws_id: &str, active: bool) -> f32 {
        self.ws_morph
            .get(ws_id)
            .map(|s| s.value().clamp(0.0, 1.0))
            .unwrap_or(if active { 1.0 } else { 0.0 })
    }

    pub fn ws_size(&self, ws_id: &str, fallback_w: f32, fallback_h: f32) -> (f32, f32) {
        let w = self
            .ws_width
            .get(ws_id)
            .map(|s| s.value().max(0.0))
            .unwrap_or(fallback_w);
        let h = self
            .ws_height
            .get(ws_id)
            .map(|s| s.value().max(0.0))
            .unwrap_or(fallback_h);
        (w, h)
    }

    pub fn ws_exiting_for_output<'a>(
        &'a self,
        output_name: &'a str,
    ) -> impl Iterator<Item = &'a ExitingWsDot> + 'a {
        self.ws_exiting
            .iter()
            .filter(move |e| output_name.is_empty() || e.output.is_empty() || e.output == output_name)
    }

    pub fn sp_anim(&self, name: &str, visible: bool) -> (f32, f32) {
        let t = self
            .sp_morph
            .get(name)
            .map(|s| s.value().clamp(0.0, 1.0))
            .unwrap_or(if visible { 1.0 } else { 0.0 });
        let fallback_w = if visible {
            scratchpad_expanded_width(name)
        } else {
            22.0
        };
        let w = self
            .sp_width
            .get(name)
            .map(|s| s.value().max(22.0))
            .unwrap_or(fallback_w);
        (t, w)
    }

    pub fn ws_edge_pads(&self) -> (f32, f32) {
        (
            self.ws_pad_left.value().clamp(1.0, 12.0),
            self.ws_pad_right.value().clamp(1.0, 12.0),
        )
    }

    pub fn ws_windows(&self, ws_id: &str) -> &[WsWindowAnim] {
        self.ws_windows
            .get(ws_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn halo_x(&self, ws_id: &str, fallback_idx: usize) -> f32 {
        self.focus_halo_x
            .get(ws_id)
            .map(|s| s.value())
            .unwrap_or(fallback_idx as f32 * 22.0)
    }
}

fn capitalize_name(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn scratchpad_expanded_width(name: &str) -> f32 {
    if name.is_empty() {
        return 22.0;
    }
    // 14px icon + 5px gap + ~6.6px per char (11px DemiBold Poppins) + 14px horizontal padding
    let text_w = (name.chars().count() as f32) * 6.8 + 4.0;
    (14.0 + 5.0 + text_w + 14.0).clamp(48.0, 140.0)
}

pub struct TopBarContext<'a> {
    pub output_key: Option<u32>,
    pub output_name: &'a str,
    pub cfg: &'a ShellConfig,
    pub theme: &'a ExpdTheme,
    pub compositor: &'a UmbrielState,
    pub audio: &'a AudioState,
    pub spectrum: &'a [f32; BAND_COUNT],
    pub media: &'a MediaState,
    pub network: &'a NetworkState,
    pub bluetooth: &'a BluetoothState,
    pub battery: &'a BatteryState,
    pub tray: &'a [TrayItem],
    pub notif_count: usize,
    pub dnd: bool,
    pub memory: MemoryStats,
    pub apps: &'a AppCatalog,
    pub icon_cache: &'a RefCell<AppIconCache>,
    pub active_shade: Option<&'a str>,
    pub media_hovered: bool,
    pub anim: &'a TopBarAnimState,
    pub now_local: chrono::DateTime<chrono::Local>,
    pub is_bottom_bar: bool,
}

struct PillStyle {
    bg: Color,
    fg: Color,
    border: Color,
    border_width: f32,
    radius: f32,
    is_surface_none: bool,
}

/// Exact port of `TopBar.qml`'s `pillSurface` / `pillBgColor` / `pillBorderWidth` / `pillFgColor`.
fn resolve_pill_style(
    module_id: &str,
    default_mode: &str, // "filled" for workspaces/media; "none" for clock/pss/tray/kb/notif/status
    active_override: bool,
    hover_t: f32,
    bar: &BarConfig,
    theme: &ExpdTheme,
) -> PillStyle {
    let c = theme.colors;
    let ov: Option<&PillOverride> = bar.pill_overrides.get(module_id);
    let surface_mode = ov
        .map(|o| o.surface.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| match bar.pill_surface_mode.as_str() {
            "filled" => "filled",
            "border" => "border",
            _ => default_mode,
        });

    let radius = if bar.pill_radius < 0 {
        theme.radii.full
    } else {
        (bar.pill_radius as f32).clamp(0.0, 24.0)
    };
    let bw = if surface_mode == "none" {
        0.0
    } else {
        ov.filter(|o| o.border_width >= 0)
            .map(|o| o.border_width.min(6) as f32)
            .unwrap_or(bar.pill_border_width.min(6) as f32)
    };
    let pill_alpha = (bar.pill_opacity as f32).clamp(0.15, 1.0);
    let ht = hover_t.clamp(0.0, 1.0);

    if active_override {
        return PillStyle {
            bg: c.primary,
            fg: c.on_primary,
            border: Color::TRANSPARENT,
            border_width: 0.0,
            radius,
            is_surface_none: false,
        };
    }

    let tone_str = ov.map(|o| o.bg_tone.as_str()).unwrap_or("");
    let tone_bg = match tone_str {
        "surface" => Some((c.surface_container, c.on_surface)),
        "primary" => Some((c.primary, c.on_primary)),
        "primaryContainer" => Some((c.primary_container, c.on_primary_container)),
        "secondary" => Some((c.secondary, c.surface)),
        "secondaryContainer" => Some((c.secondary_container, c.on_secondary_container)),
        "tertiary" => Some((c.tertiary, c.surface)),
        _ => None,
    };

    let (bg, fg, border) = match surface_mode {
        "none" => {
            let hover_bg = if ht > 0.005 {
                with_alpha(c.surface_container_high, 0.75 * ht)
            } else {
                Color::TRANSPARENT
            };
            (hover_bg, c.on_surface, Color::TRANSPARENT)
        }
        "border" => {
            let bcol = tone_bg
                .map(|(col, _)| with_alpha(col, 0.75))
                .unwrap_or_else(|| c.glass_border());
            let hover_bg = if ht > 0.005 {
                with_alpha(c.surface_container_high, 0.55 * ht)
            } else {
                Color::TRANSPARENT
            };
            (hover_bg, c.on_surface, bcol)
        }
        _ => {
            // "filled"
            let (base_bg, fg) = tone_bg.unwrap_or((c.surface_container, c.on_surface));
            let base_alpha = if tone_bg.is_some() {
                pill_alpha
            } else {
                (if c.dark_mode { 0.62 } else { 0.74 }) * pill_alpha
            };
            let rest_col = with_alpha(base_bg, base_alpha);
            let hover_col = with_alpha(c.surface_container_high, (base_alpha + 0.14).min(1.0));
            let bg = if ht > 0.005 {
                expd_ui::theme::lerp_color(rest_col, hover_col, ht)
            } else {
                rest_col
            };
            (bg, fg, c.glass_border())
        }
    };

    PillStyle {
        bg,
        fg,
        border,
        border_width: bw,
        radius,
        is_surface_none: surface_mode == "none",
    }
}

fn bar_pill<'a>(
    content: impl Into<Element<'a, TopBarMessage>>,
    style: PillStyle,
    height: f32,
    pad_x: f32,
) -> container::Container<'a, TopBarMessage> {
    container(content)
        .height(Length::Fixed(height))
        .padding([0.0, pad_x])
        .center_y(Length::Fixed(height))
        .style(move |_| container::Style {
            background: Some(Background::Color(style.bg)),
            border: Border {
                color: style.border,
                width: style.border_width,
                radius: style.radius.into(),
            },
            ..Default::default()
        })
}

pub fn view<'a>(ctx: &TopBarContext<'a>) -> Element<'a, TopBarMessage> {
    let bar = &ctx.cfg.bar;
    let spacing = bar.section_spacing.min(32) as f32;
    let edge = bar.edge_margin.min(48) as f32;

    let build_section = |ids: &[String]| -> Element<'a, TopBarMessage> {
        let mut r = row![].spacing(spacing).align_y(Alignment::Center);
        for id in ids {
            if let Some(el) = render_module(id, ctx) {
                r = r.push(el);
            }
        }
        r.into()
    };

    let left = build_section(&bar.top_bar_left);
    let center = build_section(&bar.top_bar_center);
    let right = build_section(&bar.top_bar_right);

    let bar_row = stack![
        row![left, Space::new().width(Length::Fill), right]
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([0.0, edge]),
        container(center)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    let c = ctx.theme.colors;
    let bg_op = (bar.bg_opacity as f32).clamp(0.0, 1.0);
    let is_bottom = ctx.is_bottom_bar;
    let floating_r = if bar.pill_radius < 0 {
        ctx.theme.radii.full
    } else {
        (bar.pill_radius as f32).clamp(0.0, 24.0)
    };

    let styled_bar: Element<'a, TopBarMessage> = match bar.bg_style.as_str() {
        "transparent" => container(bar_row)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill)
            .into(),
        "solid" => container(bar_row)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(c.surface, bg_op))),
                ..Default::default()
            })
            .into(),
        "floating" => container(
            container(bar_row)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_y(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(with_alpha(c.surface_container_low, bg_op))),
                    border: Border {
                        color: c.glass_border(),
                        width: 1.0,
                        radius: floating_r.into(),
                    },
                    ..Default::default()
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(iced::Padding {
            top: if is_bottom { 2.0 } else { 6.0 },
            bottom: if is_bottom { 6.0 } else { 2.0 },
            left: edge,
            right: edge,
        })
        .into(),
        _ => {
            // Exact v2 3-stop gradient scrim (flipped cleanly if bottom bar).
            let angle = if is_bottom { 0.0 } else { std::f32::consts::PI };
            let grad = Linear::new(angle)
                .add_stop(0.0, with_alpha(c.surface, bg_op))
                .add_stop(0.62, with_alpha(c.surface, bg_op * 0.54))
                .add_stop(1.0, Color::TRANSPARENT);
            container(bar_row)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_y(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Gradient(iced::Gradient::Linear(grad))),
                    ..Default::default()
                })
                .into()
        }
    };

    mouse_area(styled_bar)
        .on_press(TopBarMessage::CloseOverlays)
        .into()
}

fn render_module<'a>(id: &str, ctx: &TopBarContext<'a>) -> Option<Element<'a, TopBarMessage>> {
    match id {
        "clock" => Some(render_clock(ctx)),
        "pss" => render_pss(ctx),
        "workspaces" => Some(render_workspaces(ctx)),
        "media" => render_media(ctx),
        "tray" => render_tray(ctx),
        "keyboard" => render_keyboard(ctx),
        "notifications" => render_notifications(ctx),
        "status" => Some(render_status(ctx)),
        _ => None,
    }
}

fn render_clock<'a>(ctx: &TopBarContext<'a>) -> Element<'a, TopBarMessage> {
    let bar = &ctx.cfg.bar;
    let now = ctx.now_local;
    let use_24h = ctx.cfg.appearance.use_24h_clock;
    let active = ctx.active_shade == Some("calendar");
    let hover_t = ctx.anim.pill_hover_t("clock");
    let st = resolve_pill_style("clock", "none", active, hover_t, bar, ctx.theme);
    let fg = st.fg;
    let date_fg = if active {
        fg
    } else {
        with_alpha(ctx.theme.colors.on_surface_variant, 0.90)
    };

    let content: Element<'a, TopBarMessage> =
        if bar.clock_date_format == "custom" && !bar.clock_strftime.trim().is_empty() {
            text(now.format(bar.clock_strftime.trim()).to_string())
                .size(12.0)
                .font(ctx.theme.font_sans_bold)
                .color(fg)
                .into()
        } else {
            let time_fmt = match (use_24h, bar.clock_show_seconds) {
                (true, true) => "%H:%M:%S",
                (true, false) => "%H:%M",
                (false, true) => "%-I:%M:%S %p",
                (false, false) => "%-I:%M %p",
            };
            let time_str = now.format(time_fmt).to_string();
            let mut r = row![
                text(time_str)
                    .size(12.0)
                    .font(ctx.theme.font_sans_bold)
                    .color(fg)
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            if bar.clock_show_date {
                let date_fmt = match bar.clock_date_format.as_str() {
                    "numeric" => "%m/%d",
                    "iso" => "%Y-%m-%d",
                    "weekday" => "%A",
                    _ => "%a, %b %-d",
                };
                r = r.push(
                    text(now.format(date_fmt).to_string())
                        .size(12.0)
                        .font(ctx.theme.font_sans_medium)
                        .color(date_fg),
                );
            }
            r.into()
        };

    mouse_area(bar_pill(content, st, 26.0, 9.0))
        .on_press(TopBarMessage::ToggleShade {
            name: "calendar".into(),
            output_key: ctx.output_key,
        })
        .on_enter(TopBarMessage::PillHover(Some("clock".into())))
        .on_exit(TopBarMessage::PillHover(None))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

fn render_pss<'a>(ctx: &TopBarContext<'a>) -> Option<Element<'a, TopBarMessage>> {
    if ctx.memory.pss_mib <= 0.05 {
        return None;
    }
    let st = resolve_pill_style("pss", "none", false, 0.0, &ctx.cfg.bar, ctx.theme);
    let fg = with_alpha(ctx.theme.colors.on_surface_variant, 0.82);
    let pad = if st.is_surface_none { 4.0 } else { 8.0 };
    Some(
        bar_pill(
            text(format!("PSS {:.1} MiB", ctx.memory.pss_mib))
                .size(10.0)
                .font(ctx.theme.font_mono)
                .color(fg),
            st,
            24.0,
            pad,
        )
        .into(),
    )
}

struct WsIconSlot<'a> {
    win_id: String,
    x: f32,
    scale: f32,
    exiting: bool,
    child: Element<'a, TopBarMessage>,
}

/// Custom animated row for active-workspace window icons:
/// - Glides icons smoothly horizontally via per-window `x` springs on reorder/open/close
/// - Pops new windows in (`scale 0.4 -> 1.0`) and shrinks closed windows out (`1.0 -> 0.35`)
/// - Renders the gliding `18×18` focus halo behind the focused icon
struct AnimatedWsWindowRow<'a> {
    width: f32,
    halo: Option<(f32, Color)>,
    slots: Vec<WsIconSlot<'a>>,
}

impl<'a> iced::advanced::Widget<TopBarMessage, Theme, Renderer> for AnimatedWsWindowRow<'a> {
    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        self.slots
            .iter()
            .map(|s| iced::advanced::widget::Tree::new(&s.child))
            .collect()
    }

    fn diff(&mut self, tree: &mut iced::advanced::widget::Tree) {
        if tree.children.len() != self.slots.len() {
            tree.children = self.children();
            return;
        }
        for (i, s) in self.slots.iter_mut().enumerate() {
            tree.children[i].diff(&mut s.child);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width), Length::Fixed(22.0))
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &Renderer,
        _limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        let ic_lim = iced::advanced::layout::Limits::new(Size::ZERO, Size::new(14.0, 14.0));
        let mut nodes = Vec::with_capacity(self.slots.len());
        for (i, s) in self.slots.iter_mut().enumerate() {
            let mut n = s
                .child
                .as_widget_mut()
                .layout(&mut tree.children[i], renderer, &ic_lim);
            let sz = n.size();
            n.move_to_mut(Point::new(
                s.x + (18.0 - sz.width) * 0.5,
                (22.0 - sz.height) * 0.5,
            ));
            nodes.push(n);
        }
        iced::advanced::layout::Node::with_children(Size::new(self.width, 22.0), nodes)
    }

    fn update(
        &mut self,
        _tree: &mut iced::advanced::widget::Tree,
        event: &Event,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, TopBarMessage>,
        _viewport: &Rectangle,
    ) {
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event
            && let Some(pos) = cursor.position()
        {
            let b = layout.bounds();
            for s in &self.slots {
                if s.exiting {
                    continue;
                }
                let r = Rectangle {
                    x: b.x + s.x,
                    y: b.y + 2.0,
                    width: 18.0,
                    height: 18.0,
                };
                if r.contains(pos) {
                    shell.publish(TopBarMessage::FocusWindow(s.win_id.clone()));
                    shell.capture_event();
                    return;
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if let Some(pos) = cursor.position() {
            let b = layout.bounds();
            for s in &self.slots {
                if s.exiting {
                    continue;
                }
                let r = Rectangle {
                    x: b.x + s.x,
                    y: b.y + 2.0,
                    width: 18.0,
                    height: 18.0,
                };
                if r.contains(pos) {
                    return mouse::Interaction::Pointer;
                }
            }
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let b = layout.bounds();

        // 1. Gliding circular 18x18 focus halo behind the focused app icon
        if let Some((hx, col)) = self.halo
            && col.a > 0.005
        {
            renderer.fill_quad(
                iced::advanced::renderer::Quad {
                    bounds: Rectangle {
                        x: b.x + hx,
                        y: b.y + 2.0,
                        width: 18.0,
                        height: 18.0,
                    },
                    border: Border {
                        radius: 9.0.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(col),
            );
        }

        // 2. Animated window icons (scaled around each icon's center!)
        for (i, (slot, child_layout)) in self.slots.iter().zip(layout.children()).enumerate() {
            let sc = slot.scale.clamp(0.0, 1.25);
            if sc <= 0.02 {
                continue;
            }
            if (sc - 1.0).abs() > 0.003 {
                let cx = b.x + slot.x + 9.0;
                let cy = b.y + 11.0;
                let tx = Transformation::translate(cx, cy)
                    * Transformation::scale(sc)
                    * Transformation::translate(-cx, -cy);
                renderer.with_transformation(tx, |renderer| {
                    slot.child.as_widget().draw(
                        &tree.children[i],
                        renderer,
                        theme,
                        style,
                        child_layout,
                        cursor,
                        viewport,
                    );
                });
            } else {
                slot.child.as_widget().draw(
                    &tree.children[i],
                    renderer,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    viewport,
                );
            }
        }
    }
}

fn render_workspaces<'a>(ctx: &TopBarContext<'a>) -> Element<'a, TopBarMessage> {
    let bar = &ctx.cfg.bar;
    let c = ctx.theme.colors;
    let st = resolve_pill_style("workspaces", "filled", false, 0.0, bar, ctx.theme);

    let mut ws_list: Vec<&expd_core::umbriel::Workspace> = ctx
        .compositor
        .workspaces
        .iter()
        .filter(|w| ctx.output_name.is_empty() || w.output.is_empty() || w.output == ctx.output_name)
        .filter(|w| !bar.ws_hide_empty || w.occupied || w.active || w.focused)
        .collect();
    ws_list.sort_by_key(|w| w.index);

    let pads = if bar.ws_show_scratchpads {
        ctx.compositor.scratchpads()
    } else {
        Vec::new()
    };
    let (pad_left, pad_right) = ctx.anim.ws_edge_pads();

    let mut items = row![].spacing(0).align_y(Alignment::Center);

    if ws_list.is_empty() {
        items = items.push(
            container(Space::new().width(18.0).height(8.0)).style(move |_| container::Style {
                background: Some(Background::Color(c.primary)),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    } else {
        enum WsSlotEntry<'b> {
            Live(&'b expd_core::umbriel::Workspace),
            Exiting(&'b ExitingWsDot),
        }
        let mut ordered: Vec<(i32, u8, WsSlotEntry<'_>)> = ws_list
            .into_iter()
            .map(|w| (w.index, 0, WsSlotEntry::Live(w)))
            .collect();
        for ex in ctx.anim.ws_exiting_for_output(ctx.output_name) {
            let ew = ex.w.value().max(0.0);
            let eh = ex.h.value().max(0.0);
            if ew > 0.35 || eh > 0.35 {
                ordered.push((ex.index, 1, WsSlotEntry::Exiting(ex)));
            }
        }
        ordered.sort_by_key(|(idx, kind, _)| (*idx, *kind));

        for (ws_pos, (_, _, entry)) in ordered.into_iter().enumerate() {
            let ws = match entry {
                WsSlotEntry::Live(w) => w,
                WsSlotEntry::Exiting(ex) => {
                    let ew = ex.w.value().max(0.0);
                    let eh = ex.h.value().max(0.0);
                    let op = (eh / 6.0).clamp(0.0, 1.0);
                    if ws_pos > 0 {
                        let gap = 6.0 * (ew / 6.0).clamp(0.0, 1.0);
                        if gap > 0.05 {
                            items = items.push(Space::new().width(Length::Fixed(gap)));
                        }
                    }
                    let dot_col = with_alpha(c.on_surface_variant, 0.35 * op);
                    items = items.push(
                        container(
                            container(Space::new())
                                .width(Length::Fixed(ew))
                                .height(Length::Fixed(eh))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(dot_col)),
                                    border: Border {
                                        radius: 999.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }),
                        )
                        .height(Length::Fixed(26.0))
                        .center_y(Length::Fixed(26.0)),
                    );
                    continue;
                }
            };
            let is_active = ws.active || ws.focused;
            let ws_index = ws.index;
            let ws_output = ws.output.clone();
            let t = ctx.anim.ws_t(&ws.id, is_active);
            let dot_sz = if ws.occupied { 8.0 } else { 6.0 };
            let wins = ctx.compositor.windows_in_workspace(&ws.id);
            let shown_wins: Vec<_> = wins.into_iter().take(6).collect();
            let active_w = if shown_wins.is_empty() {
                26.0
            } else {
                let icons_w = (shown_wins.len() as f32) * 18.0
                    + ((shown_wins.len().saturating_sub(1)) as f32) * 4.0;
                (icons_w + 10.0).max(26.0)
            };
            let (pill_w, pill_h) = ctx.anim.ws_size(
                &ws.id,
                if is_active { active_w } else { dot_sz },
                if is_active { 22.0 } else { dot_sz },
            );

            let inactive_col = if ws.urgent {
                c.error
            } else if ws.occupied {
                with_alpha(c.on_surface, 0.72)
            } else {
                with_alpha(c.on_surface_variant, 0.35)
            };
            let spawn_op = (pill_h / dot_sz.max(1.0)).clamp(0.0, 1.0);
            let pill_bg = with_alpha(
                expd_ui::theme::lerp_color(inactive_col, c.primary_container, t),
                expd_ui::theme::lerp_color(inactive_col, c.primary_container, t).a * spawn_op,
            );

            let anim_slots = ctx.anim.ws_windows(&ws.id);
            let inner: Element<'a, TopBarMessage> = if t <= 0.12 && !is_active {
                Space::new().width(Length::Fill).height(Length::Fill).into()
            } else if shown_wins.is_empty() && anim_slots.is_empty() {
                let lbl = if ws.name.is_empty() {
                    ws.index.to_string()
                } else {
                    ws.name.clone()
                };
                container(
                    text(lbl)
                        .size(11.0)
                        .font(ctx.theme.font_sans_semibold)
                        .color(with_alpha(c.on_primary_container, t)),
                )
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
            } else {
                let focused_idx = shown_wins.iter().position(|w| w.focused);
                let container_scale = 0.45 + 0.55 * t;

                let mut slots: Vec<WsIconSlot<'a>> = Vec::with_capacity(anim_slots.len());
                if !anim_slots.is_empty() {
                    for s in anim_slots {
                        let op = (s.opacity.value().clamp(0.0, 1.0) * t).clamp(0.0, 1.0);
                        let icon_key = ctx
                            .apps
                            .icon_for_window(&s.app_id, s.pid)
                            .unwrap_or_else(|| s.app_id.clone());
                        let fallback = ctx.apps.display_name_for_app_id(&s.app_id);
                        let faded_theme = ctx.theme.with_opacity(op);
                        let icon_el = render_small_app_icon(
                            &icon_key,
                            if fallback.is_empty() {
                                &s.app_id
                            } else {
                                &fallback
                            },
                            14.0,
                            false,
                            &faded_theme,
                            ctx.icon_cache,
                        );
                        slots.push(WsIconSlot {
                            win_id: s.id.clone(),
                            x: s.x.value(),
                            scale: s.scale.value() * container_scale,
                            exiting: s.exiting,
                            child: icon_el,
                        });
                    }
                } else {
                    for (idx, win) in shown_wins.iter().enumerate() {
                        let icon_key = ctx
                            .apps
                            .icon_for_window(&win.app_id, win.pid)
                            .unwrap_or_else(|| win.app_id.clone());
                        let fallback = ctx.apps.display_name_for_app_id(&win.app_id);
                        let icon_el = render_small_app_icon(
                            &icon_key,
                            if fallback.is_empty() {
                                &win.app_id
                            } else {
                                &fallback
                            },
                            14.0,
                            false,
                            ctx.theme,
                            ctx.icon_cache,
                        );
                        slots.push(WsIconSlot {
                            win_id: win.id.clone(),
                            x: idx as f32 * 22.0,
                            scale: container_scale,
                            exiting: false,
                            child: icon_el,
                        });
                    }
                }

                let halo = focused_idx.map(|fidx| {
                    (
                        ctx.anim.halo_x(&ws.id, fidx),
                        with_alpha(c.primary, 0.36 * t),
                    )
                });

                let row_w = (pill_w - 10.0).max(18.0);
                container(Element::new(AnimatedWsWindowRow {
                    width: row_w,
                    halo,
                    slots,
                }))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
            };

            let pill_box = container(inner)
                .width(Length::Fixed(pill_w))
                .height(Length::Fixed(pill_h))
                .clip(true)
                .center_x(Length::Fixed(pill_w))
                .center_y(Length::Fixed(pill_h))
                .style(move |_| container::Style {
                    background: Some(Background::Color(pill_bg)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });

            if ws_pos > 0 {
                let gap = 6.0 * (pill_w / dot_sz.max(1.0)).clamp(0.0, 1.0);
                if gap > 0.05 {
                    items = items.push(Space::new().width(Length::Fixed(gap)));
                }
            }
            items = items.push(
                mouse_area(
                    container(pill_box)
                        .height(Length::Fixed(26.0))
                        .center_y(Length::Fixed(26.0)),
                )
                .on_press(TopBarMessage::FocusWorkspace {
                    index: ws_index,
                    output: ws_output,
                })
                .interaction(mouse::Interaction::Pointer),
            );
        }
    }

    if !pads.is_empty() {
        items = items.push(Space::new().width(Length::Fixed(6.0)));
        items = items.push(
            container(Space::new().width(1.0).height(12.0)).style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(c.outline_variant, 0.7))),
                ..Default::default()
            }),
        );
        for sp in pads {
            items = items.push(Space::new().width(Length::Fixed(6.0)));
            let sp_name = sp.name.clone();
            let display_name = capitalize_name(&sp.name);
            let icon_key = ctx
                .apps
                .icon_for_app_id(&sp.app_id)
                .unwrap_or_else(|| sp.app_id.clone());
            let (sp_t, sp_w) = ctx.anim.sp_anim(&sp.name, sp.visible);
            let hover_key = format!("sp:{}", sp.name);
            let hover_t = ctx.anim.pill_hover_t(&hover_key);

            let rest_bg = with_alpha(c.surface_container_highest, 0.75 * hover_t * (1.0 - sp_t));
            let active_bg = with_alpha(c.primary_container, sp_t);
            let chip_bg = if sp_t > 0.02 { active_bg } else { rest_bg };

            let mut sp_row = row![render_small_app_icon(
                &icon_key,
                if display_name.is_empty() {
                    &sp.app_id
                } else {
                    &display_name
                },
                14.0,
                sp.visible,
                ctx.theme,
                ctx.icon_cache
            )]
            .spacing(5)
            .align_y(Alignment::Center);

            if sp_t > 0.05 && !display_name.is_empty() {
                sp_row = sp_row.push(
                    text(display_name)
                        .size(11.0)
                        .font(ctx.theme.font_sans_semibold)
                        .color(with_alpha(c.on_primary_container, sp_t)),
                );
            }

            items = items.push(
                mouse_area(
                    container(sp_row)
                        .width(Length::Fixed(sp_w))
                        .height(Length::Fixed(22.0))
                        .clip(true)
                        .center_x(Length::Fixed(sp_w))
                        .center_y(Length::Fixed(22.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(chip_bg)),
                            border: Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                )
                .on_press(TopBarMessage::ToggleScratchpad(sp_name))
                .on_enter(TopBarMessage::PillHover(Some(hover_key)))
                .on_exit(TopBarMessage::PillHover(None))
                .interaction(mouse::Interaction::Pointer),
            );
        }
    }

    let box_el = container(items)
        .height(Length::Fixed(26.0))
        .padding(iced::Padding {
            top: 0.0,
            bottom: 0.0,
            left: pad_left,
            right: pad_right,
        })
        .center_y(Length::Fixed(26.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(st.bg)),
            border: Border {
                color: st.border,
                width: st.border_width,
                radius: st.radius.into(),
            },
            ..Default::default()
        });

    let mut area = mouse_area(box_el).on_middle_press(TopBarMessage::ToggleOverview);
    if bar.ws_scroll_switch {
        area = area.on_scroll(|delta| match delta {
            mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => {
                if y > 0.0 {
                    TopBarMessage::PrevWorkspace
                } else {
                    TopBarMessage::NextWorkspace
                }
            }
        });
    }
    area.into()
}

/// Exact v2 `TopBarMediaPill.qml` rounded-bar audio visualizer (`step=4.5, barW=2.2, r=1.1`).
struct SpectrumBgProgram {
    bands: [f32; BAND_COUNT],
    color: Color,
}

impl<Message> canvas::Program<Message> for SpectrumBgProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        if bounds.width < 24.0 || bounds.height <= 6.0 || self.color.a <= 0.01 {
            return vec![frame.into_geometry()];
        }
        let pad_x = 6.0f32;
        let usable_w = bounds.width - pad_x * 2.0;
        let step = 4.5f32;
        let bar_w = 2.2f32;
        let count = ((usable_w / step).floor() as usize).max(4);
        let total_w = (count.saturating_sub(1) as f32) * step + bar_w;
        let start_x = (bounds.width - total_w) * 0.5;
        let max_h = bounds.height - 6.0;

        for i in 0..count {
            let pos = if count > 1 {
                (i as f32 / (count - 1) as f32) * (BAND_COUNT - 1) as f32
            } else {
                0.0
            };
            let lo = (pos.floor() as usize).min(BAND_COUNT - 1);
            let hi = (lo + 1).min(BAND_COUNT - 1);
            let frac = pos - lo as f32;
            let val = (self.bands[lo] * (1.0 - frac) + self.bands[hi] * frac).clamp(0.0, 1.0);
            let bh = (max_h * (0.12 + 0.88 * val)).max(2.5);
            let bx = start_x + i as f32 * step;
            let by = bounds.height - 3.0 - bh;
            let p = Path::rounded_rectangle(Point::new(bx, by), Size::new(bar_w, bh), 1.1.into());
            frame.fill(&p, self.color);
        }
        vec![frame.into_geometry()]
    }
}

/// Renders a background layer (spectrum visualizer) strictly at the exact measured size of the
/// foreground content so the visualizer NEVER expands the media pill beyond its natural text width.
struct MediaPillBackdrop<'a, Message> {
    background: Element<'a, Message>,
    foreground: Element<'a, Message>,
}

impl<'a, Message> iced::advanced::Widget<Message, Theme, Renderer>
    for MediaPillBackdrop<'a, Message>
{
    fn size(&self) -> Size<Length> {
        self.foreground.as_widget().size()
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![
            iced::advanced::widget::Tree::new(&self.background),
            iced::advanced::widget::Tree::new(&self.foreground),
        ]
    }

    fn diff(&mut self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(&mut [&mut self.background, &mut self.foreground]);
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        let fg_node =
            self.foreground
                .as_widget_mut()
                .layout(&mut tree.children[1], renderer, limits);
        let sz = fg_node.size();
        let bg_limits = iced::advanced::layout::Limits::new(sz, sz);
        let bg_node =
            self.background
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &bg_limits);
        iced::advanced::layout::Node::with_children(sz, vec![bg_node, fg_node])
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let mut children = layout.children();
        let _bg_layout = children.next().unwrap();
        let fg_layout = children.next().unwrap();
        self.foreground.as_widget_mut().update(
            &mut tree.children[1],
            event,
            fg_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let fg_layout = layout.children().nth(1).unwrap();
        self.foreground.as_widget().mouse_interaction(
            &tree.children[1],
            fg_layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let mut children = layout.children();
        let bg_layout = children.next().unwrap();
        let fg_layout = children.next().unwrap();
        self.background.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            bg_layout,
            cursor,
            viewport,
        );
        self.foreground.as_widget().draw(
            &tree.children[1],
            renderer,
            theme,
            style,
            fg_layout,
            cursor,
            viewport,
        );
    }
}

fn render_media<'a>(ctx: &TopBarContext<'a>) -> Option<Element<'a, TopBarMessage>> {
    let bar = &ctx.cfg.bar;
    let has_media = !ctx.media.bus_name.is_empty() && !ctx.media.title.is_empty();
    if !has_media && !bar.media_always_show {
        return None;
    }

    let c = ctx.theme.colors;
    let media_open =
        ctx.active_shade == Some("media") || ctx.active_shade == Some("mediaVolume");
    let active_play_shift = bar.media_dynamic_color && ctx.media.is_playing;
    let is_bright = media_open || active_play_shift;
    let pill_alpha = (bar.pill_opacity as f32).clamp(0.15, 1.0);
    let mut st = resolve_pill_style("media", "filled", media_open, 0.0, bar, ctx.theme);
    if !media_open {
        let has_custom_tone = bar
            .pill_overrides
            .get("media")
            .is_some_and(|o| !o.bg_tone.is_empty());
        if !has_custom_tone && !st.is_surface_none {
            st.bg = with_alpha(
                if active_play_shift {
                    c.primary_container
                } else {
                    c.surface_container_low
                },
                pill_alpha,
            );
            st.fg = if active_play_shift {
                c.on_primary_container
            } else if has_media {
                c.on_surface
            } else {
                c.on_surface_variant
            };
            st.border = if active_play_shift {
                with_alpha(c.primary, 0.35)
            } else {
                with_alpha(c.on_surface, 0.28)
            };
        }
    }
    let fg = st.fg;
    let max_w = (bar.media_max_width.clamp(96, 360)) as f32;

    let label = if !has_media {
        "No media".to_string()
    } else if bar.media_show_artist && !ctx.media.artist.is_empty() {
        format!("{} – {}", ctx.media.artist, ctx.media.title)
    } else {
        ctx.media.title.clone()
    };

    // Exact v2 `TopBarMediaPill.qml`: 18×18 left slot shows 15×15 player AppIcon (or album art
    // fallback) at rest, and morphs into a solid circular Play/Pause button on hover!
    let show_play_btn = has_media && bar.media_show_play_controls && ctx.media_hovered;
    let leading: Element<'a, TopBarMessage> = if show_play_btn {
        let play_icon = if ctx.media.is_playing {
            IconName::Pause
        } else {
            IconName::Play
        };
        let circle_bg = if is_bright {
            if media_open { c.on_primary } else { c.primary }
        } else {
            c.on_surface
        };
        let circle_fg = if is_bright {
            if media_open { c.primary } else { c.on_primary }
        } else {
            c.surface_container_low
        };
        mouse_area(
            container(vector_icon(play_icon, 10.5, circle_fg))
                .width(Length::Fixed(18.0))
                .height(Length::Fixed(18.0))
                .center_x(Length::Fixed(18.0))
                .center_y(Length::Fixed(18.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(circle_bg)),
                    border: Border {
                        radius: 9.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        )
        .on_press(TopBarMessage::MediaTogglePlay)
        .interaction(mouse::Interaction::Pointer)
        .into()
    } else {
        let de = if !ctx.media.desktop_entry.is_empty() {
            ctx.media.desktop_entry.as_str()
        } else {
            ctx.media.player_name.as_str()
        };
        let icon_key = ctx
            .apps
            .icon_for_app_id(de)
            .unwrap_or_else(|| de.to_string());
        let icon_el: Element<'a, TopBarMessage> = match ctx.icon_cache.borrow_mut().resolve(&icon_key)
        {
            ResolvedIcon::Svg(h) => svg(h)
                .width(Length::Fixed(15.0))
                .height(Length::Fixed(15.0))
                .into(),
            ResolvedIcon::Raster(h) => image(h)
                .width(Length::Fixed(15.0))
                .height(Length::Fixed(15.0))
                .into(),
            ResolvedIcon::Missing => {
                if !ctx.media.local_art_path.is_empty()
                    && std::path::Path::new(&ctx.media.local_art_path).is_file()
                {
                    image(image::Handle::from_path(&ctx.media.local_art_path))
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(16.0))
                        .content_fit(iced::ContentFit::Cover)
                        .border_radius(8.0)
                        .into()
                } else {
                    vector_icon(IconName::Music, 12.0, fg).into()
                }
            }
        };
        container(icon_el)
            .width(Length::Fixed(18.0))
            .height(Length::Fixed(18.0))
            .center_x(Length::Fixed(18.0))
            .center_y(Length::Fixed(18.0))
            .into()
    };

    let content_row = row![
        leading,
        MarqueeText::new(
            text(label)
                .size(11.0)
                .font(ctx.theme.font_sans_semibold)
                .color(fg),
            (max_w - 38.0).max(48.0),
            ctx.media_hovered,
        )
        .fade_color(st.bg),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let fg_box = container(content_row)
        .height(Length::Fixed(24.0))
        .padding(iced::Padding {
            top: 0.0,
            bottom: 0.0,
            left: 4.0,
            right: 10.0,
        })
        .center_y(Length::Fixed(24.0));

    let viz_op = ctx.anim.media_viz_opacity.value().clamp(0.0, 1.0);
    let inner: Element<'a, TopBarMessage> = if viz_op > 0.01 {
        let bar_col = if media_open {
            with_alpha(c.on_primary, 0.24 * viz_op)
        } else {
            with_alpha(c.primary, 0.28 * viz_op)
        };
        Element::new(MediaPillBackdrop {
            background: Canvas::new(SpectrumBgProgram {
                bands: *ctx.spectrum,
                color: bar_col,
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
            foreground: fg_box.into(),
        })
    } else {
        fg_box.into()
    };

    let pill_box = container(inner)
        .max_width(max_w)
        .height(Length::Fixed(24.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(st.bg)),
            border: Border {
                color: st.border,
                width: st.border_width,
                radius: st.radius.into(),
            },
            ..Default::default()
        });

    let output_key = ctx.output_key;
    let right_msg = if bar.media_right_click_volume {
        TopBarMessage::ToggleShade {
            name: "mediaVolume".into(),
            output_key,
        }
    } else {
        TopBarMessage::MediaTogglePlay
    };

    Some(
        AnchorHover::new(
            mouse_area(pill_box)
                .on_press(TopBarMessage::ToggleShade {
                    name: "media".into(),
                    output_key,
                })
                .on_middle_press(TopBarMessage::MediaTogglePlay)
                .on_right_press(right_msg)
                .interaction(mouse::Interaction::Pointer),
            TopBarMessage::MediaEnter,
            TopBarMessage::MediaExit,
        )
        .into(),
    )
}

/// Exact v2 `TopBarTrayPill.qml`: borderless tight row (`spacing = 0`), `max(22, icon_size + 6)`
/// circular hover buttons, `icon_size + 11` slot width.
fn render_tray<'a>(ctx: &TopBarContext<'a>) -> Option<Element<'a, TopBarMessage>> {
    if ctx.tray.is_empty() {
        return None;
    }
    let st = resolve_pill_style("tray", "none", false, 0.0, &ctx.cfg.bar, ctx.theme);
    let icon_sz = (ctx.cfg.bar.tray_icon_size.clamp(12, 24)) as f32;
    let btn_sz = (icon_sz + 6.0).max(22.0);
    let slot_w = icon_sz + 11.0;
    let c = ctx.theme.colors;

    let mut r = row![].spacing(0).align_y(Alignment::Center);
    for item in ctx.tray {
        let icon_el: Element<'a, TopBarMessage> = if let Some(px) = &item.pixmap
            && px.width > 0
            && px.height > 0
            && !px.rgba.is_empty()
        {
            let handle =
                image::Handle::from_rgba(px.width as u32, px.height as u32, px.rgba.clone());
            image(handle)
                .width(Length::Fixed(icon_sz))
                .height(Length::Fixed(icon_sz))
                .into()
        } else {
            render_small_app_icon(
                &item.icon_name,
                &item.id,
                icon_sz,
                false,
                ctx.theme,
                ctx.icon_cache,
            )
        };

        let ht = ctx.anim.tray_hover_t(&item.key);
        let btn_bg = if ht > 0.005 {
            with_alpha(c.surface_container_high, 0.75 * ht)
        } else {
            Color::TRANSPARENT
        };

        let svc = item.service.clone();
        let obj = item.object_path.clone();
        let menu_svc = item.service.clone();
        let menu_path = item.menu_path.clone();
        let tip = if !item.title.is_empty() {
            item.title.clone()
        } else if !item.id.is_empty() {
            item.id.clone()
        } else {
            item.service.clone()
        };
        let key_owned = item.key.clone();

        let btn_circle = container(icon_el)
            .width(Length::Fixed(btn_sz))
            .height(Length::Fixed(btn_sz))
            .center_x(Length::Fixed(btn_sz))
            .center_y(Length::Fixed(btn_sz))
            .style(move |_| container::Style {
                background: Some(Background::Color(btn_bg)),
                border: Border {
                    radius: (btn_sz * 0.5).into(),
                    ..Default::default()
                },
                ..Default::default()
            });

        let slot = container(btn_circle)
            .width(Length::Fixed(slot_w))
            .height(Length::Fixed(btn_sz))
            .center_x(Length::Fixed(slot_w))
            .center_y(Length::Fixed(btn_sz));

        let ma = mouse_area(slot)
            .on_press(TopBarMessage::TrayActivate {
                service: svc,
                object_path: obj,
            })
            .interaction(mouse::Interaction::Pointer);

        let output_key = ctx.output_key;
        let exit_key = key_owned.clone();
        let mut hover_wrap = AnchorHover::new(
            ma,
            move |ax| TopBarMessage::TrayEnter {
                key: key_owned.clone(),
                label: tip.clone(),
                anchor_x: ax,
                output_key,
            },
            TopBarMessage::TrayExit(exit_key),
        );
        if !menu_path.is_empty() {
            hover_wrap = hover_wrap.on_right_press(move |ax| TopBarMessage::TrayMenu {
                service: menu_svc.clone(),
                menu_path: menu_path.clone(),
                anchor_x: ax,
                output_key,
            });
        }
        r = r.push(hover_wrap);
    }

    if st.is_surface_none {
        Some(r.into())
    } else {
        Some(bar_pill(r, st, (btn_sz + 2.0).max(24.0), 4.0).into())
    }
}

fn render_keyboard<'a>(ctx: &TopBarContext<'a>) -> Option<Element<'a, TopBarMessage>> {
    if !ctx.compositor.has_multiple_layouts() && !ctx.cfg.bar.kb_always_show {
        return None;
    }
    let active = ctx.active_shade == Some("keyboard");
    let hover_t = ctx.anim.pill_hover_t("keyboard");
    let st = resolve_pill_style("keyboard", "none", active, hover_t, &ctx.cfg.bar, ctx.theme);
    let fg = st.fg;
    let code = ctx.compositor.current_layout_code();
    let label = if code.is_empty() {
        "KB".to_string()
    } else {
        code
    };

    Some(
        mouse_area(bar_pill(
            text(label)
                .size(11.5)
                .font(ctx.theme.font_sans_semibold)
                .color(fg),
            st,
            24.0,
            7.0,
        ))
        .on_press(TopBarMessage::ToggleShade {
            name: "keyboard".into(),
            output_key: ctx.output_key,
        })
        .on_right_press(TopBarMessage::NextKeyboardLayout)
        .on_enter(TopBarMessage::PillHover(Some("keyboard".into())))
        .on_exit(TopBarMessage::PillHover(None))
        .interaction(mouse::Interaction::Pointer)
        .into(),
    )
}

/// Exact port of `v2.1.0` `VectorIcon.qml`'s `drawBell` (`16x16`, `viewBox="-8 -8 16 16"`):
/// - Translucent bell fill + `1.32px` rounded stroke + top knob + bottom clapper arc
/// - Cutout `<mask>` punching a `3.1px` radius ring for the unread dot at `(4.3, -4.3)` (`r=2.2`)
/// - Cutout `<mask>` punching a `2.8px` diagonal slash when Do Not Disturb is active
fn render_bell_svg<'a>(
    fg: Color,
    accent: Color,
    dnd: bool,
    unread: bool,
) -> Element<'a, TopBarMessage> {
    let fg_hex = svg_hex(fg);
    let acc_hex = svg_hex(accent);
    let bell_op = if dnd { 0.56 } else { 0.92 } * fg.a;
    let fill_op = if dnd { 0.14 } else { 0.24 } * fg.a;

    // Exact path from `VectorIcon.qml::drawBell` (`arc(0,-1.35,3.65,PI,0)` + cubic beziers).
    let bell_path =
        "M -3.65 -1.35 A 3.65 3.65 0 0 1 3.65 -1.35 C 3.65 1.0 4.35 2.05 5.15 2.95 L -5.15 2.95 C -4.35 2.05 -3.65 1.0 -3.65 -1.35 Z";
    // Clapper arc: center (0, 3.35), r = 1.45, angles 0.15 rad to PI - 0.15 rad.
    let clapper_path = "M 1.43 3.57 A 1.45 1.45 0 0 1 -1.43 3.57";

    let (mask_cutout, overlay) = if dnd {
        (
            r#"<line x1="-5.2" y1="-4.9" x2="5.2" y2="4.9" stroke="black" stroke-width="2.8" stroke-linecap="round"/>"#
                .to_string(),
            format!(
                r#"<line x1="-5.2" y1="-4.9" x2="5.2" y2="4.9" stroke="{fg}" stroke-opacity="{op:.3}" stroke-width="1.38" stroke-linecap="round"/>"#,
                fg = fg_hex,
                op = 0.90 * fg.a,
            ),
        )
    } else if unread {
        (
            r#"<circle cx="4.3" cy="-4.3" r="3.1" fill="black"/>"#.to_string(),
            format!(
                r#"<circle cx="4.3" cy="-4.3" r="2.2" fill="{acc}" fill-opacity="{op:.3}"/>"#,
                acc = acc_hex,
                op = 0.98 * accent.a,
            ),
        )
    } else {
        (String::new(), String::new())
    };

    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-8 -8 16 16" width="16" height="16"><defs><mask id="bm" maskUnits="userSpaceOnUse" x="-8" y="-8" width="16" height="16"><rect x="-8" y="-8" width="16" height="16" fill="white"/>{cutout}</mask></defs><g mask="url(#bm)"><path d="{bell}" fill="{fg}" fill-opacity="{fop:.3}"/><path d="{bell}" fill="none" stroke="{fg}" stroke-opacity="{bop:.3}" stroke-width="1.32" stroke-linecap="round" stroke-linejoin="round"/><circle cx="0" cy="-5.35" r="0.85" fill="{fg}" fill-opacity="{bop:.3}"/><path d="{clapper}" fill="none" stroke="{fg}" stroke-opacity="{bop:.3}" stroke-width="1.32" stroke-linecap="round"/></g>{overlay}</svg>"#,
        cutout = mask_cutout,
        bell = bell_path,
        clapper = clapper_path,
        fg = fg_hex,
        fop = fill_op,
        bop = bell_op,
        overlay = overlay,
    );

    svg(svg::Handle::from_memory(markup.into_bytes()))
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(16.0))
        .into()
}

fn render_notifications<'a>(ctx: &TopBarContext<'a>) -> Option<Element<'a, TopBarMessage>> {
    let bar = &ctx.cfg.bar;
    let active = ctx.active_shade == Some("notifications");
    if bar.notif_hide_when_empty && ctx.notif_count == 0 && !ctx.dnd && !active {
        return None;
    }
    let hover_t = ctx.anim.pill_hover_t("notifications");
    let st = resolve_pill_style("notifications", "none", active, hover_t, bar, ctx.theme);
    let fg = st.fg;
    let c = ctx.theme.colors;
    let accent = if active { fg } else { c.primary };
    let unread = bar.notif_show_badge && ctx.notif_count > 0;
    let radius = st.radius.min(12.0);

    let pill = container(render_bell_svg(fg, accent, ctx.dnd, unread))
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .center_x(Length::Fixed(24.0))
        .center_y(Length::Fixed(24.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(st.bg)),
            border: Border {
                color: st.border,
                width: st.border_width,
                radius: radius.into(),
            },
            ..Default::default()
        });

    Some(
        mouse_area(pill)
            .on_press(TopBarMessage::ToggleShade {
                name: "notifications".into(),
                output_key: ctx.output_key,
            })
            .on_enter(TopBarMessage::PillHover(Some("notifications".into())))
            .on_exit(TopBarMessage::PillHover(None))
            .interaction(mouse::Interaction::Pointer)
            .into(),
    )
}

fn svg_hex(col: Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (col.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (col.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (col.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Exact port of `TopBarStatusPill.qml`'s `27x16` animated rounded-shell battery capsule,
/// rendered via `resvg` SVG so both `wgpu` and `tiny-skia` get identical 256-level analytic
/// subpixel antialiasing (no coarse 4x MSAA stair-stepping on the tiny angled lightning bolt).
fn render_battery_svg<'a>(
    fill_frac: f32,
    bolt_t: f32,
    fg: Color,
    fill: Color,
    halo_bg: Color,
) -> Element<'a, TopBarMessage> {
    let bx = 0.7f32;
    let by = 2.0f32;
    let body_w = 23.0f32;
    let body_h = 12.0f32;
    let fill_w = ((body_w - 4.2) * fill_frac.clamp(0.0, 1.0)).max(1.8);

    let fg_hex = svg_hex(fg);
    let outline_op = (fg.a * 0.86).clamp(0.0, 1.0);
    let fill_hex = svg_hex(fill);
    let fill_op = fill.a.clamp(0.0, 1.0);

    let bolt_markup = if bolt_t > 0.02 {
        let sc = 0.4 + 0.6 * bolt_t;
        let op = bolt_t.clamp(0.0, 1.0);
        let cx = bx + body_w * 0.5;
        let cy = 8.0f32;
        let pts = [
            (0.8f32, -5.0f32),
            (-3.2, 0.5),
            (-0.3, 0.5),
            (-1.0, 5.0),
            (3.2, -0.7),
            (0.3, -0.7),
        ];
        let mut pts_str = String::with_capacity(96);
        for (i, &(px, py)) in pts.iter().enumerate() {
            if i > 0 {
                pts_str.push(' ');
            }
            pts_str.push_str(&format!("{:.2},{:.2}", cx + px * sc, cy + py * sc));
        }
        let halo_hex = svg_hex(halo_bg);
        format!(
            r#"<polygon points="{pts}" fill="none" stroke="{halo}" stroke-opacity="{op:.3}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"/><polygon points="{pts}" fill="{fg}" fill-opacity="{op:.3}"/>"#,
            pts = pts_str,
            halo = halo_hex,
            fg = fg_hex,
            op = op,
        )
    } else {
        String::new()
    };

    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 27 16" width="27" height="16"><rect x="{bx:.2}" y="{by:.2}" width="{bw:.2}" height="{bh:.2}" rx="3.5" ry="3.5" fill="none" stroke="{fg}" stroke-opacity="{oop:.3}" stroke-width="1.32"/><rect x="{nx:.2}" y="5.5" width="2.0" height="5.0" rx="1.0" ry="1.0" fill="{fg}" fill-opacity="{oop:.3}"/><rect x="{fx:.2}" y="{fy:.2}" width="{fw:.2}" height="{fh:.2}" rx="2.0" ry="2.0" fill="{fill}" fill-opacity="{fop:.3}"/>{bolt}</svg>"#,
        bx = bx,
        by = by,
        bw = body_w,
        bh = body_h,
        fg = fg_hex,
        oop = outline_op,
        nx = bx + body_w + 1.2,
        fx = bx + 2.1,
        fy = by + 2.1,
        fw = fill_w,
        fh = body_h - 4.2,
        fill = fill_hex,
        fop = fill_op,
        bolt = bolt_markup,
    );

    svg(svg::Handle::from_memory(markup.into_bytes()))
        .width(Length::Fixed(27.0))
        .height(Length::Fixed(16.0))
        .into()
}

fn render_status<'a>(ctx: &TopBarContext<'a>) -> Element<'a, TopBarMessage> {
    let bar = &ctx.cfg.bar;
    let c = ctx.theme.colors;
    let active = ctx.active_shade == Some("qs");
    let hover_t = ctx.anim.pill_hover_t("status");
    let st = resolve_pill_style("status", "none", active, hover_t, bar, ctx.theme);
    let fg = st.fg;
    let accent = if active { fg } else { c.primary };
    let err_col = if active { fg } else { c.error };
    let halo_bg = if active { c.primary } else { c.surface };

    let mut r = row![].spacing(7).align_y(Alignment::Center);

    // 1. Mic muted
    if bar.status_show_audio && ctx.audio.mic_muted {
        r = r.push(vector_icon(IconName::MicOff, 15.0, err_col));
    }

    // 2. Network
    if bar.status_show_network {
        let net_icon = if ctx.network.ethernet_connected {
            IconName::Ethernet
        } else if ctx.network.wifi_enabled && ctx.network.wifi_connected {
            IconName::Wifi
        } else {
            IconName::WifiOff
        };
        let net_col = if ctx.network.ethernet_connected || ctx.network.wifi_connected {
            fg
        } else {
            with_alpha(fg, 0.5)
        };
        r = r.push(vector_icon(net_icon, 16.0, net_col));
    }

    // 3. Bluetooth
    if bar.status_show_bluetooth && ctx.bluetooth.available && ctx.bluetooth.powered {
        let bt_col = if !ctx.bluetooth.connected_name.is_empty() {
            accent
        } else {
            with_alpha(fg, 0.72)
        };
        r = r.push(vector_icon(IconName::Bluetooth, 15.0, bt_col));
    }

    // 4. Audio speaker + optional %
    if bar.status_show_audio {
        let vol_icon = if ctx.audio.muted || ctx.audio.volume <= 0.005 {
            IconName::VolumeMute
        } else if ctx.audio.volume < 0.45 {
            IconName::VolumeLow
        } else {
            IconName::VolumeHigh
        };
        let mut aud_row = row![vector_icon(vol_icon, 16.0, fg)]
            .spacing(3)
            .align_y(Alignment::Center);
        if bar.status_show_volume_pct {
            aud_row = aud_row.push(
                text(format!("{}%", (ctx.audio.volume * 100.0).round() as i32))
                    .size(11.0)
                    .font(ctx.theme.font_sans_medium)
                    .color(fg),
            );
        }
        r = r.push(aud_row);
    }

    // 5. Animated 27x16 Battery capsule + optional %
    if bar.status_show_battery && ctx.battery.has_battery {
        let fill_col = if active {
            with_alpha(fg, 0.92)
        } else if ctx.battery.charging {
            Color::from_rgba(0.30, 0.85, 0.40, 0.95)
        } else if ctx.battery.percent <= 20 {
            Color::from_rgba(1.0, 0.45, 0.42, 0.95)
        } else {
            with_alpha(accent, 0.92)
        };
        let mut bat_row = row![render_battery_svg(
            ctx.anim.bat_fill.value(),
            ctx.anim.bat_bolt.value(),
            fg,
            fill_col,
            halo_bg,
        )]
        .spacing(4)
        .align_y(Alignment::Center);

        if bar.status_show_battery_pct {
            bat_row = bat_row.push(
                text(format!("{}%", ctx.battery.percent.min(100)))
                    .size(12.0)
                    .font(ctx.theme.font_sans_semibold)
                    .color(fg),
            );
        }
        r = r.push(bat_row);
    }

    mouse_area(bar_pill(r, st, 24.0, 7.0))
        .on_press(TopBarMessage::ToggleShade {
            name: "qs".into(),
            output_key: ctx.output_key,
        })
        .on_enter(TopBarMessage::PillHover(Some("status".into())))
        .on_exit(TopBarMessage::PillHover(None))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

fn render_small_app_icon<'a>(
    icon_key: &str,
    fallback_name: &str,
    size: f32,
    selected: bool,
    theme: &ExpdTheme,
    cache: &RefCell<AppIconCache>,
) -> Element<'a, TopBarMessage> {
    match cache.borrow_mut().resolve(icon_key) {
        ResolvedIcon::Svg(handle) => svg(handle)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into(),
        ResolvedIcon::Raster(handle) => image(handle)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into(),
        ResolvedIcon::Missing => {
            let initial = expd_core::desktop::initial_for_name(fallback_name);
            let c = &theme.colors;
            let bg = if selected {
                c.primary
            } else {
                c.surface_container_highest
            };
            let fg = if selected { c.on_primary } else { c.primary };
            let radius = (size * 0.285).round().clamp(3.0, 6.0);
            let font_px = if size <= 15.0 { 9.0 } else { (size * 0.56).round() };
            container(
                text(initial)
                    .size(font_px)
                    .line_height(text::LineHeight::Relative(1.0))
                    .font(theme.font_sans_bold)
                    .color(fg)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center)
                    .align_y(iced::alignment::Vertical::Center),
            )
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .style(move |_| container::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    radius: radius.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        }
    }
}
