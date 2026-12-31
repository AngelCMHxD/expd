//! Lazy bottom-center `OsdPopup` (`Layer::Overlay`, `keyboard = None`, empty `input_zone` click-through).
//! Automatically shows on volume, mute, mic mute, or brightness changes and destroys its Wayland
//! surface cleanly once the exit spring settles.

use expd_ui::icons::{IconName, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, Presence, PresenceState};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::transform::SlideWrapper;
use iced::widget::{Space, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Vector};
use std::time::{Duration, Instant};

const OSD_HOLD_DURATION: Duration = Duration::from_millis(1600);

#[derive(Debug, Clone, PartialEq)]
pub struct OsdPayload {
    pub icon: IconName,
    pub label: String,
    /// `0.0..=1.0` (or up to `1.5` for over-amplified audio), `None` for status-only pills.
    pub value: Option<f32>,
    pub muted: bool,
}

#[derive(Default)]
pub struct OsdState {
    pub surface_id: Option<iced::window::Id>,
    pub presence: Option<Presence<OsdPayload>>,
    hide_at: Option<Instant>,
}

impl OsdState {
    pub fn show(&mut self, payload: OsdPayload) -> bool {
        let mut need_open = false;
        self.hide_at = Some(Instant::now() + OSD_HOLD_DURATION);
        if let Some(p) = &mut self.presence {
            p.item = payload;
            p.reenter();
        } else {
            self.presence = Some(Presence::enter(payload, EFFECTS_FAST));
            if self.surface_id.is_none() {
                need_open = true;
            }
        }
        need_open
    }

    pub fn is_animating(&self) -> bool {
        self.presence.as_ref().is_some_and(|p| p.is_animating())
    }

    pub fn hide_deadline(&self) -> Option<Instant> {
        self.hide_at
    }

    /// Tick OSD hold deadline & exit spring. Returns `Some(surface_id)` if the Wayland surface
    /// should now be destroyed.
    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) -> Option<iced::window::Id> {
        if let Some(deadline) = self.hide_at
            && now >= deadline
        {
            self.hide_at = None;
            if let Some(p) = &mut self.presence {
                p.begin_exit();
            }
        }
        if let Some(p) = &mut self.presence
            && p.tick(now, dt, scale)
        {
            self.presence = None;
            return self.surface_id.take();
        }
        None
    }

    pub fn view<'a, Message: 'a>(&self, theme: &ExpdTheme) -> Element<'a, Message> {
        let Some(pres) = &self.presence else {
            return Space::new().into();
        };
        let p = pres.progress.value().clamp(0.0, 1.0);
        let item = &pres.item;
        let c = theme.colors;
        let accent = if item.muted { c.error } else { c.primary };
        let bg = with_alpha(c.glass_surface(), p * c.glass_surface().a);
        let border_col = with_alpha(c.glass_border(), p * c.glass_border().a);
        let fg = with_alpha(c.on_surface, p);

        let mut content = row![vector_icon(item.icon, 20.0, with_alpha(accent, p))]
            .spacing(12)
            .align_y(Alignment::Center);

        if let Some(val) = item.value {
            let frac = val.clamp(0.0, 1.0);
            let fill_p = (frac * 1000.0).round().max(1.0) as u16;
            let rem_p = 1000u16.saturating_sub(fill_p);
            let bar_fill = with_alpha(accent, p);
            let bar_track = with_alpha(c.surface_container_highest, p);

            let mut track_row = row![
                container(Space::new().width(Length::Fill).height(8.0))
                    .width(Length::FillPortion(fill_p))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bar_fill)),
                        border: Border {
                            radius: 4.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
            ];
            if rem_p > 0 {
                track_row = track_row.push(Space::new().width(Length::FillPortion(rem_p)).height(8.0));
            }

            let bar = container(track_row)
                .width(Length::Fixed(148.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(bar_track)),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });
            content = content.push(bar);
            content = content.push(
                text(format!("{}%", (val * 100.0).round() as i32))
                    .size(theme.typo.label)
                    .font(theme.font_sans_semibold)
                    .color(fg)
                    .width(Length::Fixed(38.0)),
            );
        } else {
            content = content.push(
                text(item.label.clone())
                    .size(theme.typo.body)
                    .font(theme.font_sans_medium)
                    .color(fg),
            );
        }

        let slide_y = (1.0 - p)
            * if pres.state == PresenceState::Exiting {
                16.0
            } else {
                20.0
            };

        let card = container(content)
            .padding([10.0, 18.0])
            .style(move |_| container::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    color: border_col,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            });

        container(SlideWrapper::new(card, Vector::new(0.0, slide_y)))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::TRANSPARENT)),
                ..Default::default()
            })
            .into()
    }
}
