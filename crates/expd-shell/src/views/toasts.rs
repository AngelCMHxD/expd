//! Lazy top-right `NotificationToasts` (`Layer::Overlay`, click-through outside cards).
//! Stacks up to 4 live D-Bus notifications with hover-pause timers, action buttons, dismiss `x`,
//! and automatic Wayland surface destruction once all toasts exit.

use expd_core::notifications::NotificationEntry;
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, Presence};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::transform::SlideWrapper;
use expd_ui::widgets::{ButtonVariant, m3_button, m3_icon_button};
use iced::widget::{Space, column, container, mouse_area, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Vector};
use std::time::{Duration, Instant};

const MAX_VISIBLE_TOASTS: usize = 4;

#[derive(Debug, Clone)]
pub enum ToastMessage {
    Dismiss(u32),
    InvokeAction { id: u32, action_key: String },
    HoverChanged { id: u32, hovered: bool },
}

pub struct ActiveToast {
    pub presence: Presence<NotificationEntry>,
    pub expires_at: Option<Instant>,
    pub remaining: Duration,
    pub hovered: bool,
}

#[derive(Default)]
pub struct ToastsState {
    pub surface_id: Option<iced::window::Id>,
    pub toasts: Vec<ActiveToast>,
}

impl ToastsState {
    /// Push a new incoming notification toast. Returns `true` if the overlay surface needs opening.
    pub fn push(&mut self, entry: NotificationEntry) -> bool {
        let timeout_ms = if entry.timeout_ms <= 0 {
            5000u64
        } else {
            (entry.timeout_ms as u64).clamp(1500, 15000)
        };
        let dur = Duration::from_millis(timeout_ms);

        // Replace existing toast with same ID if updated by sender.
        if let Some(existing) = self.toasts.iter_mut().find(|t| t.presence.item.id == entry.id) {
            existing.presence.item = entry;
            existing.presence.reenter();
            existing.remaining = dur;
            existing.expires_at = (!existing.hovered).then(|| Instant::now() + dur);
            return false;
        }

        self.toasts.insert(
            0,
            ActiveToast {
                presence: Presence::enter(entry, EFFECTS_FAST),
                expires_at: Some(Instant::now() + dur),
                remaining: dur,
                hovered: false,
            },
        );
        if self.toasts.len() > MAX_VISIBLE_TOASTS {
            for extra in &mut self.toasts[MAX_VISIBLE_TOASTS..] {
                extra.presence.begin_exit();
            }
        }
        self.surface_id.is_none()
    }

    pub fn dismiss(&mut self, id: u32) {
        if let Some(t) = self.toasts.iter_mut().find(|t| t.presence.item.id == id) {
            t.presence.begin_exit();
            t.expires_at = None;
        }
    }

    pub fn set_hovered(&mut self, id: u32, hovered: bool) {
        let now = Instant::now();
        if let Some(t) = self.toasts.iter_mut().find(|t| t.presence.item.id == id) {
            if hovered && !t.hovered {
                if let Some(exp) = t.expires_at.take() {
                    t.remaining = exp.saturating_duration_since(now).max(Duration::from_millis(800));
                }
            } else if !hovered && t.hovered {
                t.expires_at = Some(now + t.remaining);
            }
            t.hovered = hovered;
        }
    }

    pub fn is_animating(&self) -> bool {
        self.toasts.iter().any(|t| t.presence.is_animating())
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.toasts.iter().filter_map(|t| t.expires_at).min()
    }

    /// Tick toast timers & exit springs. Returns `Some(surface_id)` if all toasts have exited
    /// and the Wayland surface should be destroyed.
    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) -> Option<iced::window::Id> {
        for t in &mut self.toasts {
            if !t.hovered
                && let Some(exp) = t.expires_at
                && now >= exp
            {
                t.expires_at = None;
                t.presence.begin_exit();
            }
        }
        self.toasts.retain_mut(|t| !t.presence.tick(now, dt, scale));
        if self.toasts.is_empty() {
            return self.surface_id.take();
        }
        None
    }

    pub fn view<'a>(&self, theme: &ExpdTheme) -> Element<'a, ToastMessage> {
        let c = theme.colors;
        let mut stack = column![].spacing(10).width(Length::Fixed(348.0));

        for t in &self.toasts {
            let n = &t.presence.item;
            let p = t.presence.progress.value().clamp(0.0, 1.0);
            let bg = with_alpha(c.glass_surface_high(), p * c.glass_surface_high().a);
            let border_col = with_alpha(
                if n.urgency >= 2 {
                    c.error
                } else {
                    c.glass_border()
                },
                p,
            );
            let fg = with_alpha(c.on_surface, p);
            let sub_fg = with_alpha(c.on_surface_variant, p);
            let id = n.id;

            let header = row![
                vector_icon(
                    if n.urgency >= 2 {
                        IconName::Warning
                    } else {
                        IconName::Bell
                    },
                    15.0,
                    with_alpha(if n.urgency >= 2 { c.error } else { c.primary }, p),
                ),
                text(if n.app_name.is_empty() {
                    "Notification".to_string()
                } else {
                    n.app_name.clone()
                })
                .size(theme.typo.caption)
                .font(theme.font_sans_medium)
                .color(sub_fg),
                Space::new().width(Length::Fill),
                text(n.time_label.clone())
                    .size(theme.typo.caption)
                    .font(theme.font_sans)
                    .color(sub_fg),
                m3_icon_button(
                    IconName::Close,
                    22.0,
                    12.0,
                    false,
                    theme,
                    Some(ToastMessage::Dismiss(id)),
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            let mut body_col = column![header].spacing(4);
            if !n.summary.is_empty() {
                body_col = body_col.push(
                    text(n.summary.clone())
                        .size(theme.typo.body)
                        .font(theme.font_sans_semibold)
                        .color(fg),
                );
            }
            if !n.body.is_empty() {
                let clipped: String = n.body.chars().take(180).collect();
                body_col = body_col.push(
                    text(clipped)
                        .size(theme.typo.label)
                        .font(theme.font_sans)
                        .color(sub_fg),
                );
            }

            if !n.actions.is_empty() {
                let mut actions_row = row![].spacing(6);
                for act in n.actions.iter().take(3) {
                    actions_row = actions_row.push(m3_button(
                        act.label.clone(),
                        None,
                        ButtonVariant::Tonal,
                        theme,
                        Some(ToastMessage::InvokeAction {
                            id,
                            action_key: act.id.clone(),
                        }),
                    ));
                }
                body_col = body_col.push(container(actions_row).padding([4.0, 0.0]));
            }

            let radius_lg = theme.radii.lg;
            let card = container(body_col)
                .width(Length::Fill)
                .padding([10.0, 12.0])
                .style(move |_| container::Style {
                    background: Some(Background::Color(bg)),
                    border: Border {
                        color: border_col,
                        width: 1.0,
                        radius: radius_lg.into(),
                    },
                    ..Default::default()
                });

            let interactive = mouse_area(SlideWrapper::new(card, Vector::new((1.0 - p) * 28.0, 0.0)))
                .on_enter(ToastMessage::HoverChanged { id, hovered: true })
                .on_exit(ToastMessage::HoverChanged { id, hovered: false });

            stack = stack.push(interactive);
        }

        container(stack)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(12.0)
            .align_x(iced::alignment::Horizontal::Right)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::TRANSPARENT)),
                ..Default::default()
            })
            .into()
    }
}
