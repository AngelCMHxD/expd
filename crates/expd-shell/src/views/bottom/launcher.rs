//! Adaptive Expressive Hub + Spotlight/Raycast Hybrid App Launcher matching `v2.1.0`
//! `LauncherContent.qml` + `LauncherHelpers.js`.
//!
//! Features:
//! - Pill search bar (`height: 46`, `radius: 23`) with dynamic mode badge (`BANG`/`CALC`/`RUN`/`WEB`)
//! - Smoothly collapsible category filter chip bar (`All`, `Pinned`, + dynamic XDG categories)
//! - 3 views: Browse Grid (6 cols, `88px` cells, `42×42` icons, pinned dot, marquee label),
//!   Browse List (`Tab` toggles Grid <-> List), and Search Results (fuzzy character highlight,
//!   live Rust `=math` calculator card, `!bang` URL & suggestions, `>cmd` shell/terminal,
//!   `?web` search, fuzzy apps + all 16 system commands)
//! - Right-click on any app cell/row opens M3E `ContextMenu` (`New Window`, `Pin`/`Unpin`)
//! - Animated rounded footer bar with contextual shortcuts + 4 quick action icon buttons

use expd_core::config::ShellConfig;
use expd_core::desktop::{AppCatalog, DesktopApp, initial_for_name};
use expd_core::runtime::LauncherEvalResult;
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::transform::AnchorHover;
use expd_ui::widgets::marquee::MarqueeText;
use expd_ui::widgets::tile::smooth_pill_button;
use iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use iced::widget::{
    Id, Image, Space, Svg, column, container, mouse_area, rich_text, row, scrollable, span, stack,
    text, text_input,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, mouse};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

pub const GRID_COLS: usize = 6;

pub fn launcher_search_id() -> Id {
    Id::new("expd-launcher-search-input")
}

pub fn launcher_scroll_id() -> Id {
    Id::new("expd-launcher-scroll")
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
    Noop,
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
        }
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
        self.rebuild_all(apps, cfg);
    }

    pub fn ensure_selected_visible(&mut self) -> Option<f32> {
        if self.is_search_mode() {
            return None;
        }
        let (row_top, row_h) = if self.list_view_mode {
            (self.selected_idx as f32 * 52.0, 52.0)
        } else {
            ((self.selected_idx / GRID_COLS) as f32 * 88.0, 88.0)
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
        self.rebuild_browse(apps, cfg);
        if self.is_search_mode() {
            self.rebuild_search(apps, cfg);
        } else {
            self.search_items.clear();
        }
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
                return ra.cmp(&rb).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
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

        self.browse_items = filtered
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
            self.selected_idx = 0;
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
            self.search_items = rows;
            self.selected_idx = 0;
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
            self.search_items = rows;
            self.selected_idx = 0;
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
                self.search_items = rows;
                self.selected_idx = 0;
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
            self.search_items = rows;
            self.selected_idx = 0;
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
            if !rows.is_empty() {
                self.search_items = rows;
                self.selected_idx = 0;
                return;
            }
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

        self.search_items = rows;
        self.selected_idx = 0;
    }

    pub fn move_selection_vertical(&mut self, delta: i32) {
        let len = self.active_list().len();
        if len == 0 {
            self.selected_idx = 0;
            return;
        }
        let step = if !self.is_search_mode() && !self.list_view_mode {
            GRID_COLS as i32
        } else {
            1
        };
        let next = (self.selected_idx as i32 + delta * step).clamp(0, (len - 1) as i32);
        self.selected_idx = next as usize;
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
    let mut score = 0.0f32;
    let mut last_idx: isize = -2;
    let mut indices = Vec::with_capacity(n.len());
    for (ti, &tc) in t.iter().enumerate() {
        if qi < n.len() && tc == n[qi] {
            indices.push(ti);
            score += 10.0;
            if ti as isize == last_idx + 1 {
                score += 8.0;
            }
            if ti == 0 || matches!(t[ti - 1], ' ' | '-' | '_' | '.') {
                score += 12.0;
            }
            last_idx = ti as isize;
            qi += 1;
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
    apps: &AppCatalog,
    icon_cache: &RefCell<AppIconCache>,
    theme: &ExpdTheme,
) -> Element<'a, LauncherMessage> {
    let icon_name = apps.icon_for_app_id(app_id);
    let resolved = icon_name
        .as_deref()
        .map(|n| icon_cache.borrow_mut().resolve(n))
        .unwrap_or(ResolvedIcon::Missing);
    match resolved {
        ResolvedIcon::Raster(h) => Image::new(h)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into(),
        ResolvedIcon::Svg(h) => Svg::new(h)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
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
    let is_search = state.is_search_mode();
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

    // ── 2. Category Filter Bar (hidden while searching) ──
    let mut main_col = column![search_bar].spacing(12).width(Length::Fill).height(Length::Fill);

    if !is_search {
        let mut cat_row = row![].spacing(6).align_y(Alignment::Center);
        for cat in &state.categories {
            let sel = state.active_category == *cat;
            let btn = smooth_pill_button(
                text(cat.as_str())
                    .size(11)
                    .font(if sel {
                        theme.font_sans_semibold
                    } else {
                        theme.font_sans_medium
                    })
                    .color(if sel {
                        c.on_primary_container
                    } else {
                        c.on_surface_variant
                    }),
                Length::Shrink,
                28.0,
                11.0,
                if sel {
                    c.primary_container
                } else {
                    c.surface_container_high
                },
                if sel {
                    c.primary_container
                } else {
                    c.surface_container_highest
                },
                LauncherMessage::SelectCategory(cat.clone()),
            );
            cat_row = cat_row.push(btn);
        }

        let cat_scroll = scrollable(cat_row)
            .width(Length::Fill)
            .height(Length::Fixed(30.0))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::hidden(),
            ));
        main_col = main_col.push(cat_scroll);
    }

    // ── 3. Main Content Area (Browse Grid / Browse List / Search Results) ──
    let content: Element<'a, LauncherMessage> = if is_search {
        view_search_results(state, apps, icon_cache, theme)
    } else if state.list_view_mode {
        view_browse_list(state, apps, icon_cache, theme)
    } else {
        view_browse_grid(state, apps, icon_cache, theme)
    };
    main_col = main_col.push(
        container(content)
            .width(Length::Fill)
            .height(Length::Fill),
    );

    // ── 4. Footer Bar (height: 32, radius: 12) ──
    let hint = if is_search {
        "↵ Run / Open   ·   ↑↓ Navigate   ·   Esc Clear"
    } else if state.list_view_mode {
        "↵ Launch   ·   Tab Grid   ·   Right-click Menu"
    } else {
        "↵ Launch   ·   Tab List   ·   Right-click Menu"
    };

    let quick_actions = row![
        smooth_pill_button(
            vector_icon(IconName::Wallpaper, 13.0, c.on_surface_variant),
            Length::Fixed(24.0),
            24.0,
            0.0,
            Color::TRANSPARENT,
            c.surface_container_highest,
            LauncherMessage::QuickCommand("cmd:wallpapers".into()),
        ),
        smooth_pill_button(
            vector_icon(IconName::Settings, 13.0, c.on_surface_variant),
            Length::Fixed(24.0),
            24.0,
            0.0,
            Color::TRANSPARENT,
            c.surface_container_highest,
            LauncherMessage::QuickCommand("cmd:settings".into()),
        ),
        smooth_pill_button(
            vector_icon(IconName::Lock, 13.0, c.on_surface_variant),
            Length::Fixed(24.0),
            24.0,
            0.0,
            Color::TRANSPARENT,
            c.surface_container_highest,
            LauncherMessage::QuickCommand("cmd:lock".into()),
        ),
        smooth_pill_button(
            vector_icon(IconName::Power, 13.0, c.on_surface_variant),
            Length::Fixed(24.0),
            24.0,
            0.0,
            Color::TRANSPARENT,
            c.surface_container_highest,
            LauncherMessage::QuickCommand("cmd:session".into()),
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let footer_bg = with_alpha(c.surface_container_high, 0.6);
    let footer = container(
        row![
            text(hint)
                .size(11)
                .font(theme.font_sans)
                .color(c.on_surface_variant),
            Space::new().width(Length::Fill),
            quick_actions,
        ]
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

fn view_browse_grid<'a>(
    state: &'a LauncherState,
    apps: &'a AppCatalog,
    icon_cache: &'a RefCell<AppIconCache>,
    theme: &ExpdTheme,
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

    // Virtualized 6-column browse grid: only build visible rows (+overscan) and only wrap
    // the currently selected item in `MarqueeText` (avoiding 100+ extra GPU clip layers per frame).
    const ROW_H: f32 = 88.0; // 84px card + 4px vertical gap
    const OVERSCAN: f32 = 176.0;
    let total_rows = state.browse_items.len().div_ceil(GRID_COLS);
    let vis_top = (state.scroll_y - OVERSCAN).max(0.0);
    let vis_bot = state.scroll_y + state.viewport_h.max(320.0) + OVERSCAN;
    let first_row = ((vis_top / ROW_H).floor() as usize).min(total_rows);
    let last_row = ((vis_bot / ROW_H).ceil() as usize).min(total_rows);

    let mut rows_col = column![].spacing(0).width(Length::Fill);
    if first_row > 0 {
        rows_col = rows_col.push(Space::new().height(Length::Fixed(first_row as f32 * ROW_H)));
    }

    for row_idx in first_row..last_row {
        let start = row_idx * GRID_COLS;
        let end = (start + GRID_COLS).min(state.browse_items.len());
        let chunk = &state.browse_items[start..end];
        let mut r = row![].spacing(4).width(Length::Fill);
        for (col_idx, item) in chunk.iter().enumerate() {
            let idx = start + col_idx;
            let sel = idx == state.selected_idx;
            let icon = app_icon_widget(
                &item.item_id,
                &item.title,
                42.0,
                12.0,
                19.0,
                sel,
                apps,
                icon_cache,
                theme,
            );
            let fg = if sel {
                c.on_primary_container
            } else {
                c.on_surface
            };
            let label: Element<'a, LauncherMessage> = if sel {
                MarqueeText::new(
                    text(item.title.clone())
                        .size(11)
                        .font(theme.font_sans_medium)
                        .color(fg)
                        .wrapping(text::Wrapping::None),
                    92.0,
                    true,
                )
                .into()
            } else {
                text(item.title.as_str())
                    .size(11)
                    .font(theme.font_sans_medium)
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

            let card_inner: Element<'a, LauncherMessage> = if item.pinned {
                let dot_col = if sel {
                    c.on_primary_container
                } else {
                    c.primary
                };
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
            };

            let bg = if sel {
                with_alpha(c.primary_container, 0.85)
            } else {
                Color::TRANSPARENT
            };
            let card = container(card_inner)
                .width(Length::Fill)
                .height(Length::Fixed(84.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(bg)),
                    border: Border {
                        radius: 14.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });

            let app_id = item.item_id.clone();
            let pinned = item.pinned;
            let interactive = AnchorHover::new(
                mouse_area(card)
                    .on_press(LauncherMessage::ActivateIndex {
                        index: idx,
                        shift: false,
                    })
                    .interaction(mouse::Interaction::Pointer),
                move |_| LauncherMessage::HoverIndex(idx),
                LauncherMessage::Noop,
            )
            .on_right_press(move |ax| LauncherMessage::AppRightClicked {
                app_id: app_id.clone(),
                pinned,
                anchor_x: ax,
            });

            r = r.push(container(interactive).width(Length::Fill));
        }
        for _ in chunk.len()..GRID_COLS {
            r = r.push(Space::new().width(Length::Fill).height(Length::Fixed(84.0)));
        }
        rows_col = rows_col.push(
            container(r)
                .width(Length::Fill)
                .height(Length::Fixed(ROW_H))
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 4.0,
                    left: 0.0,
                }),
        );
    }

    if last_row < total_rows {
        rows_col = rows_col.push(Space::new().height(Length::Fixed(
            (total_rows - last_row) as f32 * ROW_H,
        )));
    }

    scrollable(rows_col)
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

fn view_browse_list<'a>(
    state: &'a LauncherState,
    apps: &'a AppCatalog,
    icon_cache: &'a RefCell<AppIconCache>,
    theme: &ExpdTheme,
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

    const ROW_H: f32 = 52.0; // 48px card + 4px vertical gap
    const OVERSCAN: f32 = 104.0;
    let total = state.browse_items.len();
    let vis_top = (state.scroll_y - OVERSCAN).max(0.0);
    let vis_bot = state.scroll_y + state.viewport_h.max(320.0) + OVERSCAN;
    let first_idx = ((vis_top / ROW_H).floor() as usize).min(total);
    let last_idx = ((vis_bot / ROW_H).ceil() as usize).min(total);

    let mut list_col = column![].spacing(0).width(Length::Fill);
    if first_idx > 0 {
        list_col = list_col.push(Space::new().height(Length::Fixed(first_idx as f32 * ROW_H)));
    }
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
            with_alpha(c.on_primary_container, 0.8)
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
            let badge_bg = with_alpha(c.surface_container_highest, 0.8);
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

        let bg = if sel {
            with_alpha(c.primary_container, 0.85)
        } else {
            Color::TRANSPARENT
        };
        let card = container(r)
            .width(Length::Fill)
            .height(Length::Fixed(48.0))
            .padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            })
            .center_y(Length::Fixed(48.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    radius: 14.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

        let app_id = item.item_id.clone();
        let pinned = item.pinned;
        let interactive = AnchorHover::new(
            mouse_area(card)
                .on_press(LauncherMessage::ActivateIndex {
                    index: idx,
                    shift: false,
                })
                .interaction(mouse::Interaction::Pointer),
            move |_| LauncherMessage::HoverIndex(idx),
            LauncherMessage::Noop,
        )
        .on_right_press(move |ax| LauncherMessage::AppRightClicked {
            app_id: app_id.clone(),
            pinned,
            anchor_x: ax,
        });

        list_col = list_col.push(
            container(interactive)
                .width(Length::Fill)
                .height(Length::Fixed(ROW_H))
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 4.0,
                    left: 0.0,
                }),
        );
    }

    if last_idx < total {
        list_col = list_col.push(Space::new().height(Length::Fixed(
            (total - last_idx) as f32 * ROW_H,
        )));
    }

    scrollable(list_col)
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

fn view_search_results<'a>(
    state: &'a LauncherState,
    apps: &'a AppCatalog,
    icon_cache: &'a RefCell<AppIconCache>,
    theme: &ExpdTheme,
) -> Element<'a, LauncherMessage> {
    let c = &theme.colors;
    if state.search_items.is_empty() {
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

    let mut list_col = column![].spacing(4).width(Length::Fill);
    for (idx, item) in state.search_items.iter().enumerate() {
        let sel = idx == state.selected_idx;
        let is_calc = item.kind == LauncherRowKind::Calc;
        let row_h = if is_calc { 58.0 } else { 50.0 };

        let icon: Element<'a, LauncherMessage> = if item.kind == LauncherRowKind::App {
            app_icon_widget(
                &item.item_id,
                &item.title,
                32.0,
                10.0,
                15.0,
                sel,
                apps,
                icon_cache,
                theme,
            )
        } else {
            let ic_bg = if sel {
                with_alpha(c.on_primary_container, 0.14)
            } else {
                c.surface_container_highest
            };
            let ic_fg = if sel {
                c.on_primary_container
            } else {
                c.primary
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

        let title_col = if sel {
            c.on_primary_container
        } else {
            c.on_surface
        };
        let sub_col = if sel {
            with_alpha(c.on_primary_container, 0.8)
        } else {
            c.on_surface_variant
        };

        let title_el: Element<'a, LauncherMessage> = if is_calc {
            text(item.title.as_str())
                .size(16)
                .font(theme.font_sans_bold)
                .color(title_col)
                .wrapping(text::Wrapping::None)
                .into()
        } else {
            highlighted_title(&item.title, &item.match_indices, title_col, c.primary, theme)
        };

        let mut text_col = column![title_el].spacing(1).width(Length::Fill);
        if !item.subtitle.is_empty() {
            text_col = text_col.push(
                text(item.subtitle.as_str())
                    .size(11)
                    .color(sub_col)
                    .wrapping(text::Wrapping::None)
                    .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1))),
            );
        }

        let badge_bg = if sel {
            with_alpha(c.primary, 0.22)
        } else {
            with_alpha(c.surface_container_highest, 0.85)
        };
        let badge_fg = if sel {
            c.on_primary_container
        } else {
            c.on_surface_variant
        };

        let badge = container(
            text(item.badge.as_str())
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

        let bg = if sel {
            with_alpha(c.primary_container, 0.9)
        } else if is_calc {
            with_alpha(c.surface_container_high, 0.9)
        } else {
            Color::TRANSPARENT
        };
        let border_col = if is_calc {
            with_alpha(c.primary, 0.35)
        } else {
            Color::TRANSPARENT
        };

        let card = container(
            row![icon, text_col, badge]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fixed(row_h))
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        })
        .center_y(Length::Fixed(row_h))
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border_col,
                width: if is_calc { 1.0 } else { 0.0 },
                radius: 14.0.into(),
            },
            ..Default::default()
        });

        let clickable = mouse_area(card)
            .on_enter(LauncherMessage::HoverIndex(idx))
            .on_press(LauncherMessage::ActivateIndex {
                index: idx,
                shift: false,
            })
            .interaction(mouse::Interaction::Pointer);

        let entry: Element<'a, LauncherMessage> = if item.kind == LauncherRowKind::App {
            let app_id = item.item_id.clone();
            let pinned = item.pinned;
            AnchorHover::new(
                clickable,
                move |_| LauncherMessage::HoverIndex(idx),
                LauncherMessage::Noop,
            )
            .on_right_press(move |ax| LauncherMessage::AppRightClicked {
                app_id: app_id.clone(),
                pinned,
                anchor_x: ax,
            })
            .into()
        } else {
            clickable.into()
        };

        list_col = list_col.push(entry);
    }

    scrollable(list_col)
        .id(launcher_scroll_id())
        .width(Length::Fill)
        .height(Length::Fill)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(5).scroller_width(5),
        ))
        .into()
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
