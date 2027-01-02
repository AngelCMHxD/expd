//! Reusable M3 Expressive Morphing Context Menu matching `v2.1.0` `ContextMenu.qml`.
//!
//! Used by:
//! - TopBar System Tray icons (DBusMenu with nested submenus, checkmarks/radio dots, XDG icons)
//! - BottomDock & Launcher app icons (Launch, Pin/Unpin, Close windows)
//! - Desktop right-click menu (pointer-anchored, edge-flipping)
//!
//! Features:
//! - Lazy Wayland overlay surface (`0 MB` GPU when closed)
//! - Configured-frame synced pop-in (`scale 0.88 -> 1.0`, `y ±8 -> 0`, `opacity 0 -> 1`)
//! - Smooth morphing (`x`, `y`, `height`) + directional horizontal slide (`200ms OutCubic`) when
//!   right-clicking another item while already open or navigating nested submenus
//! - Keyboard `Escape` pops submenus or closes; `260ms` DPMS close guard failsafe

use expd_core::tray::TrayMenuEntry;
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, SPATIAL_DEFAULT, Spring, SpringPreset};
use expd_ui::theme::{ExpdTheme, lerp_color, with_alpha};
use expd_ui::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{Image, Space, Svg, column, container, scrollable, text};
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size,
    Transformation, Vector, mouse, window,
};
use std::cell::RefCell;
use std::time::{Duration, Instant};

const MENU_WIDTH: f32 = 232.0;
const CARD_PAD: f32 = 6.0;
const ROW_H: f32 = 34.0;
const SEP_H: f32 = 9.0;
const ITEM_GAP: f32 = 2.0;

const POP_SPRING: SpringPreset = SpringPreset {
    stiffness: 520.0,
    damping: 24.5,
};
const OPEN_FADE_MS: f32 = 60.0;
const CLOSE_FADE_MS: f32 = 100.0;
const CLOSE_MOTION_MS: f32 = 110.0;
const SLIDE_MS: f32 = 200.0;

#[inline]
fn ease_out_quad(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u
}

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
fn scaled_dur(ms: f32, scale: MotionScale) -> f32 {
    if scale.reduce_motion {
        1.0
    } else {
        (ms / scale.speed.clamp(0.25, 4.0)).max(1.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextMenuKind {
    Tray { service: String, menu_path: String },
    Custom,
}

#[derive(Debug, Clone)]
pub struct ContextMenuItem {
    pub id: i32,
    pub action_id: String,
    pub app_id: String,
    pub win_ids: Vec<String>,
    pub label: String,
    pub icon: Option<IconName>,
    pub icon_name: String,
    pub enabled: bool,
    pub is_separator: bool,
    pub checked: bool,
    pub is_radio: bool,
    pub danger: bool,
    pub children: Vec<ContextMenuItem>,
}

impl ContextMenuItem {
    pub fn from_tray_entries(entries: &[TrayMenuEntry]) -> Vec<Self> {
        let mut out = Vec::new();
        for e in entries {
            if !e.visible {
                continue;
            }
            if e.is_separator {
                // Avoid leading or consecutive duplicate separators
                if out.is_empty() || out.last().is_some_and(|p: &Self| p.is_separator) {
                    continue;
                }
                out.push(Self {
                    id: e.id,
                    action_id: String::new(),
                    app_id: String::new(),
                    win_ids: Vec::new(),
                    label: String::new(),
                    icon: None,
                    icon_name: String::new(),
                    enabled: false,
                    is_separator: true,
                    checked: false,
                    is_radio: false,
                    danger: false,
                    children: Vec::new(),
                });
                continue;
            }
            let children = Self::from_tray_entries(&e.children);
            out.push(Self {
                id: e.id,
                action_id: String::new(),
                app_id: String::new(),
                win_ids: Vec::new(),
                label: e.label.replace('_', "").replace('&', ""),
                icon: None,
                icon_name: e.icon_name.clone(),
                enabled: e.enabled,
                is_separator: false,
                checked: e.toggle_state == 1,
                is_radio: e.toggle_type == "radio",
                danger: false,
                children,
            });
        }
        // Strip trailing separator
        while out.last().is_some_and(|p| p.is_separator) {
            out.pop();
        }
        out
    }

    #[allow(dead_code)]
    pub fn separator() -> Self {
        Self {
            id: 0,
            action_id: String::new(),
            app_id: String::new(),
            win_ids: Vec::new(),
            label: String::new(),
            icon: None,
            icon_name: String::new(),
            enabled: false,
            is_separator: true,
            checked: false,
            is_radio: false,
            danger: false,
            children: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ContextMenuRequest {
    pub kind: ContextMenuKind,
    pub items: Vec<ContextMenuItem>,
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub point_mode: bool,
    pub from_bottom: bool,
    pub output_key: Option<u32>,
}

#[derive(Debug, Clone)]
pub enum ContextMenuMessage {
    SurfaceConfigured,
    BackdropClicked,
    ClickItem(usize),
    PopSubmenu,
}

#[derive(Debug, Clone)]
pub enum ContextMenuSurfaceAction {
    None,
    Open {
        output_key: Option<u32>,
        from_bottom: bool,
        point_mode: bool,
    },
    Reopen {
        close_id: window::Id,
        output_key: Option<u32>,
        from_bottom: bool,
        point_mode: bool,
    },
    Close(window::Id),
}

#[derive(Debug, Clone)]
pub enum ContextMenuTrigger {
    TrayItem {
        service: String,
        menu_path: String,
        id: i32,
    },
    Custom(ContextMenuItem),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAnimPhase {
    Hidden,
    AwaitingConfigure,
    Open,
    Closing,
}

pub struct ContextMenuState {
    pub surface_id: Option<window::Id>,
    pub output_key: Option<u32>,
    pub kind: ContextMenuKind,
    pub root_items: Vec<ContextMenuItem>,
    pub menu_stack: Vec<Vec<ContextMenuItem>>,
    pub outgoing_items: Vec<ContextMenuItem>,
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub point_mode: bool,
    pub from_bottom: bool,

    phase: MenuAnimPhase,
    pub awaiting_surface_map: bool,
    surface_opened_at: Option<Instant>,
    fade_in_at: Option<Instant>,
    close_started_at: Option<Instant>,
    pub pop_spring: Spring,
    pub opacity: f32,
    pub close_t: f32,

    // Directional cross-slide between menus / submenus (`200ms OutCubic`)
    slide_started_at: Option<Instant>,
    pub slide_dir: f32,
    pub slide_t: f32,
}

impl Default for ContextMenuState {
    fn default() -> Self {
        Self {
            surface_id: None,
            output_key: None,
            kind: ContextMenuKind::Custom,
            root_items: Vec::new(),
            menu_stack: Vec::new(),
            outgoing_items: Vec::new(),
            anchor_x: 0.0,
            anchor_y: 0.0,
            point_mode: false,
            from_bottom: false,
            phase: MenuAnimPhase::Hidden,
            awaiting_surface_map: false,
            surface_opened_at: None,
            fade_in_at: None,
            close_started_at: None,
            pop_spring: Spring::new_normalized(0.0, POP_SPRING),
            opacity: 0.0,
            close_t: 0.0,
            slide_started_at: None,
            slide_dir: 1.0,
            slide_t: 1.0,
        }
    }
}

impl ContextMenuState {
    pub fn is_open(&self) -> bool {
        matches!(self.phase, MenuAnimPhase::AwaitingConfigure | MenuAnimPhase::Open)
    }

    pub fn current_items(&self) -> &[ContextMenuItem] {
        self.menu_stack
            .last()
            .map(Vec::as_slice)
            .unwrap_or(&self.root_items)
    }

    pub fn in_slide(&self) -> bool {
        self.slide_started_at.is_some() && !self.outgoing_items.is_empty() && self.slide_t < 1.0
    }

    pub fn open(&mut self, req: ContextMenuRequest) -> ContextMenuSurfaceAction {
        let was_open = self.phase == MenuAnimPhase::Open && self.surface_id.is_some();
        let same_surface_params = self.output_key == req.output_key
            && self.from_bottom == req.from_bottom
            && self.point_mode == req.point_mode;
        let prev_x = self.anchor_x;
        let prev_items = self.current_items().to_vec();

        self.kind = req.kind;
        self.root_items = req.items;
        self.menu_stack.clear();
        self.anchor_x = req.anchor_x;
        self.anchor_y = req.anchor_y;
        self.point_mode = req.point_mode;
        self.from_bottom = req.from_bottom;
        self.output_key = req.output_key;
        self.close_started_at = None;
        self.close_t = 0.0;

        emit_ui_interaction(UiInteractionEvent::PanelOpen);

        if was_open && same_surface_params {
            let dir = if self.anchor_x >= prev_x { 1.0 } else { -1.0 };
            self.start_slide(prev_items, dir);
            self.opacity = 1.0;
            self.pop_spring.set_target(1.0);
            return ContextMenuSurfaceAction::None;
        }

        // Fresh surface open (or reopening on a different monitor / edge mode)
        self.outgoing_items.clear();
        self.slide_started_at = None;
        self.slide_t = 1.0;
        self.phase = MenuAnimPhase::AwaitingConfigure;
        self.awaiting_surface_map = true;
        self.surface_opened_at = Some(Instant::now());
        self.fade_in_at = None;
        self.opacity = 0.0;
        self.pop_spring = Spring::new_normalized(0.0, POP_SPRING);

        if let Some(old_id) = self.surface_id.take() {
            ContextMenuSurfaceAction::Reopen {
                close_id: old_id,
                output_key: self.output_key,
                from_bottom: self.from_bottom,
                point_mode: self.point_mode,
            }
        } else {
            ContextMenuSurfaceAction::Open {
                output_key: self.output_key,
                from_bottom: self.from_bottom,
                point_mode: self.point_mode,
            }
        }
    }

    pub fn on_surface_configured(&mut self) {
        if self.phase == MenuAnimPhase::AwaitingConfigure {
            self.phase = MenuAnimPhase::Open;
            self.awaiting_surface_map = false;
            self.fade_in_at = Some(Instant::now());
            self.opacity = 0.0;
            self.pop_spring = Spring::new_normalized(0.0, POP_SPRING);
            self.pop_spring.set_target(1.0);
        }
    }

    pub fn close(&mut self) -> ContextMenuSurfaceAction {
        if !self.is_open() {
            return ContextMenuSurfaceAction::None;
        }
        emit_ui_interaction(UiInteractionEvent::PanelClose);
        if self.phase == MenuAnimPhase::AwaitingConfigure {
            self.phase = MenuAnimPhase::Hidden;
            self.awaiting_surface_map = false;
            if let Some(id) = self.surface_id.take() {
                return ContextMenuSurfaceAction::Close(id);
            }
            return ContextMenuSurfaceAction::None;
        }
        self.phase = MenuAnimPhase::Closing;
        self.close_started_at = Some(Instant::now());
        self.close_t = 0.0;
        ContextMenuSurfaceAction::None
    }

    pub fn pop_submenu(&mut self) -> bool {
        if self.menu_stack.is_empty() {
            return false;
        }
        let prev = self.current_items().to_vec();
        self.menu_stack.pop();
        self.start_slide(prev, -1.0);
        true
    }

    pub fn click_item(&mut self, index: usize) -> Option<ContextMenuTrigger> {
        let item = self.current_items().get(index)?.clone();
        if !item.enabled || item.is_separator {
            return None;
        }
        if !item.children.is_empty() {
            let prev = self.current_items().to_vec();
            self.menu_stack.push(item.children);
            self.start_slide(prev, 1.0);
            return None;
        }
        match &self.kind {
            ContextMenuKind::Tray { service, menu_path } => Some(ContextMenuTrigger::TrayItem {
                service: service.clone(),
                menu_path: menu_path.clone(),
                id: item.id,
            }),
            ContextMenuKind::Custom => Some(ContextMenuTrigger::Custom(item)),
        }
    }

    fn start_slide(&mut self, prev: Vec<ContextMenuItem>, dir: f32) {
        self.outgoing_items = prev;
        self.slide_dir = dir;
        self.slide_t = 0.0;
        self.slide_started_at = Some(Instant::now());
    }

    pub fn is_animating(&self) -> bool {
        match self.phase {
            MenuAnimPhase::Hidden => false,
            MenuAnimPhase::AwaitingConfigure => true,
            MenuAnimPhase::Open => {
                !self.pop_spring.is_settled()
                    || self.opacity < 0.995
                    || self.slide_started_at.is_some()
            }
            MenuAnimPhase::Closing => true,
        }
    }

    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) -> Option<window::Id> {
        match self.phase {
            MenuAnimPhase::Hidden => None,
            MenuAnimPhase::AwaitingConfigure => {
                // Failsafe in case configure arrives slowly
                if let Some(t0) = self.surface_opened_at
                    && now.saturating_duration_since(t0) > Duration::from_millis(220)
                {
                    self.on_surface_configured();
                }
                None
            }
            MenuAnimPhase::Open => {
                self.pop_spring.step(dt, scale);
                if let Some(t0) = self.fade_in_at {
                    let ms = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                    let raw = (ms / scaled_dur(OPEN_FADE_MS, scale)).clamp(0.0, 1.0);
                    self.opacity = ease_out_quad(raw);
                    if raw >= 1.0 {
                        self.opacity = 1.0;
                        self.fade_in_at = None;
                    }
                } else {
                    self.opacity = 1.0;
                }
                if let Some(s0) = self.slide_started_at {
                    let ms = now.saturating_duration_since(s0).as_secs_f32() * 1000.0;
                    let raw = (ms / scaled_dur(SLIDE_MS, scale)).clamp(0.0, 1.0);
                    self.slide_t = ease_out_cubic(raw);
                    if raw >= 1.0 {
                        self.slide_t = 1.0;
                        self.slide_started_at = None;
                        self.outgoing_items.clear();
                    }
                }
                None
            }
            MenuAnimPhase::Closing => {
                let elapsed_ms = self
                    .close_started_at
                    .map(|t0| now.saturating_duration_since(t0).as_secs_f32() * 1000.0)
                    .unwrap_or(CLOSE_MOTION_MS);
                let fade_raw = (elapsed_ms / scaled_dur(CLOSE_FADE_MS, scale)).clamp(0.0, 1.0);
                let mot_raw = (elapsed_ms / scaled_dur(CLOSE_MOTION_MS, scale)).clamp(0.0, 1.0);
                self.opacity = 1.0 - ease_out_quad(fade_raw);
                self.close_t = ease_in_cubic(mot_raw);

                if (fade_raw >= 1.0 && mot_raw >= 1.0) || elapsed_ms >= 260.0 {
                    self.phase = MenuAnimPhase::Hidden;
                    self.opacity = 0.0;
                    self.close_started_at = None;
                    self.outgoing_items.clear();
                    self.menu_stack.clear();
                    return self.surface_id.take();
                }
                None
            }
        }
    }

    pub fn view<'a>(
        &'a self,
        theme: &'a ExpdTheme,
        icon_cache: &'a RefCell<AppIconCache>,
        motion_scale: MotionScale,
    ) -> Element<'a, ContextMenuMessage> {
        let fade_p = self.opacity.clamp(0.0, 1.0);
        let eff_theme = if fade_p < 0.995 {
            theme.with_opacity(fade_p)
        } else {
            theme.clone()
        };

        let (pop_scale, pop_dy_mag) = match self.phase {
            MenuAnimPhase::Closing => {
                let t = self.close_t;
                (1.0 - 0.12 * t, 8.0 * t)
            }
            _ => {
                let p = self.pop_spring.value();
                (0.88 + 0.12 * p, 8.0 * (1.0 - p))
            }
        };

        let cur_items = self.current_items();
        let has_back = !self.menu_stack.is_empty();
        let content_h = measure_items_height(cur_items, has_back);

        let active_list = build_menu_list(cur_items, has_back, &eff_theme, icon_cache, true);
        let outgoing_list = if self.in_slide() {
            Some(build_menu_list(
                &self.outgoing_items,
                false,
                &eff_theme,
                icon_cache,
                false,
            ))
        } else {
            None
        };

        let inner_w = MENU_WIDTH - CARD_PAD * 2.0;
        let inner_body: Element<'a, ContextMenuMessage> = if let Some(out_el) = outgoing_list {
            Element::new(SlideStack {
                outgoing: out_el,
                incoming: active_list,
                slide_t: self.slide_t,
                slide_dir: self.slide_dir,
                width: inner_w,
            })
        } else {
            active_list
        };

        let scroll = scrollable(inner_body)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::hidden(),
            ))
            .width(Length::Fill)
            .height(Length::Fill);

        let card = container(scroll)
            .width(Length::Fixed(MENU_WIDTH))
            .height(Length::Fill)
            .padding(CARD_PAD)
            .style(move |_| {
                let c = eff_theme.colors;
                container::Style {
                    background: Some(Background::Color(c.glass_surface_high())),
                    border: Border {
                        color: c.glass_border(),
                        width: 1.0,
                        radius: 18.0.into(),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.28 * fade_p),
                        offset: Vector::new(0.0, 8.0),
                        blur_radius: 24.0,
                    },
                    ..Default::default()
                }
            });

        Element::new(ContextMenuHost {
            card: card.into(),
            anchor_x: self.anchor_x,
            anchor_y: self.anchor_y,
            point_mode: self.point_mode,
            from_bottom: self.from_bottom,
            target_h: (content_h + CARD_PAD * 2.0).max(44.0),
            awaiting_surface_map: self.awaiting_surface_map,
            pop_scale,
            pop_dy_mag,
            fade_p,
            motion_scale,
        })
    }
}

fn measure_items_height(items: &[ContextMenuItem], has_back: bool) -> f32 {
    let mut count = 0usize;
    let mut h = 0.0f32;
    if has_back {
        h += ROW_H;
        count += 1;
    }
    if items.is_empty() {
        h += 32.0;
        count += 1;
    } else {
        for it in items {
            h += if it.is_separator { SEP_H } else { ROW_H };
            count += 1;
        }
    }
    if count > 1 {
        h += (count - 1) as f32 * ITEM_GAP;
    }
    h
}

fn build_menu_list<'a>(
    items: &[ContextMenuItem],
    has_back: bool,
    theme: &ExpdTheme,
    icon_cache: &RefCell<AppIconCache>,
    interactive: bool,
) -> Element<'a, ContextMenuMessage> {
    let c = theme.colors;
    let mut col = column![].spacing(ITEM_GAP).width(Length::Fill);

    if has_back {
        col = col.push(menu_row_widget(
            Some(vector_icon(IconName::ChevronLeft, 14.0, c.primary).into()),
            "Back".to_string(),
            None,
            c.primary,
            theme.font_sans_semibold,
            c.surface_container_highest,
            true,
            if interactive {
                Some(ContextMenuMessage::PopSubmenu)
            } else {
                None
            },
        ));
    }

    if items.is_empty() {
        col = col.push(
            container(
                text("No menu actions")
                    .size(11.0)
                    .font(theme.font_sans)
                    .color(c.on_surface_variant),
            )
            .width(Length::Fill)
            .height(Length::Fixed(32.0))
            .center_x(Length::Fill)
            .center_y(Length::Fixed(32.0)),
        );
    } else {
        for (idx, item) in items.iter().enumerate() {
            if item.is_separator {
                col = col.push(
                    container(
                        container(Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
                            .width(Length::Fill)
                            .height(Length::Fixed(1.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(c.glass_border())),
                                ..Default::default()
                            }),
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(SEP_H))
                    .padding([0.0, 10.0])
                    .center_y(Length::Fixed(SEP_H)),
                );
                continue;
            }

            let leading: Option<Element<'a, ContextMenuMessage>> = if item.checked {
                if item.is_radio {
                    Some(
                        container(
                            container(Space::new().width(Length::Fixed(7.0)).height(Length::Fixed(7.0)))
                                .width(Length::Fixed(7.0))
                                .height(Length::Fixed(7.0))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(c.primary)),
                                    border: Border {
                                        radius: 3.5.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }),
                        )
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(16.0))
                        .center_x(Length::Fixed(16.0))
                        .center_y(Length::Fixed(16.0))
                        .into(),
                    )
                } else {
                    Some(vector_icon(IconName::Check, 14.0, c.primary).into())
                }
            } else if let Some(ic) = item.icon {
                let col_ic = if !item.enabled {
                    with_alpha(c.on_surface_variant, 0.5)
                } else if item.danger {
                    c.error
                } else {
                    c.on_surface_variant
                };
                Some(vector_icon(ic, 14.0, col_ic).into())
            } else if !item.icon_name.is_empty() {
                match icon_cache.borrow_mut().resolve(&item.icon_name) {
                    ResolvedIcon::Svg(h) => Some(
                        Svg::new(h)
                            .width(Length::Fixed(14.0))
                            .height(Length::Fixed(14.0))
                            .into(),
                    ),
                    ResolvedIcon::Raster(h) => Some(
                        Image::new(h)
                            .width(Length::Fixed(14.0))
                            .height(Length::Fixed(14.0))
                            .into(),
                    ),
                    ResolvedIcon::Missing => None,
                }
            } else {
                None
            };

            let trailing: Option<Element<'a, ContextMenuMessage>> = if !item.children.is_empty() {
                Some(vector_icon(IconName::ChevronRight, 13.0, c.on_surface_variant).into())
            } else {
                None
            };

            let fg = if !item.enabled {
                with_alpha(c.on_surface_variant, 0.5)
            } else if item.danger {
                c.error
            } else {
                c.on_surface
            };

            let hover_bg = if item.danger {
                with_alpha(c.error, 0.20)
            } else {
                c.surface_container_highest
            };

            col = col.push(menu_row_widget(
                leading,
                item.label.clone(),
                trailing,
                fg,
                theme.font_sans_medium,
                hover_bg,
                item.enabled,
                if interactive && item.enabled {
                    Some(ContextMenuMessage::ClickItem(idx))
                } else {
                    None
                },
            ));
        }
    }

    col.into()
}

// ───────────────────── Smooth Animated Menu Row ─────────────────────

struct MenuRowState {
    hovered: bool,
    hover: Spring,
    last_frame: Option<Instant>,
}

impl Default for MenuRowState {
    fn default() -> Self {
        Self {
            hovered: false,
            hover: Spring::new_normalized(0.0, EFFECTS_FAST),
            last_frame: None,
        }
    }
}

struct MenuRow<'a, Message> {
    leading: Option<Element<'a, Message>>,
    label: Element<'a, Message>,
    trailing: Option<Element<'a, Message>>,
    hover_bg: Color,
    enabled: bool,
    on_press: Option<Message>,
}

#[allow(clippy::too_many_arguments)]
fn menu_row_widget<'a, Message: Clone + 'a>(
    leading: Option<Element<'a, Message>>,
    label: String,
    trailing: Option<Element<'a, Message>>,
    fg: Color,
    font: iced::Font,
    hover_bg: Color,
    enabled: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let label_el = text(label)
        .size(12.0)
        .font(font)
        .color(fg)
        .width(Length::Fill)
        .wrapping(text::Wrapping::Glyph)
        .ellipsize(iced::advanced::text::Ellipsize::End(
            iced::advanced::text::EllipsizeHeightLimit::Lines(1),
        ))
        .into();

    Element::new(MenuRow {
        leading,
        label: label_el,
        trailing,
        hover_bg,
        enabled,
        on_press,
    })
}

impl<'a, Message: Clone + 'a> Widget<Message, iced::Theme, iced::Renderer> for MenuRow<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<MenuRowState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(MenuRowState::default())
    }

    fn children(&self) -> Vec<Tree> {
        let mut out = Vec::with_capacity(3);
        if let Some(l) = &self.leading {
            out.push(Tree::new(l));
        }
        out.push(Tree::new(&self.label));
        if let Some(t) = &self.trailing {
            out.push(Tree::new(t));
        }
        out
    }

    fn diff(&mut self, tree: &mut Tree) {
        let mut refs: Vec<&mut Element<'a, Message>> = Vec::with_capacity(3);
        if let Some(l) = &mut self.leading {
            refs.push(l);
        }
        refs.push(&mut self.label);
        if let Some(t) = &mut self.trailing {
            refs.push(t);
        }
        tree.diff_children(&mut refs);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(ROW_H))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let sz = limits.resolve(Length::Fill, Length::Fixed(ROW_H), Size::new(220.0, ROW_H));
        let mut nodes = Vec::with_capacity(3);
        let mut ci = 0usize;

        let mut x_left = 10.0f32;
        if let Some(l) = &mut self.leading {
            let lim = Limits::new(Size::ZERO, Size::new(16.0, 16.0));
            let mut n = l.as_widget_mut().layout(&mut tree.children[ci], renderer, &lim);
            let nsz = n.size();
            n.move_to_mut(Point::new(
                x_left + (16.0 - nsz.width) * 0.5,
                (ROW_H - nsz.height) * 0.5,
            ));
            nodes.push(n);
            ci += 1;
            x_left += 16.0 + 8.0;
        }

        let x_right = if self.trailing.is_some() {
            sz.width - 10.0 - 13.0 - 8.0
        } else {
            sz.width - 10.0
        };
        let label_w = (x_right - x_left).max(16.0);
        let l_lim = Limits::new(Size::new(label_w, 0.0), Size::new(label_w, ROW_H - 4.0));
        let mut l_node =
            self.label
                .as_widget_mut()
                .layout(&mut tree.children[ci], renderer, &l_lim);
        let lsz = l_node.size();
        l_node.move_to_mut(Point::new(x_left, (ROW_H - lsz.height) * 0.5));
        nodes.push(l_node);
        ci += 1;

        if let Some(t) = &mut self.trailing {
            let lim = Limits::new(Size::ZERO, Size::new(16.0, 16.0));
            let mut n = t.as_widget_mut().layout(&mut tree.children[ci], renderer, &lim);
            let nsz = n.size();
            n.move_to_mut(Point::new(
                sz.width - 10.0 - nsz.width,
                (ROW_H - nsz.height) * 0.5,
            ));
            nodes.push(n);
        }

        Node::with_children(sz, nodes)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<MenuRowState>();
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let hov = self.enabled && self.on_press.is_some() && cursor.is_over(bounds);
                if hov != state.hovered {
                    state.hovered = hov;
                    state.hover.set_target(if hov { 1.0 } else { 0.0 });
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.hovered {
                    state.hovered = false;
                    state.hover.set_target(0.0);
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if self.enabled
                    && cursor.is_over(bounds)
                    && let Some(msg) = &self.on_press
                {
                    emit_ui_interaction(UiInteractionEvent::TileClick);
                    shell.publish(msg.clone());
                    shell.capture_event();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if !state.hover.is_settled() {
                    let dt = match state.last_frame {
                        Some(prev) => {
                            let el = now.saturating_duration_since(prev);
                            if el < Duration::from_millis(2) {
                                shell.request_redraw();
                                return;
                            }
                            el.as_secs_f32()
                        }
                        None => 1.0 / 60.0,
                    };
                    state.last_frame = Some(*now);
                    if state.hover.step(dt, MotionScale::default()) {
                        shell.request_redraw();
                    } else {
                        state.last_frame = None;
                    }
                } else {
                    state.last_frame = None;
                }
            }
            _ => {
                if !state.hover.is_settled() {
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
        if self.enabled && self.on_press.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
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

        let state = tree.state.downcast_ref::<MenuRowState>();
        let ht = state.hover.value().clamp(0.0, 1.0);
        if ht > 0.005 {
            let bg = lerp_color(with_alpha(self.hover_bg, 0.0), self.hover_bg, ht);
            renderer.fill_quad(
                Quad {
                    bounds: layout.bounds(),
                    border: Border {
                        radius: 11.0.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(bg),
            );
        }

        let mut ci = 0usize;
        let mut child_layouts = layout.children();
        if let Some(l) = &self.leading {
            if let Some(cl) = child_layouts.next() {
                l.as_widget()
                    .draw(&tree.children[ci], renderer, theme, style, cl, cursor, viewport);
            }
            ci += 1;
        }
        if let Some(cl) = child_layouts.next() {
            self.label
                .as_widget()
                .draw(&tree.children[ci], renderer, theme, style, cl, cursor, viewport);
        }
        ci += 1;
        if let Some(t) = &self.trailing
            && let Some(cl) = child_layouts.next()
        {
            t.as_widget()
                .draw(&tree.children[ci], renderer, theme, style, cl, cursor, viewport);
        }
    }
}

// ───────────────────── Horizontal Cross-Slide Stack ─────────────────────

struct SlideStack<'a, Message> {
    outgoing: Element<'a, Message>,
    incoming: Element<'a, Message>,
    slide_t: f32,
    slide_dir: f32,
    width: f32,
}

impl<'a, Message: Clone + 'a> Widget<Message, iced::Theme, iced::Renderer>
    for SlideStack<'a, Message>
{
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.outgoing), Tree::new(&self.incoming)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.outgoing, &mut self.incoming]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let out_n = self
            .outgoing
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let in_n = self
            .incoming
            .as_widget_mut()
            .layout(&mut tree.children[1], renderer, limits);
        let sz = in_n.size();
        Node::with_children(sz, vec![out_n, in_n])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let mut ch = layout.children();
        let _out_l = ch.next();
        if let Some(in_l) = ch.next() {
            self.incoming.as_widget_mut().update(
                &mut tree.children[1],
                event,
                in_l,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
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
        if let Some(in_l) = layout.children().nth(1) {
            self.incoming.as_widget().mouse_interaction(
                &tree.children[1],
                in_l,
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
        if let Some(in_l) = layout.children().nth(1) {
            self.incoming
                .as_widget_mut()
                .operate(&mut tree.children[1], in_l, renderer, operation);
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

        let mut ch = layout.children();
        let out_l = ch.next().unwrap();
        let in_l = ch.next().unwrap();
        let b = layout.bounds();

        let out_dx = -self.slide_dir * self.slide_t * self.width;
        let in_dx = self.slide_dir * (1.0 - self.slide_t) * self.width;

        renderer.with_layer(b, |renderer| {
            renderer.with_transformation(Transformation::translate(out_dx, 0.0), |renderer| {
                self.outgoing.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    out_l,
                    cursor,
                    viewport,
                );
            });
            renderer.with_transformation(Transformation::translate(in_dx, 0.0), |renderer| {
                self.incoming.as_widget().draw(
                    &tree.children[1],
                    renderer,
                    theme,
                    style,
                    in_l,
                    cursor,
                    viewport,
                );
            });
        });
    }
}

// ───────────────────── Morphing Fullscreen Menu Host ─────────────────────

struct MenuHostState {
    card_x: Spring,
    card_y: Spring,
    card_h: Spring,
    initialized: bool,
    last_vp: Size,
    notified_configured: bool,
    last_frame: Option<Instant>,
}

impl Default for MenuHostState {
    fn default() -> Self {
        Self {
            card_x: Spring::new(0.0, SPATIAL_DEFAULT),
            card_y: Spring::new(0.0, SPATIAL_DEFAULT),
            card_h: Spring::new(64.0, SPATIAL_DEFAULT),
            initialized: false,
            last_vp: Size::ZERO,
            notified_configured: false,
            last_frame: None,
        }
    }
}

impl MenuHostState {
    fn is_moving(&self) -> bool {
        !self.card_x.is_settled() || !self.card_y.is_settled() || !self.card_h.is_settled()
    }
}

struct ContextMenuHost<'a> {
    card: Element<'a, ContextMenuMessage>,
    anchor_x: f32,
    anchor_y: f32,
    point_mode: bool,
    from_bottom: bool,
    target_h: f32,
    awaiting_surface_map: bool,
    pop_scale: f32,
    pop_dy_mag: f32,
    fade_p: f32,
    motion_scale: MotionScale,
}

impl<'a> ContextMenuHost<'a> {
    fn target_rect(&self, vp: Size) -> (f32, f32, f32, bool, bool) {
        let h = self.target_h.clamp(44.0, (vp.height - 24.0).max(44.0));
        let open_left = self.point_mode && (self.anchor_x + MENU_WIDTH + 10.0 > vp.width);
        let open_up = self.point_mode && (self.anchor_y + h + 10.0 > vp.height);
        let tx = if self.point_mode {
            (if open_left {
                self.anchor_x - MENU_WIDTH
            } else {
                self.anchor_x
            })
            .clamp(10.0, (vp.width - MENU_WIDTH - 10.0).max(10.0))
        } else {
            let raw = if self.anchor_x > 0.0 {
                self.anchor_x - MENU_WIDTH * 0.5
            } else {
                vp.width - MENU_WIDTH - 16.0
            };
            raw.clamp(10.0, (vp.width - MENU_WIDTH - 10.0).max(10.0))
        };
        let ty = if self.point_mode {
            (if open_up {
                self.anchor_y - h
            } else {
                self.anchor_y
            })
            .clamp(8.0, (vp.height - h - 8.0).max(8.0))
        } else if self.from_bottom {
            (vp.height - h - 6.0).max(8.0)
        } else {
            6.0
        };
        (tx, ty, h, open_left, open_up)
    }
}

impl<'a> Widget<ContextMenuMessage, iced::Theme, iced::Renderer> for ContextMenuHost<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<MenuHostState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(MenuHostState::default())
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
        let state = tree.state.downcast_mut::<MenuHostState>();
        let vp = limits.max();
        let (tx, ty, th, _, _) = self.target_rect(vp);

        let vp_changed =
            (vp.width - state.last_vp.width).abs() > 1.0 || (vp.height - state.last_vp.height).abs() > 1.0;
        state.last_vp = vp;

        if !state.initialized || self.awaiting_surface_map || vp_changed || self.fade_p <= 0.02 {
            state.card_x.snap(tx);
            state.card_y.snap(ty);
            state.card_h.snap(th);
            state.initialized = true;
        } else {
            if (state.card_x.target() - tx).abs() > 0.5 {
                state.card_x.set_target(tx);
            }
            if (state.card_y.target() - ty).abs() > 0.5 {
                state.card_y.set_target(ty);
            }
            if (state.card_h.target() - th).abs() > 0.5 {
                state.card_h.set_target(th);
            }
        }

        let cur_h = state.card_h.value().clamp(44.0, (vp.height - 24.0).max(44.0));
        let cur_x = state
            .card_x
            .value()
            .clamp(8.0, (vp.width - MENU_WIDTH - 8.0).max(8.0));
        let cur_y = state
            .card_y
            .value()
            .clamp(6.0, (vp.height - cur_h - 6.0).max(6.0));

        let card_limits = Limits::new(Size::new(MENU_WIDTH, cur_h), Size::new(MENU_WIDTH, cur_h));
        let mut card_node =
            self.card
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &card_limits);
        card_node.move_to_mut(Point::new(cur_x, cur_y));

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
        shell: &mut Shell<'_, ContextMenuMessage>,
        viewport: &Rectangle,
    ) {
        let card_layout = layout.children().next().unwrap();
        let card_bounds = card_layout.bounds();

        // Click outside the menu card dismisses immediately
        if let Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left | mouse::Button::Right,
        )) = event
            && !cursor.is_over(card_bounds)
            && cursor.position().is_some()
        {
            shell.publish(ContextMenuMessage::BackdropClicked);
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

        let state = tree.state.downcast_mut::<MenuHostState>();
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
            shell.publish(ContextMenuMessage::SurfaceConfigured);
            shell.request_redraw();
        }
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if state.is_moving() {
                let dt = match state.last_frame {
                    Some(prev) => {
                        let el = now.saturating_duration_since(prev);
                        if el < Duration::from_millis(2) {
                            shell.request_redraw();
                            return;
                        }
                        el.as_secs_f32()
                    }
                    None => 1.0 / 60.0,
                };
                state.last_frame = Some(*now);
                let m1 = state.card_x.step(dt, self.motion_scale);
                let m2 = state.card_y.step(dt, self.motion_scale);
                let m3 = state.card_h.step(dt, self.motion_scale);
                shell.invalidate_layout();
                if m1 || m2 || m3 {
                    shell.request_redraw();
                } else {
                    state.last_frame = None;
                }
            } else {
                state.last_frame = None;
            }
        } else if state.is_moving() {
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
        self.card.as_widget_mut().operate(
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

        if self.fade_p <= 0.01 {
            return;
        }
        let vp = layout.bounds().size();
        let (_, _, _, open_left, open_up) = self.target_rect(vp);
        let from_bottom_eff = if self.point_mode {
            open_up
        } else {
            self.from_bottom
        };
        let card_layout = layout.children().next().unwrap();
        let b = card_layout.bounds();

        let scale = self.pop_scale.clamp(0.84, 1.06);
        let dy = if from_bottom_eff {
            self.pop_dy_mag
        } else {
            -self.pop_dy_mag
        };

        let needs_tx = (scale - 1.0).abs() > 0.002 || dy.abs() > 0.15;
        if needs_tx {
            let pivot_x = if self.point_mode {
                if open_left { b.x + b.width } else { b.x }
            } else {
                b.center_x()
            };
            let pivot_y = if from_bottom_eff {
                b.y + b.height
            } else {
                b.y
            };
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

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(id: i32, label: &str, is_sep: bool, children: Vec<TrayMenuEntry>) -> TrayMenuEntry {
        TrayMenuEntry {
            id,
            label: label.into(),
            icon_name: String::new(),
            enabled: true,
            visible: true,
            is_separator: is_sep,
            toggle_type: String::new(),
            toggle_state: -1,
            children,
        }
    }

    #[test]
    fn tray_menu_normalizes_separators_and_navigates_submenus() {
        let raw = vec![
            mk_entry(1, "", true, vec![]),
            mk_entry(2, "_Open", false, vec![]),
            mk_entry(3, "", true, vec![]),
            mk_entry(4, "", true, vec![]),
            mk_entry(5, "More", false, vec![mk_entry(6, "Nested", false, vec![])]),
            mk_entry(7, "", true, vec![]),
        ];
        let items = ContextMenuItem::from_tray_entries(&raw);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].label, "Open");
        assert!(items[1].is_separator);
        assert_eq!(items[2].label, "More");
        assert_eq!(items[2].children.len(), 1);

        let mut st = ContextMenuState::default();
        st.open(ContextMenuRequest {
            kind: ContextMenuKind::Tray {
                service: ":1.5".into(),
                menu_path: "/MenuBar".into(),
            },
            items,
            anchor_x: 1200.0,
            anchor_y: 0.0,
            point_mode: false,
            from_bottom: false,
            output_key: None,
        });
        assert!(st.click_item(2).is_none());
        assert_eq!(st.menu_stack.len(), 1);
        assert_eq!(st.current_items()[0].label, "Nested");
        match st.click_item(0) {
            Some(ContextMenuTrigger::TrayItem { id, .. }) => assert_eq!(id, 6),
            other => panic!("expected TrayItem(6), got {other:?}"),
        }
        assert!(st.pop_submenu());
        assert!(st.menu_stack.is_empty());
    }
}
