//! Lazy-loaded Windows-style M3 Expressive Emoji Picker matching `v2.1.0` `EmojiPickerPopup.qml`.
//!
//! Backed directly by `expd-core`'s `EmojiHandle` (catalog, keyword/alias search, recent usage,
//! persistent skin tone preference, and `wtype` + clipboard-preserving paste).

use expd_core::emoji::{EmojiHandle, EmojiSearchResult};
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::motion::{MotionScale, SPATIAL_FAST, Spring, SpringPreset};
use expd_ui::theme::{ExpdTheme, intern_font_family, with_alpha};
use expd_ui::widgets::tile::{smooth_pill_button, smooth_rounded_button};
use expd_ui::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{
    Id, Space, column, container, mouse_area, row, scrollable, stack, text, text_input,
};
use iced::{
    Alignment, Background, Border, Color, Element, Event, Font, Length, Padding, Point, Rectangle,
    Shadow, Size, Transformation, Vector, mouse, window,
};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

fn emoji_font() -> Font {
    static EMOJI_FONT: OnceLock<Font> = OnceLock::new();
    *EMOJI_FONT.get_or_init(|| {
        let detected = std::process::Command::new("fc-match")
            .args(["--format=%{family}", "emoji"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.split(',').next().unwrap_or("").trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Noto Color Emoji".to_string());
        Font::with_name(intern_font_family(&detected, "Noto Color Emoji"))
    })
}

const CARD_W: f32 = 420.0;
const CARD_H: f32 = 444.0;
const COLS: usize = 8;

const EMOJI_POP: SpringPreset = SpringPreset {
    stiffness: 510.0,
    damping: 26.0,
};
const OPEN_FADE_MS: f32 = 120.0;
const CLOSE_FADE_MS: f32 = 110.0;
const CLOSE_MOTION_MS: f32 = 130.0;

pub fn emoji_search_id() -> Id {
    Id::new("expd-emoji-search-input")
}

pub fn emoji_scroll_id() -> Id {
    Id::new("expd-emoji-scroll")
}

#[inline]
fn ease_out_quad(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u
}

#[inline]
fn ease_in_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

#[inline]
fn scaled_dur(ms: f32, scale: MotionScale) -> f32 {
    if scale.reduce_motion {
        1.0
    } else {
        (ms / scale.speed.clamp(0.25, 4.0)).max(1.0)
    }
}

struct SkinToneOpt {
    id: &'static str,
    sample: &'static str,
    label: &'static str,
}

const SKIN_TONES: &[SkinToneOpt] = &[
    SkinToneOpt {
        id: "",
        sample: "👋",
        label: "Default",
    },
    SkinToneOpt {
        id: "light",
        sample: "👋🏻",
        label: "Light",
    },
    SkinToneOpt {
        id: "medium-light",
        sample: "👋🏼",
        label: "Medium-Light",
    },
    SkinToneOpt {
        id: "medium",
        sample: "👋🏽",
        label: "Medium",
    },
    SkinToneOpt {
        id: "medium-dark",
        sample: "👋🏾",
        label: "Medium-Dark",
    },
    SkinToneOpt {
        id: "dark",
        sample: "👋🏿",
        label: "Dark",
    },
];

struct CategoryOpt {
    id: &'static str,
    icon: &'static str,
}

const CATEGORIES: &[CategoryOpt] = &[
    CategoryOpt { id: "all", icon: "All" },
    CategoryOpt { id: "smileys", icon: "😀" },
    CategoryOpt { id: "people", icon: "👋" },
    CategoryOpt { id: "nature", icon: "🐶" },
    CategoryOpt { id: "food", icon: "🍕" },
    CategoryOpt { id: "travel", icon: "✈️" },
    CategoryOpt { id: "activities", icon: "⚽" },
    CategoryOpt { id: "objects", icon: "💡" },
    CategoryOpt { id: "symbols", icon: "❤️" },
    CategoryOpt { id: "flags", icon: "🚩" },
];

#[derive(Debug, Clone)]
pub enum EmojiMessage {
    SurfaceConfigured,
    BackdropClicked,
    CloseClicked,
    QueryChanged(String),
    SelectCategory(String),
    ToggleToneMenu,
    CloseToneMenu,
    SetSkinTone(String),
    HoverCell {
        combined_idx: usize,
        ch: String,
        kw: String,
    },
    PickEmoji(String),
    PickSelected,
    DragDelta(f32, f32),
    Scrolled {
        offset_y: f32,
        viewport_h: f32,
    },
}

#[derive(Debug, Clone)]
pub enum EmojiSurfaceAction {
    None,
    Open,
    Close(window::Id),
    SetKeyboard { id: window::Id, exclusive: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EmojiPhase {
    Hidden,
    AwaitingConfigure,
    Open,
    Closing,
}

pub struct EmojiPopupState {
    pub surface_id: Option<window::Id>,
    pub query: String,
    pub active_category: String,
    pub selected_idx: usize,
    pub tone_menu_open: bool,
    tone_menu_spring: Spring,
    pub hovered_ch: String,
    pub hovered_kw: String,
    pub last_picked_ch: String,
    pub session_buffer: String,
    pub badge_until: Option<Instant>,
    pub focus_restore_at: Option<Instant>,
    pub drag_off_x: f32,
    pub drag_off_y: f32,
    pub scroll_y: f32,
    pub viewport_h: f32,
    pub results: EmojiSearchResult,

    phase: EmojiPhase,
    pub awaiting_surface_map: bool,
    surface_opened_at: Option<Instant>,
    fade_in_at: Option<Instant>,
    close_started_at: Option<Instant>,
    open_spring: Spring,
    opacity: f32,
    close_t: f32,
}

impl Default for EmojiPopupState {
    fn default() -> Self {
        Self {
            surface_id: None,
            query: String::new(),
            active_category: "all".to_string(),
            selected_idx: 0,
            tone_menu_open: false,
            tone_menu_spring: Spring::new_normalized(0.0, SPATIAL_FAST),
            hovered_ch: String::new(),
            hovered_kw: String::new(),
            last_picked_ch: String::new(),
            session_buffer: String::new(),
            badge_until: None,
            focus_restore_at: None,
            drag_off_x: 0.0,
            drag_off_y: 0.0,
            scroll_y: 0.0,
            viewport_h: 270.0,
            results: EmojiSearchResult {
                query: String::new(),
                category: "all".to_string(),
                recent: Vec::new(),
                items: Vec::new(),
                total: 0,
                has_wtype: false,
                skin_tone: String::new(),
            },
            phase: EmojiPhase::Hidden,
            awaiting_surface_map: false,
            surface_opened_at: None,
            fade_in_at: None,
            close_started_at: None,
            open_spring: Spring::new_normalized(0.0, EMOJI_POP),
            opacity: 0.0,
            close_t: 0.0,
        }
    }
}

impl EmojiPopupState {
    pub fn is_open(&self) -> bool {
        matches!(self.phase, EmojiPhase::AwaitingConfigure | EmojiPhase::Open)
    }

    pub fn has_pending_timer(&self) -> bool {
        self.badge_until.is_some() || self.focus_restore_at.is_some()
    }

    pub fn show_recent_section(&self) -> bool {
        self.active_category == "all"
            && self.query.trim().is_empty()
            && !self.results.recent.is_empty()
    }

    pub fn recent_count(&self) -> usize {
        if self.show_recent_section() {
            self.results.recent.len()
        } else {
            0
        }
    }

    pub fn combined_count(&self) -> usize {
        self.recent_count() + self.results.items.len()
    }

    pub fn selected_emoji(&self) -> Option<(String, String, u32)> {
        let rc = self.recent_count();
        if self.selected_idx < rc {
            let r = self.results.recent.get(self.selected_idx)?;
            Some((r.ch.clone(), r.kw.clone(), r.count))
        } else {
            let it = self.results.items.get(self.selected_idx - rc)?;
            Some((it.ch.clone(), it.kw.clone(), 0))
        }
    }

    pub fn refresh_results(&mut self, handle: &EmojiHandle) {
        self.results = handle.search(&self.query, &self.active_category);
        let total = self.combined_count();
        if total == 0 {
            self.selected_idx = 0;
        } else {
            self.selected_idx = self.selected_idx.min(total - 1);
        }
    }

    pub fn toggle(&mut self, handle: &EmojiHandle) -> EmojiSurfaceAction {
        if self.is_open() {
            self.close()
        } else {
            self.open(handle)
        }
    }

    pub fn open(&mut self, handle: &EmojiHandle) -> EmojiSurfaceAction {
        let now = Instant::now();
        self.query.clear();
        self.active_category = "all".to_string();
        self.selected_idx = 0;
        self.tone_menu_open = false;
        self.tone_menu_spring.snap(0.0);
        self.hovered_ch.clear();
        self.hovered_kw.clear();
        self.session_buffer.clear();
        self.badge_until = None;
        self.focus_restore_at = None;
        self.drag_off_x = 0.0;
        self.drag_off_y = 0.0;
        self.scroll_y = 0.0;
        self.close_started_at = None;
        self.close_t = 0.0;
        self.refresh_results(handle);
        emit_ui_interaction(UiInteractionEvent::PanelOpen);

        if self.surface_id.is_some() {
            self.phase = EmojiPhase::Open;
            self.fade_in_at = Some(now);
            self.open_spring.set_target(1.0);
            return EmojiSurfaceAction::None;
        }
        self.phase = EmojiPhase::AwaitingConfigure;
        self.awaiting_surface_map = true;
        self.surface_opened_at = Some(now);
        self.fade_in_at = None;
        self.opacity = 0.0;
        self.open_spring.snap(0.0);
        EmojiSurfaceAction::Open
    }

    pub fn on_surface_configured(&mut self) {
        if self.awaiting_surface_map {
            self.awaiting_surface_map = false;
            self.surface_opened_at = None;
            if self.phase == EmojiPhase::AwaitingConfigure {
                self.phase = EmojiPhase::Open;
                self.fade_in_at = Some(Instant::now());
                self.open_spring.snap(0.0);
                self.open_spring.set_target(1.0);
            }
        }
    }

    pub fn set_tone_menu_open(&mut self, open: bool) {
        self.tone_menu_open = open;
        self.tone_menu_spring.set_target(if open { 1.0 } else { 0.0 });
    }

    pub fn close(&mut self) -> EmojiSurfaceAction {
        if self.phase == EmojiPhase::Hidden && self.surface_id.is_none() {
            return EmojiSurfaceAction::None;
        }
        self.tone_menu_open = false;
        self.tone_menu_spring.set_target(0.0);
        self.focus_restore_at = None;
        emit_ui_interaction(UiInteractionEvent::PanelClose);
        if self.surface_id.is_some() {
            if self.phase == EmojiPhase::AwaitingConfigure {
                return self.finish_close();
            }
            self.phase = EmojiPhase::Closing;
            self.close_started_at = Some(Instant::now());
            self.close_t = 0.0;
            return EmojiSurfaceAction::None;
        }
        self.finish_close()
    }

    fn finish_close(&mut self) -> EmojiSurfaceAction {
        self.phase = EmojiPhase::Hidden;
        self.awaiting_surface_map = false;
        self.surface_opened_at = None;
        self.fade_in_at = None;
        self.close_started_at = None;
        self.badge_until = None;
        self.focus_restore_at = None;
        self.opacity = 0.0;
        self.close_t = 0.0;
        self.open_spring.snap(0.0);
        self.tone_menu_spring.snap(0.0);
        if let Some(id) = self.surface_id.take() {
            EmojiSurfaceAction::Close(id)
        } else {
            EmojiSurfaceAction::None
        }
    }

    pub fn is_animating(&self) -> bool {
        self.awaiting_surface_map
            || self.phase == EmojiPhase::Closing
            || self.fade_in_at.is_some()
            || !self.open_spring.is_settled()
            || !self.tone_menu_spring.is_settled()
    }

    pub fn move_selection_horizontal(&mut self, delta: i32) {
        let total = self.combined_count();
        if total == 0 {
            self.selected_idx = 0;
            return;
        }
        self.selected_idx = (self.selected_idx as i32 + delta).clamp(0, (total - 1) as i32) as usize;
        self.hovered_ch.clear();
        self.hovered_kw.clear();
    }

    pub fn move_selection_vertical(&mut self, delta: i32) {
        let total = self.combined_count();
        if total == 0 {
            self.selected_idx = 0;
            return;
        }
        self.selected_idx =
            (self.selected_idx as i32 + delta * COLS as i32).clamp(0, (total - 1) as i32) as usize;
        self.hovered_ch.clear();
        self.hovered_kw.clear();
    }

    /// Computes a new `scroll_y` if `selected_idx` is outside the visible viewport.
    pub fn ensure_selected_visible(&mut self) -> Option<f32> {
        let show_recent = self.show_recent_section();
        let recent_count = self.recent_count();
        let show_all_header =
            show_recent || (self.active_category != "all" && self.query.trim().is_empty());

        let (row_top, row_h) = if self.selected_idx < recent_count {
            let r = self.selected_idx / COLS;
            (18.0 + r as f32 * 40.0, 40.0)
        } else {
            let recent_rows = recent_count.div_ceil(COLS);
            let mut y = 0.0;
            if show_recent {
                y += 18.0 + recent_rows as f32 * 40.0 + 4.0;
            }
            if show_all_header {
                y += 18.0;
            }
            let r = (self.selected_idx - recent_count) / COLS;
            (y + r as f32 * 46.0, 46.0)
        };

        let vh = self.viewport_h.max(120.0);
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

    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) -> EmojiSurfaceAction {
        if self.awaiting_surface_map
            && let Some(t0) = self.surface_opened_at
            && now.saturating_duration_since(t0) >= Duration::from_millis(90)
        {
            self.on_surface_configured();
        }

        if let Some(until) = self.badge_until
            && now >= until
        {
            self.badge_until = None;
        }

        if let Some(restore_at) = self.focus_restore_at
            && now >= restore_at
        {
            self.focus_restore_at = None;
            if self.is_open()
                && let Some(id) = self.surface_id
            {
                return EmojiSurfaceAction::SetKeyboard {
                    id,
                    exclusive: true,
                };
            }
        }

        match self.phase {
            EmojiPhase::Hidden | EmojiPhase::AwaitingConfigure => {}
            EmojiPhase::Open => {
                if let Some(t0) = self.fade_in_at {
                    let dur = scaled_dur(OPEN_FADE_MS, scale);
                    let raw = (now.saturating_duration_since(t0).as_secs_f32() * 1000.0 / dur)
                        .clamp(0.0, 1.0);
                    self.opacity = ease_out_quad(raw);
                    if raw >= 1.0 {
                        self.fade_in_at = None;
                        self.opacity = 1.0;
                    }
                }
                if dt > 0.0 {
                    let _ = self.open_spring.step(dt, scale);
                    let _ = self.tone_menu_spring.step(dt, scale);
                }
            }
            EmojiPhase::Closing => {
                if let Some(t0) = self.close_started_at {
                    let el_ms = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                    let fade_dur = scaled_dur(CLOSE_FADE_MS, scale);
                    let mot_dur = scaled_dur(CLOSE_MOTION_MS, scale);
                    self.opacity = 1.0 - ease_out_quad((el_ms / fade_dur).clamp(0.0, 1.0));
                    self.close_t = ease_in_cubic((el_ms / mot_dur).clamp(0.0, 1.0));
                    if el_ms >= mot_dur.max(fade_dur) || el_ms >= 260.0 {
                        return self.finish_close();
                    }
                } else {
                    return self.finish_close();
                }
            }
        }
        EmojiSurfaceAction::None
    }
}

pub fn view<'a>(state: &'a EmojiPopupState, theme: &ExpdTheme) -> Element<'a, EmojiMessage> {
    let fade_p = state.opacity.clamp(0.0, 1.0);
    let faded = theme.with_opacity(fade_p);
    let c = &faded.colors;

    let active_tone_sample = SKIN_TONES
        .iter()
        .find(|t| t.id == state.results.skin_tone)
        .map(|t| t.sample)
        .unwrap_or("👋");

    // ── Header ──
    let mut header = row![
        vector_icon(IconName::Smile, 16.0, c.primary),
        text("Emoji")
            .size(15)
            .font(theme.font_sans_semibold)
            .color(c.on_surface),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    if state.results.total > 0 {
        header = header.push(
            text(format!("({})", state.results.total))
                .size(10)
                .font(theme.font_mono)
                .color(c.on_surface_variant),
        );
    }

    header = header.push(Space::new().width(Length::Fill));

    if state.badge_until.is_some() {
        let badge_txt = if state.results.has_wtype {
            format!("Inserted {}", state.last_picked_ch)
        } else {
            format!("Copied {}", state.session_buffer)
        };
        let p_bg = c.primary_container;
        let p_fg = c.on_primary_container;
        header = header.push(
            container(
                text(badge_txt)
                    .size(10)
                    .font(theme.font_sans_semibold)
                    .color(p_fg),
            )
            .height(Length::Fixed(22.0))
            .padding(Padding {
                top: 0.0,
                right: 7.0,
                bottom: 0.0,
                left: 7.0,
            })
            .center_y(Length::Fixed(22.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p_bg)),
                border: Border {
                    radius: 11.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }

    // Skin tone trigger button
    let efont = emoji_font();
    let tone_btn = smooth_pill_button(
        row![
            text(active_tone_sample)
                .size(13)
                .font(efont)
                .shaping(text::Shaping::Advanced),
            text(if state.tone_menu_open { "▴" } else { "▾" })
                .size(10)
                .color(if state.tone_menu_open {
                    c.on_primary_container
                } else {
                    c.on_surface_variant
                }),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
        Length::Shrink,
        26.0,
        8.0,
        if state.tone_menu_open {
            c.primary_container
        } else {
            c.surface_container_high
        },
        if state.tone_menu_open {
            c.primary_container
        } else {
            c.surface_container_highest
        },
        EmojiMessage::ToggleToneMenu,
    );
    header = header.push(tone_btn);

    header = header.push(smooth_pill_button(
        vector_icon(IconName::Close, 13.0, c.on_surface_variant),
        Length::Fixed(28.0),
        28.0,
        0.0,
        Color::TRANSPARENT,
        with_alpha(c.on_surface, 0.10),
        EmojiMessage::CloseClicked,
    ));

    // ── Search Pill (height: 40, radius: 20) ──
    let fg_surf = c.on_surface;
    let fg_var = c.on_surface_variant;
    let prim_cont = c.primary_container;
    let search_input = text_input("Search emojis (e.g. fire, laugh, heart)...", &state.query)
        .id(emoji_search_id())
        .size(13)
        .font(theme.font_sans)
        .padding(Padding::from(0.0))
        .width(Length::Fill)
        .on_input(EmojiMessage::QueryChanged)
        .on_submit(EmojiMessage::PickSelected)
        .style(move |_t, _s| text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: fg_var,
            placeholder: fg_var,
            value: fg_surf,
            selection: prim_cont,
        });

    let surf_high = c.surface_container_high;
    let prim = c.primary;
    let search_pill = container(
        row![vector_icon(IconName::Search, 15.0, c.primary), search_input]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(40.0))
    .padding(Padding {
        top: 0.0,
        right: 14.0,
        bottom: 0.0,
        left: 14.0,
    })
    .center_y(Length::Fixed(40.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(surf_high)),
        border: Border {
            color: with_alpha(prim, 0.75),
            width: 1.5,
            radius: 20.0.into(),
        },
        ..Default::default()
    });

    // ── Category Strip (10 equal pill buttons) ──
    let mut cat_row = row![].spacing(2).width(Length::Fill);
    for cat in CATEGORIES {
        let active = state.active_category == cat.id;
        let is_all = cat.id == "all";
        let cat_label = if is_all {
            text(cat.icon)
                .size(10)
                .font(if active {
                    theme.font_sans_bold
                } else {
                    theme.font_sans_medium
                })
                .color(if active {
                    c.on_primary_container
                } else {
                    c.on_surface_variant
                })
        } else {
            text(cat.icon)
                .size(14)
                .font(efont)
                .shaping(text::Shaping::Advanced)
        };
        let btn = smooth_pill_button(
            cat_label,
            Length::Fill,
            30.0,
            0.0,
            if active {
                c.primary_container
            } else {
                Color::TRANSPARENT
            },
            if active {
                c.primary_container
            } else {
                with_alpha(c.on_surface, 0.08)
            },
            EmojiMessage::SelectCategory(cat.id.to_string()),
        );
        cat_row = cat_row.push(btn);
    }

    // ── Virtualized Scrollable Content (RECENT + ALL / Category 8-col grid) ──
    // Only builds rows intersecting the visible scroll viewport (+overscan) so opening,
    // closing, hovering, and scrolling never shape or lay out all ~2,000 emojis per frame.
    const HEADER_H: f32 = 18.0;
    const RECENT_ROW_H: f32 = 40.0;
    const ITEM_ROW_H: f32 = 46.0;
    const OVERSCAN: f32 = 96.0;

    let mut grid_col = column![].spacing(0).width(Length::Fill);
    let show_recent = state.show_recent_section();
    let recent_count = state.recent_count();
    let show_all_header =
        show_recent || (state.active_category != "all" && state.query.trim().is_empty());

    let vis_top = (state.scroll_y - OVERSCAN).max(0.0);
    let vis_bot = state.scroll_y + state.viewport_h.max(240.0) + OVERSCAN;
    let mut cursor_y = 0.0_f32;

    if show_recent {
        grid_col = grid_col.push(
            container(
                text("RECENT")
                    .size(9)
                    .font(theme.font_sans_bold)
                    .color(c.on_surface_variant),
            )
            .height(Length::Fixed(HEADER_H))
            .center_y(Length::Fixed(HEADER_H)),
        );
        cursor_y += HEADER_H;

        let recent_rows = state.results.recent.len().div_ceil(COLS);
        let section_h = recent_rows as f32 * RECENT_ROW_H;
        if cursor_y + section_h < vis_top || cursor_y > vis_bot {
            grid_col = grid_col.push(Space::new().height(Length::Fixed(section_h)));
        } else {
            for (row_i, chunk) in state.results.recent.chunks(COLS).enumerate() {
                let mut r = row![].spacing(0).width(Length::Fill);
                for (col_i, rec) in chunk.iter().enumerate() {
                    let idx = row_i * COLS + col_i;
                    let is_sel = idx == state.selected_idx;
                    let kw = if rec.count > 0 {
                        format!("Used {}× · {}", rec.count, rec.kw)
                    } else {
                        rec.kw.clone()
                    };
                    r = r.push(emoji_cell(
                        &rec.ch,
                        kw,
                        idx,
                        is_sel,
                        RECENT_ROW_H,
                        20,
                        10.0,
                        &faded,
                    ));
                }
                for _ in chunk.len()..COLS {
                    r = r.push(
                        Space::new()
                            .width(Length::Fill)
                            .height(Length::Fixed(RECENT_ROW_H)),
                    );
                }
                grid_col = grid_col.push(r);
            }
        }
        grid_col = grid_col.push(Space::new().height(Length::Fixed(4.0)));
        cursor_y += section_h + 4.0;
    }

    if show_all_header {
        let sec_label = if state.active_category == "all" {
            "ALL".to_string()
        } else {
            state.active_category.to_ascii_uppercase()
        };
        grid_col = grid_col.push(
            container(
                text(sec_label)
                    .size(9)
                    .font(theme.font_sans_bold)
                    .color(c.on_surface_variant),
            )
            .height(Length::Fixed(HEADER_H))
            .center_y(Length::Fixed(HEADER_H)),
        );
        cursor_y += HEADER_H;
    }

    if state.results.items.is_empty() {
        grid_col = grid_col.push(
            container(
                text("No matching emojis")
                    .size(12)
                    .color(c.on_surface_variant),
            )
            .width(Length::Fill)
            .height(Length::Fixed(100.0))
            .center_x(Length::Fill)
            .center_y(Length::Fixed(100.0)),
        );
    } else {
        let total_rows = state.results.items.len().div_ceil(COLS);
        let first_row = (((vis_top - cursor_y).max(0.0) / ITEM_ROW_H).floor() as usize)
            .min(total_rows);
        let last_row = (((vis_bot - cursor_y).max(0.0) / ITEM_ROW_H).ceil() as usize)
            .min(total_rows);

        if first_row > 0 {
            grid_col = grid_col.push(Space::new().height(Length::Fixed(
                first_row as f32 * ITEM_ROW_H,
            )));
        }

        for row_i in first_row..last_row {
            let start = row_i * COLS;
            let end = (start + COLS).min(state.results.items.len());
            let chunk = &state.results.items[start..end];
            let mut r = row![].spacing(0).width(Length::Fill);
            for (col_i, item) in chunk.iter().enumerate() {
                let idx = recent_count + start + col_i;
                let is_sel = idx == state.selected_idx;
                r = r.push(emoji_cell(
                    &item.ch,
                    item.kw.clone(),
                    idx,
                    is_sel,
                    ITEM_ROW_H,
                    22,
                    12.0,
                    &faded,
                ));
            }
            for _ in chunk.len()..COLS {
                r = r.push(
                    Space::new()
                        .width(Length::Fill)
                        .height(Length::Fixed(ITEM_ROW_H)),
                );
            }
            grid_col = grid_col.push(r);
        }

        if last_row < total_rows {
            grid_col = grid_col.push(Space::new().height(Length::Fixed(
                (total_rows - last_row) as f32 * ITEM_ROW_H,
            )));
        }
    }

    let grid_scroll = scrollable(grid_col)
        .id(emoji_scroll_id())
        .width(Length::Fill)
        .height(Length::Fill)
        .on_scroll(|vp| EmojiMessage::Scrolled {
            offset_y: vp.absolute_offset().y,
            viewport_h: vp.bounds().height,
        })
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(5).scroller_width(5),
        ));

    // ── Preview Footer ──
    let (preview_ch, preview_kw) = if !state.hovered_ch.is_empty() {
        (state.hovered_ch.clone(), state.hovered_kw.clone())
    } else if let Some((ch, kw, cnt)) = state.selected_emoji() {
        let full_kw = if cnt > 0 {
            format!("Used {cnt}× · {kw}")
        } else {
            kw
        };
        (ch, full_kw)
    } else {
        (
            String::new(),
            if state.results.has_wtype {
                "Click or press Enter to insert".to_string()
            } else {
                "Click or press Enter to copy".to_string()
            },
        )
    };

    let footer = row![
        text(preview_ch)
            .size(15)
            .font(efont)
            .shaping(text::Shaping::Advanced),
        text(preview_kw)
            .size(11)
            .color(c.on_surface_variant)
            .width(Length::Fill)
            .wrapping(text::Wrapping::None)
            .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1))),
        text("Esc to close")
            .size(9)
            .font(theme.font_mono)
            .color(with_alpha(c.on_surface_variant, 0.7)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .height(Length::Fixed(24.0));

    let main_col = column![header, search_pill, cat_row, grid_scroll, footer]
        .spacing(10)
        .padding(Padding::from(16.0))
        .width(Length::Fill)
        .height(Length::Fill);

    let tone_p = state.tone_menu_spring.value().clamp(0.0, 1.15);
    let tone_visible = state.tone_menu_open || tone_p > 0.01;
    let card_content: Element<'a, EmojiMessage> = if tone_visible {
        let tone_op = tone_p.clamp(0.0, 1.0);
        let tone_theme = theme.with_opacity(fade_p * tone_op);
        let tc = &tone_theme.colors;
        let mut tone_col = column![].spacing(2).width(Length::Fill);
        for opt in SKIN_TONES {
            let sel = state.results.skin_tone == opt.id;
            let mut r = row![
                text(opt.sample)
                    .size(15)
                    .font(efont)
                    .shaping(text::Shaping::Advanced),
                text(opt.label)
                    .size(11)
                    .font(if sel {
                        theme.font_sans_semibold
                    } else {
                        theme.font_sans
                    })
                    .color(if sel {
                        tc.on_primary_container
                    } else {
                        tc.on_surface
                    })
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            if sel {
                r = r.push(vector_icon(IconName::Check, 11.0, tc.on_primary_container));
            }
            tone_col = tone_col.push(smooth_rounded_button(
                r,
                Length::Fill,
                30.0,
                10.0,
                10.0,
                if sel {
                    tc.primary_container
                } else {
                    Color::TRANSPARENT
                },
                if sel {
                    tc.primary_container
                } else {
                    with_alpha(tc.on_surface, 0.08)
                },
                EmojiMessage::SetSkinTone(opt.id.to_string()),
            ));
        }

        let menu_bg = tc.surface_container_highest;
        let menu_border = tc.glass_border();
        let tone_menu = container(tone_col)
            .width(Length::Fixed(158.0))
            .padding(Padding::from(6.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(menu_bg)),
                border: Border {
                    color: menu_border,
                    width: 1.0,
                    radius: 16.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(Color::BLACK, 0.25 * fade_p * tone_op),
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: 16.0,
                },
                ..Default::default()
            });

        let animated_menu = Element::new(ToneDropdownPop {
            content: tone_menu.into(),
            scale: 0.88 + 0.12 * tone_p,
            dy: -6.0 * (1.0 - tone_p.clamp(0.0, 1.0)),
        });

        let positioned_menu = container(animated_menu)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 48.0,
                right: 44.0,
                bottom: 0.0,
                left: 0.0,
            })
            .align_x(iced::alignment::Horizontal::Right)
            .align_y(iced::alignment::Vertical::Top);

        if state.tone_menu_open {
            let dismiss_backdrop = mouse_area(
                Space::new().width(Length::Fill).height(Length::Fill),
            )
            .on_press(EmojiMessage::CloseToneMenu);
            stack![main_col, dismiss_backdrop, positioned_menu]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            stack![main_col, positioned_menu]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        }
    } else {
        main_col.into()
    };

    let bg = c.glass_surface_high();
    let border_col = c.glass_border();
    let card = container(card_content)
        .width(Length::Fixed(CARD_W))
        .height(Length::Fixed(CARD_H))
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border_col,
                width: 1.0,
                radius: 26.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(Color::BLACK, 0.30 * fade_p),
                offset: Vector::new(0.0, 10.0),
                blur_radius: 26.0,
            },
            ..Default::default()
        });

    let (scale, dy) = if state.phase == EmojiPhase::Closing {
        let t = state.close_t;
        (1.0 - 0.10 * t, 12.0 * t)
    } else {
        let p = state.open_spring.value().clamp(0.0, 1.15);
        (0.90 + 0.10 * p, 14.0 * (1.0 - p))
    };

    Element::new(EmojiHost {
        card: card.into(),
        drag_off_x: state.drag_off_x,
        drag_off_y: state.drag_off_y,
        awaiting_surface_map: state.awaiting_surface_map,
        scale,
        dy,
        fade_p,
    })
}

fn emoji_cell<'a>(
    ch: &str,
    kw: String,
    combined_idx: usize,
    is_sel: bool,
    cell_h: f32,
    font_px: u32,
    radius: f32,
    theme: &ExpdTheme,
) -> Element<'a, EmojiMessage> {
    let c = &theme.colors;
    let bg = if is_sel {
        c.primary_container
    } else {
        Color::TRANSPARENT
    };
    let ch_owned = ch.to_string();
    let ch_click = ch_owned.clone();
    let cell = container(
        text(ch_owned.clone())
            .size(font_px as f32)
            .font(emoji_font())
            .shaping(text::Shaping::Advanced),
    )
        .width(Length::Fill)
        .height(Length::Fixed(cell_h - 4.0))
        .center_x(Length::Fill)
        .center_y(Length::Fixed(cell_h - 4.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        });

    container(
        mouse_area(cell)
            .on_enter(EmojiMessage::HoverCell {
                combined_idx,
                ch: ch_owned,
                kw,
            })
            .on_press(EmojiMessage::PickEmoji(ch_click))
            .interaction(mouse::Interaction::Pointer),
    )
    .width(Length::Fill)
    .height(Length::Fixed(cell_h))
    .padding(Padding::from(2.0))
    .into()
}

struct ToneDropdownPop<'a> {
    content: Element<'a, EmojiMessage>,
    scale: f32,
    dy: f32,
}

impl<'a> Widget<EmojiMessage, iced::Theme, iced::Renderer> for ToneDropdownPop<'a> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let child = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let sz = child.size();
        Node::with_children(sz, vec![child])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, EmojiMessage>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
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
        self.content.as_widget().mouse_interaction(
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
        self.content.as_widget_mut().operate(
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

        let child_layout = layout.children().next().unwrap();
        let b = child_layout.bounds();
        let scale = self.scale.clamp(0.84, 1.06);
        let dy = self.dy;

        if (scale - 1.0).abs() > 0.002 || dy.abs() > 0.1 {
            let pivot_x = b.x + b.width;
            let pivot_y = b.y;
            let tx = Transformation::translate(pivot_x, pivot_y + dy)
                * Transformation::scale(scale)
                * Transformation::translate(-pivot_x, -pivot_y);
            renderer.with_transformation(tx, |renderer| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    viewport,
                );
            });
        } else {
            self.content.as_widget().draw(
                &tree.children[0],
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

#[derive(Default)]
struct EmojiHostState {
    notified_configured: bool,
    dragging_header: bool,
    last_drag_pos: Point,
}

struct EmojiHost<'a> {
    card: Element<'a, EmojiMessage>,
    drag_off_x: f32,
    drag_off_y: f32,
    awaiting_surface_map: bool,
    scale: f32,
    dy: f32,
    fade_p: f32,
}

impl<'a> Widget<EmojiMessage, iced::Theme, iced::Renderer> for EmojiHost<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<EmojiHostState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(EmojiHostState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.card)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.card));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let vp = limits.max();
        let card_limits = Limits::new(Size::ZERO, vp);
        let mut card_node =
            self.card
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &card_limits);
        let sz = card_node.size();
        let cx = ((vp.width - sz.width) * 0.5 + self.drag_off_x)
            .clamp(12.0, (vp.width - sz.width - 12.0).max(12.0));
        let cy = ((vp.height - sz.height) * 0.5 + self.drag_off_y)
            .clamp(12.0, (vp.height - sz.height - 12.0).max(12.0));
        card_node.move_to_mut(Point::new(cx, cy));
        Node::with_children(vp, vec![card_node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, EmojiMessage>,
        viewport: &Rectangle,
    ) {
        let card_layout = layout.children().next().unwrap();
        let card_bounds = card_layout.bounds();
        let state = tree.state.downcast_mut::<EmojiHostState>();

        // Header drag-to-move (left portion of top 44px strip, leaving buttons right-aligned interactive)
        let header_drag_rect = Rectangle {
            x: card_bounds.x,
            y: card_bounds.y,
            width: (card_bounds.width - 140.0).max(80.0),
            height: 44.0,
        };

        if state.dragging_header {
            match event {
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    let dx = position.x - state.last_drag_pos.x;
                    let dy = position.y - state.last_drag_pos.y;
                    state.last_drag_pos = *position;
                    shell.publish(EmojiMessage::DragDelta(dx, dy));
                    shell.capture_event();
                    return;
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    state.dragging_header = false;
                    shell.capture_event();
                    return;
                }
                _ => {}
            }
        }

        if let Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left | mouse::Button::Right,
        )) = event
            && !cursor.is_over(card_bounds)
            && cursor.position().is_some()
        {
            shell.publish(EmojiMessage::BackdropClicked);
            shell.capture_event();
            return;
        }

        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event
            && let Some(pos) = cursor.position()
            && header_drag_rect.contains(pos)
        {
            state.dragging_header = true;
            state.last_drag_pos = pos;
            shell.capture_event();
            return;
        }

        self.card.as_widget_mut().update(
            &mut tree.children[0],
            event,
            card_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let state = tree.state.downcast_mut::<EmojiHostState>();
        if self.awaiting_surface_map
            && !state.notified_configured
            && layout.bounds().width > 100.0
            && matches!(
                event,
                Event::Window(
                    iced::window::Event::Opened { .. }
                        | iced::window::Event::Resized(_)
                        | iced::window::Event::RedrawRequested(_)
                )
            )
        {
            state.notified_configured = true;
            shell.publish(EmojiMessage::SurfaceConfigured);
            shell.request_redraw();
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
        let state = tree.state.downcast_ref::<EmojiHostState>();
        if state.dragging_header {
            return mouse::Interaction::Grabbing;
        }
        let card_layout = layout.children().next().unwrap();
        if cursor.is_over(card_layout.bounds()) {
            self.card.as_widget().mouse_interaction(
                &tree.children[0],
                card_layout,
                cursor,
                viewport,
                renderer,
            )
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
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.card.as_widget_mut().operate(
                &mut tree.children[0],
                layout.children().next().unwrap(),
                renderer,
                operation,
            );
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

        if self.fade_p <= 0.01 {
            return;
        }
        let card_layout = layout.children().next().unwrap();
        let b = card_layout.bounds();
        let scale = self.scale.clamp(0.84, 1.08);
        let dy = self.dy;

        if (scale - 1.0).abs() > 0.002 || dy.abs() > 0.15 {
            let pivot_x = b.center_x();
            let pivot_y = b.center_y();
            let tx = Transformation::translate(pivot_x, pivot_y + dy)
                * Transformation::scale(scale)
                * Transformation::translate(-pivot_x, -pivot_y);
            renderer.with_transformation(tx, |renderer| {
                self.card.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    card_layout,
                    cursor,
                    viewport,
                );
            });
        } else {
            self.card.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                card_layout,
                cursor,
                viewport,
            );
        }
    }
}
