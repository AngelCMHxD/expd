//! Exact `v2.1.0` `NotificationToasts` (`Layer::Overlay`, lazy-loaded, click-through outside stack):
//! - Stacked peeking deck (up to 6 toasts: 2 full cards + peeking folded cards underneath on 3+)
//! - Hover expands deck (`260ms` collapse delay) & smoothly pauses all `5s` Canvas countdown rings
//! - `356px` wide `radius: 22` `glass_surface_high` cards with `34×34` context avatar + `15×15`
//!   corner app badge (or rounded `primary_container` app icon), bold title, 2-line ellipsized body,
//!   compact pill action buttons, and top-right `24×24` Canvas countdown ring around dead-center `×`
//! - Left-click invokes default action & focuses app window; right-click or `×` dismisses toast
//! - Smooth pop-in (`scale 0.78 -> 1.0`, `y -12 -> 0`), spring Y-reflow, and slide-right close (`+24px`)

use crate::platform::InputRect;
use expd_core::notifications::NotificationEntry;
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, Spring, SpringPreset};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::widgets::smooth_pill_button;
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{
    Canvas, Space, column, container, image, mouse_area, row, stack, svg, text,
};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Event, Length, Padding, Point,
    Rectangle, Shadow, Size, Transformation, Vector, mouse,
};
use std::cell::RefCell;
use std::f32::consts::FRAC_PI_2;
use std::time::{Duration, Instant};

pub const TOAST_CARD_W: f32 = 356.0;
pub const TOAST_PAD_RIGHT: f32 = 14.0;
pub const TOAST_PAD_TOP: f32 = 6.0;
pub const TOAST_OVERSHOOT_PAD: f32 = 28.0;
pub const TOAST_SURFACE_W: u32 = (TOAST_CARD_W + TOAST_PAD_RIGHT + TOAST_OVERSHOOT_PAD) as u32;
pub const TOAST_SURFACE_H: u32 = 540;
const TOAST_GAP: f32 = 8.0;
const MAX_VISIBLE_TOASTS: usize = 6;

const TOAST_POP_SPRING: SpringPreset = SpringPreset {
    stiffness: 480.0,
    damping: 24.0,
};
const TOAST_Y_SPRING: SpringPreset = SpringPreset {
    stiffness: 440.0,
    damping: 29.5,
};

#[derive(Debug, Clone)]
pub enum ToastMessage {
    OpenItem {
        id: u32,
        desktop_entry: String,
        app_name: String,
        has_default_action: bool,
    },
    Dismiss(u32),
    InvokeAction {
        id: u32,
        action_key: String,
    },
    StackHoverChanged(bool),
}

pub struct ActiveToast {
    pub entry: NotificationEntry,
    pub duration_secs: f32,
    pub time_left: f32,
    pub pop_spring: Spring,
    pub y_spring: Spring,
    pub scale_spring: Spring,
    pub deck_op: Spring,
    pub enter_at: Instant,
    pub enter_op: f32,
    pub closing: bool,
    pub close_started_at: Option<Instant>,
    pub close_t: f32,
    pub close_op: f32,
    pub est_height: f32,
    pub y_initialized: bool,
}

impl ActiveToast {
    fn estimate_height(entry: &NotificationEntry) -> f32 {
        let mut h: f32 = 20.0 + 18.0; // vertical padding + title line
        if !entry.body.is_empty() {
            let lines = if entry.body.chars().count() > 42 || entry.body.contains('\n') {
                2.0
            } else {
                1.0
            };
            h += 2.0 + lines * 15.5;
        }
        if !entry.actions.is_empty() {
            h += 4.0 + 24.0 + 4.0;
        }
        h.max(58.0)
    }

    fn new(entry: NotificationEntry) -> Self {
        let timeout_ms = if entry.timeout_ms <= 0 {
            5000u64
        } else {
            (entry.timeout_ms as u64).clamp(2000, 12000)
        };
        let est_height = Self::estimate_height(&entry);
        let mut pop_spring = Spring::new_normalized(0.0, TOAST_POP_SPRING);
        pop_spring.set_target(1.0);
        Self {
            entry,
            duration_secs: timeout_ms as f32 / 1000.0,
            time_left: 1.0,
            pop_spring,
            y_spring: Spring::new(0.0, TOAST_Y_SPRING),
            scale_spring: Spring::new_normalized(1.0, TOAST_POP_SPRING),
            deck_op: Spring::new_normalized(1.0, EFFECTS_FAST),
            enter_at: Instant::now(),
            enter_op: 0.0,
            closing: false,
            close_started_at: None,
            close_t: 0.0,
            close_op: 1.0,
            est_height,
            y_initialized: false,
        }
    }

    fn begin_close(&mut self) {
        if !self.closing {
            self.closing = true;
            self.close_started_at = Some(Instant::now());
            self.close_t = 0.0;
            self.close_op = 1.0;
        }
    }

    fn effective_opacity(&self) -> f32 {
        if self.closing {
            self.close_op * self.deck_op.value().clamp(0.0, 1.0)
        } else {
            self.enter_op * self.deck_op.value().clamp(0.0, 1.0)
        }
    }
}

#[derive(Default)]
pub struct ToastsState {
    pub surface_id: Option<iced::window::Id>,
    pub toasts: Vec<ActiveToast>,
    pub stack_hovered: bool,
    pub stack_expanded: bool,
    collapse_deadline: Option<Instant>,
    last_input_rect: Option<InputRect>,
}

impl ToastsState {
    /// Push a new incoming notification toast. Returns `true` if the overlay surface needs opening.
    pub fn push(&mut self, entry: NotificationEntry) -> bool {
        // Replace existing toast with same ID if updated by sender
        if let Some(pos) = self.toasts.iter().position(|t| t.entry.id == entry.id) {
            self.toasts.remove(pos);
        }
        while self.toasts.len() >= MAX_VISIBLE_TOASTS {
            self.toasts.pop();
        }

        self.toasts.insert(0, ActiveToast::new(entry));
        self.sync_deck_targets();
        self.surface_id.is_none()
    }

    pub fn dismiss(&mut self, id: u32) {
        if let Some(t) = self.toasts.iter_mut().find(|t| t.entry.id == id) {
            t.begin_close();
        }
    }

    pub fn set_stack_hovered(&mut self, hovered: bool) {
        self.stack_hovered = hovered;
        if hovered {
            self.collapse_deadline = None;
            if self.active_count() > 2 {
                self.stack_expanded = true;
            }
        } else {
            self.collapse_deadline = Some(Instant::now() + Duration::from_millis(260));
        }
        self.sync_deck_targets();
    }

    fn active_count(&self) -> usize {
        self.toasts.iter().filter(|t| !t.closing).count()
    }

    fn sync_deck_targets(&mut self) {
        let n = self.toasts.len();
        if n <= 2 {
            self.stack_expanded = false;
        }
        let expanded = self.stack_expanded || n <= 2;

        // Precompute expanded Y offsets & collapsed bottom of 2nd card
        let mut expanded_ys = Vec::with_capacity(n);
        let mut y_acc = 0.0f32;
        for t in &self.toasts {
            expanded_ys.push(y_acc);
            y_acc += t.est_height + TOAST_GAP;
        }
        let collapsed_bottom_2 = if n == 0 {
            0.0
        } else if n == 1 {
            self.toasts[0].est_height
        } else {
            self.toasts[0].est_height + TOAST_GAP + self.toasts[1].est_height
        };

        for (i, t) in self.toasts.iter_mut().enumerate() {
            let overflow = !expanded && i >= 2;
            let ty = if !overflow {
                expanded_ys[i]
            } else {
                let peek = if i == 2 { 10.0 } else { 16.0 };
                (collapsed_bottom_2 - t.est_height + peek).max(0.0)
            };
            let ts = if !overflow {
                1.0
            } else if i == 2 {
                0.94
            } else if i == 3 {
                0.88
            } else {
                0.84
            };
            let top = if !overflow {
                1.0
            } else if i == 2 {
                0.86
            } else if i == 3 {
                0.45
            } else {
                0.0
            };

            if !t.y_initialized {
                t.y_spring.snap(ty);
                t.scale_spring.snap(ts);
                t.deck_op.snap(top);
                t.y_initialized = true;
            } else {
                t.y_spring.set_target(ty);
                t.scale_spring.set_target(ts);
                t.deck_op.set_target(top);
            }
        }
    }

    pub fn desired_input_rect(&self) -> InputRect {
        let n = self.toasts.len();
        if n == 0 {
            return InputRect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            };
        }
        let expanded = self.stack_expanded || n <= 2;
        let stack_h = if expanded {
            let mut sum = 0.0f32;
            for (i, t) in self.toasts.iter().enumerate() {
                sum += t.est_height + if i + 1 < n { TOAST_GAP } else { 0.0 };
            }
            sum
        } else {
            let b2 = if n == 1 {
                self.toasts[0].est_height
            } else {
                self.toasts[0].est_height + TOAST_GAP + self.toasts[1].est_height
            };
            b2 + if n >= 4 { 17.0 } else { 11.0 }
        };
        InputRect {
            x: TOAST_OVERSHOOT_PAD as i32,
            y: TOAST_PAD_TOP as i32,
            width: TOAST_CARD_W as i32,
            height: (stack_h.ceil() as i32).clamp(1, TOAST_SURFACE_H as i32 - 8),
        }
    }

    /// Returns `Some(rect)` if the Wayland input zone should be updated.
    pub fn take_input_zone_update(&mut self) -> Option<InputRect> {
        if self.surface_id.is_none() {
            self.last_input_rect = None;
            return None;
        }
        let next = self.desired_input_rect();
        if self.last_input_rect != Some(next) {
            self.last_input_rect = Some(next);
            Some(next)
        } else {
            None
        }
    }

    pub fn is_animating(&self) -> bool {
        if self.toasts.is_empty() {
            return false;
        }
        // Keep 60/120fps smooth while countdown rings are actively ticking OR any spring/fade is moving!
        let countdown_running = !self.stack_hovered && !self.stack_expanded;
        if countdown_running {
            return true;
        }
        self.toasts.iter().any(|t| {
            t.closing
                || t.enter_op < 0.995
                || !t.pop_spring.is_settled()
                || !t.y_spring.is_settled()
                || !t.scale_spring.is_settled()
                || !t.deck_op.is_settled()
        })
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.collapse_deadline
    }

    /// Tick countdown rings, springs, and close animations. Returns `Some(surface_id)` once empty.
    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) -> Option<iced::window::Id> {
        if let Some(dl) = self.collapse_deadline
            && now >= dl
        {
            self.collapse_deadline = None;
            if !self.stack_hovered {
                self.stack_expanded = false;
                self.sync_deck_targets();
            }
        }

        let paused = self.stack_hovered || self.stack_expanded;
        let mut removed_any = false;

        self.toasts.retain_mut(|t| {
            if dt > 0.0 {
                t.pop_spring.step(dt, scale);
                t.y_spring.step(dt, scale);
                t.scale_spring.step(dt, scale);
                t.deck_op.step(dt, scale);
            }

            let enter_ms = now.saturating_duration_since(t.enter_at).as_secs_f32() * 1000.0;
            t.enter_op = (enter_ms / 180.0).clamp(0.0, 1.0);

            if !t.closing && !paused && dt > 0.0 {
                t.time_left = (t.time_left - dt / t.duration_secs.max(1.0)).max(0.0);
                if t.time_left <= 0.001 {
                    t.begin_close();
                }
            }

            if t.closing {
                let c_ms = t
                    .close_started_at
                    .map(|s| now.saturating_duration_since(s).as_secs_f32() * 1000.0)
                    .unwrap_or(190.0);
                let raw_m = (c_ms / 180.0).clamp(0.0, 1.0);
                t.close_t = raw_m * raw_m * raw_m; // InCubic
                t.close_op = (1.0 - (c_ms / 160.0).clamp(0.0, 1.0)).max(0.0);
                if c_ms >= 195.0 {
                    removed_any = true;
                    return false;
                }
            }
            true
        });

        if removed_any {
            self.sync_deck_targets();
        }

        if self.toasts.is_empty() {
            self.stack_hovered = false;
            self.stack_expanded = false;
            self.collapse_deadline = None;
            self.last_input_rect = None;
            return self.surface_id.take();
        }
        None
    }

    pub fn view<'a>(
        &'a self,
        theme: &'a ExpdTheme,
        icon_cache: &'a RefCell<AppIconCache>,
    ) -> Element<'a, ToastMessage> {
        let expanded = self.stack_expanded || self.toasts.len() <= 2;
        let mut cards = Vec::with_capacity(self.toasts.len());
        let mut metas = Vec::with_capacity(self.toasts.len());

        for (idx, t) in self.toasts.iter().enumerate() {
            let overflow = !expanded && idx >= 2;
            let eff_op = t.effective_opacity().clamp(0.0, 1.0);
            let card_theme = if eff_op < 0.995 {
                theme.with_opacity(eff_op)
            } else {
                theme.clone()
            };
            let card = build_toast_card(t, overflow, &card_theme, icon_cache);

            let pop_p = t.pop_spring.value().clamp(0.0, 1.15);
            let (scale, slide_x, slide_y) = if t.closing {
                (
                    (1.0 - 0.16 * t.close_t) * t.scale_spring.value(),
                    24.0 * t.close_t,
                    0.0,
                )
            } else {
                (
                    (0.78 + 0.22 * pop_p) * t.scale_spring.value(),
                    0.0,
                    -12.0 * (1.0 - pop_p),
                )
            };

            cards.push(card);
            metas.push(DeckCardMeta {
                y: t.y_spring.value(),
                scale: scale.clamp(0.72, 1.06),
                dx: slide_x,
                dy: slide_y,
                visible: eff_op > 0.01,
            });
        }

        let deck = Element::new(ToastDeck {
            cards,
            metas,
            was_hovered: self.stack_hovered,
        });

        container(deck)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: TOAST_PAD_TOP,
                right: TOAST_PAD_RIGHT,
                bottom: 0.0,
                left: TOAST_OVERSHOOT_PAD,
            })
            .style(|_| container::Style {
                background: Some(Background::Color(Color::TRANSPARENT)),
                ..Default::default()
            })
            .into()
    }
}

fn resolve_toast_app_icon<'a>(
    n: &NotificationEntry,
    size: f32,
    icon_cache: &RefCell<AppIconCache>,
) -> Option<Element<'a, ToastMessage>> {
    let mut cache = icon_cache.borrow_mut();
    let resolved = if !n.desktop_entry.is_empty() {
        let r = cache.resolve(&n.desktop_entry);
        if matches!(r, ResolvedIcon::Missing) && !n.app_icon.is_empty() {
            cache.resolve(&n.app_icon)
        } else {
            r
        }
    } else if !n.app_icon.is_empty() {
        let p = n.app_icon.strip_prefix("file://").unwrap_or(&n.app_icon);
        if p.starts_with('/') && std::path::Path::new(p).is_file() {
            ResolvedIcon::Raster(image::Handle::from_path(p))
        } else {
            cache.resolve(&n.app_icon)
        }
    } else if !n.app_name.is_empty() {
        cache.resolve(&n.app_name)
    } else {
        ResolvedIcon::Missing
    };

    match resolved {
        ResolvedIcon::Raster(h) => Some(
            image(h)
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .content_fit(ContentFit::Contain)
                .into(),
        ),
        ResolvedIcon::Svg(h) => Some(
            svg(h)
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .into(),
        ),
        ResolvedIcon::Missing => None,
    }
}

fn build_toast_avatar<'a>(
    n: &NotificationEntry,
    theme: &ExpdTheme,
    icon_cache: &RefCell<AppIconCache>,
) -> Element<'a, ToastMessage> {
    let c = theme.colors;
    let ctx_img: Option<image::Handle> = if let Some(img) = &n.image_data {
        if img.width > 0
            && img.height > 0
            && img.rgba.len() == (img.width * img.height * 4) as usize
        {
            Some(image::Handle::from_rgba(
                img.width as u32,
                img.height as u32,
                img.rgba.clone(),
            ))
        } else {
            None
        }
    } else if !n.image_path.is_empty() {
        let p = n.image_path.strip_prefix("file://").unwrap_or(&n.image_path);
        std::path::Path::new(p)
            .is_file()
            .then(|| image::Handle::from_path(p))
    } else {
        None
    };

    if let Some(handle) = ctx_img {
        let main_img = image(handle)
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(34.0))
            .content_fit(ContentFit::Cover)
            .border_radius(17.0);

        if let Some(badge_icon) = resolve_toast_app_icon(n, 9.0, icon_cache) {
            let badge = container(badge_icon)
                .width(Length::Fixed(15.0))
                .height(Length::Fixed(15.0))
                .center_x(Length::Fixed(15.0))
                .center_y(Length::Fixed(15.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.surface_container_high)),
                    border: Border {
                        color: c.surface_container,
                        width: 1.5,
                        radius: 7.5.into(),
                    },
                    ..Default::default()
                });

            stack![
                main_img,
                container(badge)
                    .width(Length::Fixed(35.0))
                    .height(Length::Fixed(35.0))
                    .align_x(iced::alignment::Horizontal::Right)
                    .align_y(iced::alignment::Vertical::Bottom),
            ]
            .width(Length::Fixed(35.0))
            .height(Length::Fixed(35.0))
            .into()
        } else {
            container(main_img)
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(34.0))
                .into()
        }
    } else {
        let inner = resolve_toast_app_icon(n, 26.0, icon_cache)
            .unwrap_or_else(|| vector_icon(IconName::Bell, 16.0, c.on_primary_container).into());
        container(inner)
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(34.0))
            .center_x(Length::Fixed(34.0))
            .center_y(Length::Fixed(34.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.primary_container)),
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }
}

fn build_toast_card<'a>(
    toast: &ActiveToast,
    is_collapsed_overflow: bool,
    theme: &ExpdTheme,
    icon_cache: &RefCell<AppIconCache>,
) -> Element<'a, ToastMessage> {
    let n = &toast.entry;
    let c = theme.colors;
    let id = n.id;

    let body_content: Element<'a, ToastMessage> = if is_collapsed_overflow {
        Space::new()
            .width(Length::Fill)
            .height(Length::Fixed((toast.est_height - 20.0).max(38.0)))
            .into()
    } else {
        let avatar = build_toast_avatar(n, theme, icon_cache);

        let title = if n.summary.is_empty() {
            if n.app_name.is_empty() {
                "Notification".to_string()
            } else {
                n.app_name.clone()
            }
        } else {
            n.summary.clone()
        };

        let mut text_col = column![
            text(title)
                .size(12.0)
                .font(theme.font_sans_semibold)
                .color(c.on_surface)
                .width(Length::Fill)
                .wrapping(text::Wrapping::Glyph)
                .ellipsize(iced::advanced::text::Ellipsize::End(
                    iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                )),
        ]
        .spacing(2)
        .width(Length::Fill);

        if !n.body.is_empty() {
            text_col = text_col.push(
                text(n.body.clone())
                    .size(11.0)
                    .font(theme.font_sans)
                    .color(c.on_surface_variant)
                    .width(Length::Fill)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .ellipsize(iced::advanced::text::Ellipsize::End(
                        iced::advanced::text::EllipsizeHeightLimit::Lines(2),
                    )),
            );
        }

        if !n.actions.is_empty() {
            let mut act_row = row![].spacing(6).align_y(Alignment::Center);
            for act in n.actions.iter().take(3) {
                act_row = act_row.push(smooth_pill_button(
                    text(act.label.clone())
                        .size(11.0)
                        .font(theme.font_sans_semibold)
                        .color(c.on_surface),
                    Length::Shrink,
                    24.0,
                    9.0,
                    with_alpha(c.surface_container_highest, 0.9),
                    with_alpha(c.primary_container, 0.9),
                    ToastMessage::InvokeAction {
                        id,
                        action_key: act.id.clone(),
                    },
                ));
            }
            text_col = text_col.push(container(act_row).padding(Padding {
                top: 4.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            }));
        }

        let ring_btn = countdown_close_button(toast.time_left, theme, ToastMessage::Dismiss(id));

        row![avatar, text_col, ring_btn]
            .spacing(10)
            .align_y(Alignment::Start)
            .width(Length::Fill)
            .into()
    };

    let border_col = if n.urgency >= 2 {
        c.error
    } else {
        c.glass_border()
    };

    let card = container(body_content)
        .width(Length::Fixed(TOAST_CARD_W))
        .padding(Padding {
            top: 10.0,
            right: 10.0,
            bottom: 10.0,
            left: 12.0,
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(c.glass_surface_high())),
            border: Border {
                color: border_col,
                width: 1.0,
                radius: 22.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(Color::BLACK, 0.24 * c.on_surface.a),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..Default::default()
        });

    if is_collapsed_overflow || toast.closing {
        card.into()
    } else {
        mouse_area(card)
            .on_press(ToastMessage::OpenItem {
                id,
                desktop_entry: n.desktop_entry.clone(),
                app_name: n.app_name.clone(),
                has_default_action: n.has_default_action,
            })
            .on_right_press(ToastMessage::Dismiss(id))
            .interaction(mouse::Interaction::Pointer)
            .into()
    }
}

// ───────────────────── 24×24 Countdown Ring + Dead-Center X ─────────────────────

struct CountdownRingProgram {
    frac: f32,
    ring_color: Color,
    track_color: Color,
    close_color: Color,
    hover_bg: Color,
}

#[derive(Default)]
struct RingHoverState {
    hovered: bool,
}

impl canvas::Program<ToastMessage> for CountdownRingProgram {
    type State = RingHoverState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<ToastMessage>> {
        if let Event::Mouse(mouse::Event::CursorMoved { .. }) = event {
            let h = cursor.is_over(bounds);
            if h != state.hovered {
                state.hovered = h;
                return Some(canvas::Action::request_redraw());
            }
        } else if let Event::Mouse(mouse::Event::CursorLeft) = event
            && state.hovered
        {
            state.hovered = false;
            return Some(canvas::Action::request_redraw());
        }
        None
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let center = Point::new(cx, cy);
        let r = (bounds.width.min(bounds.height) * 0.5) - 1.5;

        if state.hovered {
            frame.fill(&Path::circle(center, r - 0.5), self.hover_bg);
        }

        // Track ring
        frame.stroke(
            &Path::circle(center, r),
            Stroke::default()
                .with_width(1.6)
                .with_color(self.track_color),
        );

        // Active countdown arc
        let frac = self.frac.clamp(0.0, 1.0);
        if frac > 0.005 {
            let arc = Path::new(|b| {
                let start = -FRAC_PI_2;
                let end = start + std::f32::consts::TAU * frac;
                let steps = ((frac * 36.0).ceil() as usize).clamp(4, 36);
                for i in 0..=steps {
                    let a = start + (end - start) * (i as f32 / steps as f32);
                    let pt = Point::new(cx + a.cos() * r, cy + a.sin() * r);
                    if i == 0 {
                        b.move_to(pt);
                    } else {
                        b.line_to(pt);
                    }
                }
            });
            frame.stroke(
                &arc,
                Stroke::default()
                    .with_width(1.6)
                    .with_line_cap(canvas::LineCap::Round)
                    .with_color(self.ring_color),
            );
        }

        // Crisp dead-center X stroke
        let xr = 3.0;
        let x_path = Path::new(|b| {
            b.move_to(Point::new(cx - xr, cy - xr));
            b.line_to(Point::new(cx + xr, cy + xr));
            b.move_to(Point::new(cx + xr, cy - xr));
            b.line_to(Point::new(cx - xr, cy + xr));
        });
        frame.stroke(
            &x_path,
            Stroke::default()
                .with_width(1.3)
                .with_line_cap(canvas::LineCap::Round)
                .with_color(self.close_color),
        );

        vec![frame.into_geometry()]
    }
}

fn countdown_close_button<'a>(
    frac: f32,
    theme: &ExpdTheme,
    msg: ToastMessage,
) -> Element<'a, ToastMessage> {
    let c = theme.colors;
    let ring = Canvas::new(CountdownRingProgram {
        frac,
        ring_color: c.primary,
        track_color: with_alpha(c.on_surface_variant, 0.22),
        close_color: c.on_surface_variant,
        hover_bg: c.surface_container_highest,
    })
    .width(Length::Fixed(24.0))
    .height(Length::Fixed(24.0));

    mouse_area(ring)
        .on_press(msg)
        .interaction(mouse::Interaction::Pointer)
        .into()
}

// ───────────────────── Stacked Peeking Deck Layout Widget ─────────────────────

struct DeckCardMeta {
    y: f32,
    scale: f32,
    dx: f32,
    dy: f32,
    visible: bool,
}

struct ToastDeck<'a> {
    cards: Vec<Element<'a, ToastMessage>>,
    metas: Vec<DeckCardMeta>,
    was_hovered: bool,
}

impl<'a> Widget<ToastMessage, iced::Theme, iced::Renderer> for ToastDeck<'a> {
    fn children(&self) -> Vec<Tree> {
        self.cards.iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.cards);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(TOAST_CARD_W), Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let card_lim = Limits::new(
            Size::new(TOAST_CARD_W, 58.0),
            Size::new(TOAST_CARD_W, 240.0),
        );
        let mut nodes = Vec::with_capacity(self.cards.len());
        let mut max_bottom = 0.0f32;
        for (i, card) in self.cards.iter_mut().enumerate() {
            let mut n = card
                .as_widget_mut()
                .layout(&mut tree.children[i], renderer, &card_lim);
            let y = self.metas[i].y;
            n.move_to_mut(Point::new(0.0, y));
            max_bottom = max_bottom.max(y + n.size().height);
            nodes.push(n);
        }
        let h = max_bottom.max(limits.min().height).min(limits.max().height);
        Node::with_children(Size::new(TOAST_CARD_W, h), nodes)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, ToastMessage>,
        viewport: &Rectangle,
    ) {
        if matches!(
            event,
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
        ) {
            let now_hovered = match event {
                Event::Mouse(mouse::Event::CursorLeft) => false,
                _ => {
                    let b = layout.bounds();
                    cursor.is_over(b)
                }
            };
            if now_hovered != self.was_hovered {
                shell.publish(ToastMessage::StackHoverChanged(now_hovered));
            }
        }

        // Dispatch events front-to-back (card 0 is visually on top!)
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        for i in 0..self.cards.len() {
            if !self.metas[i].visible {
                continue;
            }
            self.cards[i].as_widget_mut().update(
                &mut tree.children[i],
                event,
                layouts[i],
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if shell.is_event_captured() {
                break;
            }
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        for i in 0..self.cards.len() {
            if !self.metas[i].visible {
                continue;
            }
            if cursor.is_over(layouts[i].bounds()) {
                return self.cards[i].as_widget().mouse_interaction(
                    &tree.children[i],
                    layouts[i],
                    cursor,
                    viewport,
                    renderer,
                );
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        for i in 0..self.cards.len() {
            self.cards[i].as_widget_mut().operate(
                &mut tree.children[i],
                layouts[i],
                renderer,
                operation,
            );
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

        let layouts: Vec<Layout<'_>> = layout.children().collect();
        // Draw back-to-front so index 0 is on top and peeking cards tuck cleanly underneath!
        for i in (0..self.cards.len()).rev() {
            let m = &self.metas[i];
            if !m.visible {
                continue;
            }
            let b = layouts[i].bounds();
            let needs_tx = (m.scale - 1.0).abs() > 0.002 || m.dx.abs() > 0.15 || m.dy.abs() > 0.15;
            if needs_tx {
                let px = b.center_x();
                let py = b.y + b.height; // Bottom pivot matches QML `transformOrigin: Item.Bottom`
                let tx = Transformation::translate(px + m.dx, py + m.dy)
                    * Transformation::scale(m.scale)
                    * Transformation::translate(-px, -py);
                renderer.with_transformation(tx, |renderer| {
                    self.cards[i].as_widget().draw(
                        &tree.children[i],
                        renderer,
                        theme,
                        style,
                        layouts[i],
                        cursor,
                        viewport,
                    );
                });
            } else {
                self.cards[i].as_widget().draw(
                    &tree.children[i],
                    renderer,
                    theme,
                    style,
                    layouts[i],
                    cursor,
                    viewport,
                );
            }
        }
    }
}
