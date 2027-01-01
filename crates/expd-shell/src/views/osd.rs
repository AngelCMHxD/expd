//! Exact `v2.1.0` `OsdPopup.qml` port (`Layer::Overlay`, `264×68` click-through surface,
//! centered `224×44` `glass_surface_high` pill):
//! - Holds open spring until Wayland `WindowOpened` (with `60ms` fallback) so surface creation
//!   latency never swallows the entrance animation
//! - Entrance: bouncy `SPATIAL_FAST` spring (`scale: 0.84 -> 1.0` anchored at `Bottom`,
//!   `translate_y: +14 -> 0`) + crisp `45ms` fade-in
//! - Live value updates: smooth `SPATIAL_DEFAULT` spring on the `8px` progress bar fill
//! - Exit: `130ms InCubic` (`scale: 1.0 -> 0.84`, `translate_y: 0 -> +14`, `opacity: 1 -> 0`)
//!   with `260ms` DPMS failsafe before destroying the Wayland surface

use expd_ui::icons::{IconName, vector_icon};
use expd_ui::motion::{MotionScale, SPATIAL_DEFAULT, SPATIAL_FAST, Spring};
use expd_ui::theme::{ExpdTheme, with_alpha};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{Space, container, row, text};
use iced::{
    Alignment, Background, Border, Color, Element, Event, Length, Rectangle, Size, Transformation,
    mouse,
};
use std::time::{Duration, Instant};

const OSD_HOLD_DURATION: Duration = Duration::from_millis(1600);
const OPEN_FADE_MS: f32 = 45.0;
const CLOSE_DURATION_MS: f32 = 130.0;
const CLOSE_FAILSAFE_MS: u64 = 260;

#[derive(Debug, Clone, PartialEq)]
pub struct OsdPayload {
    pub icon: IconName,
    pub label: String,
    /// `0.0..=1.0` fill level for the `8px` bar.
    pub value: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OsdPhase {
    Hidden,
    AwaitingMap,
    Open,
    Closing,
}

pub struct OsdState {
    pub surface_id: Option<iced::window::Id>,
    payload: Option<OsdPayload>,
    phase: OsdPhase,
    opened_at: Option<Instant>,
    fade_in_at: Option<Instant>,
    hide_at: Option<Instant>,
    close_started_at: Option<Instant>,
    /// Bouncy open spring (`0.0 -> 1.0`) driving `scale` (`0.84 -> 1.0`) & `translate_y` (`14 -> 0`).
    open_spring: Spring,
    /// Smooth spring for the `8px` bar fill width (`0.0..=1.0`).
    bar_spring: Spring,
    /// Cached opacity (`0.0..=1.0`) and closing progress (`0.0..=1.0`).
    opacity: f32,
    close_t: f32,
}

impl Default for OsdState {
    fn default() -> Self {
        Self {
            surface_id: None,
            payload: None,
            phase: OsdPhase::Hidden,
            opened_at: None,
            fade_in_at: None,
            hide_at: None,
            close_started_at: None,
            open_spring: Spring::new_normalized(0.0, SPATIAL_FAST),
            bar_spring: Spring::new_normalized(0.0, SPATIAL_DEFAULT),
            opacity: 0.0,
            close_t: 0.0,
        }
    }
}

impl OsdState {
    /// Shows or updates the OSD pill. Returns `true` when a new Wayland layer surface must be opened.
    pub fn show(&mut self, payload: OsdPayload) -> bool {
        let now = Instant::now();
        let target_val = payload.value.clamp(0.0, 1.0);
        let is_fresh = self.surface_id.is_none();
        self.payload = Some(payload);
        self.hide_at = Some(now + OSD_HOLD_DURATION);
        self.close_started_at = None;
        self.close_t = 0.0;

        if is_fresh {
            self.bar_spring.snap(target_val);
            self.open_spring.snap(0.0);
            self.opacity = 0.0;
            self.phase = OsdPhase::AwaitingMap;
            self.opened_at = Some(now);
            self.fade_in_at = None;
            true
        } else {
            self.bar_spring.set_target(target_val);
            if self.phase == OsdPhase::Closing || self.phase == OsdPhase::Hidden {
                self.phase = OsdPhase::Open;
                self.fade_in_at = Some(now);
                self.open_spring.set_target(1.0);
            }
            false
        }
    }

    pub fn on_surface_opened(&mut self) {
        if self.phase == OsdPhase::AwaitingMap {
            let now = Instant::now();
            self.phase = OsdPhase::Open;
            self.fade_in_at = Some(now);
            self.open_spring.set_target(1.0);
        }
    }

    pub fn is_animating(&self) -> bool {
        match self.phase {
            OsdPhase::Hidden => false,
            OsdPhase::AwaitingMap | OsdPhase::Closing => true,
            OsdPhase::Open => {
                !self.open_spring.is_settled()
                    || !self.bar_spring.is_settled()
                    || self.opacity < 0.999
            }
        }
    }

    pub fn hide_deadline(&self) -> Option<Instant> {
        self.hide_at
    }

    /// Advances hold timer, springs, and close animation. Returns `Some(surface_id)` when the
    /// Wayland surface should be destroyed.
    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) -> Option<iced::window::Id> {
        if self.phase == OsdPhase::AwaitingMap
            && self
                .opened_at
                .is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_millis(60))
        {
            self.on_surface_opened();
        }

        if let Some(deadline) = self.hide_at
            && now >= deadline
        {
            self.hide_at = None;
            if self.phase == OsdPhase::Open || self.phase == OsdPhase::AwaitingMap {
                self.phase = OsdPhase::Closing;
                self.close_started_at = Some(now);
                self.close_t = 0.0;
            }
        }

        match self.phase {
            OsdPhase::Hidden | OsdPhase::AwaitingMap => {}
            OsdPhase::Open => {
                if dt > 0.0 {
                    self.open_spring.step(dt, scale);
                    self.bar_spring.step(dt, scale);
                }
                if let Some(t0) = self.fade_in_at {
                    let el = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                    let raw = (el / OPEN_FADE_MS).clamp(0.0, 1.0);
                    // OutQuad fade matching `NumberAnimation { duration: 45; easing.type: Easing.OutQuad }`
                    self.opacity = 1.0 - (1.0 - raw) * (1.0 - raw);
                } else {
                    self.opacity = 1.0;
                }
            }
            OsdPhase::Closing => {
                let t0 = self.close_started_at.unwrap_or(now);
                let el_ms = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
                let raw = (el_ms / CLOSE_DURATION_MS).clamp(0.0, 1.0);
                // InCubic scale/translate + OutQuad opacity fade matching v2.1.0 OsdPopup.qml
                self.close_t = raw * raw * raw;
                let fade_raw = (el_ms / 120.0).clamp(0.0, 1.0);
                self.opacity = (1.0 - fade_raw).max(0.0);

                if raw >= 1.0
                    || now.saturating_duration_since(t0) >= Duration::from_millis(CLOSE_FAILSAFE_MS)
                {
                    self.phase = OsdPhase::Hidden;
                    self.payload = None;
                    self.close_started_at = None;
                    self.opacity = 0.0;
                    return self.surface_id.take();
                }
            }
        }

        None
    }

    pub fn view<'a, Message: 'a>(&self, theme: &ExpdTheme) -> Element<'a, Message> {
        let Some(item) = &self.payload else {
            return Space::new().into();
        };
        if self.opacity <= 0.005 {
            return Space::new().into();
        }

        let op = self.opacity.clamp(0.0, 1.0);
        let c = theme.colors;
        let icon_col = with_alpha(if item.muted { c.error } else { c.primary }, op);
        let bar_fill_col = with_alpha(
            if item.muted {
                c.outline_variant
            } else {
                c.primary
            },
            op,
        );
        let bar_track_col = with_alpha(c.surface_container_highest, op);
        let pill_base = c.glass_surface_high();
        let pill_bg = with_alpha(pill_base, pill_base.a * op);
        let border_base = c.glass_border();
        let border_col = with_alpha(border_base, border_base.a * op);
        let fg = with_alpha(c.on_surface, op);

        let bar_frac = self.bar_spring.value().clamp(0.0, 1.0);
        let fill_p = (bar_frac * 1000.0).round() as u16;
        let rem_p = 1000u16.saturating_sub(fill_p);

        let mut track_row = row![];
        if fill_p > 0 {
            track_row = track_row.push(
                container(Space::new().width(Length::Fill).height(8.0))
                    .width(Length::FillPortion(fill_p))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bar_fill_col)),
                        border: Border {
                            radius: 4.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            );
        }
        if rem_p > 0 {
            track_row = track_row.push(Space::new().width(Length::FillPortion(rem_p)).height(8.0));
        }

        let bar = container(track_row)
            .width(Length::Fill)
            .height(Length::Fixed(8.0))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(bar_track_col)),
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

        let label = container(
            text(item.label.clone())
                .size(11.0)
                .font(theme.font_sans_semibold)
                .color(fg)
                .wrapping(text::Wrapping::None),
        )
        .width(Length::Fixed(44.0))
        .align_x(iced::alignment::Horizontal::Right);

        let content = row![vector_icon(item.icon, 17.0, icon_col), bar, label]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);

        let pill = container(content)
            .width(Length::Fixed(224.0))
            .height(Length::Fixed(44.0))
            .padding([0.0, 16.0])
            .center_y(Length::Fixed(44.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(pill_bg)),
                border: Border {
                    color: border_col,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            });

        let (scale, dy) = match self.phase {
            OsdPhase::Closing => {
                let t = self.close_t;
                (1.0 - 0.16 * t, 14.0 * t)
            }
            _ => {
                let p = self.open_spring.value().clamp(0.0, 1.15);
                (0.84 + 0.16 * p, 14.0 * (1.0 - p))
            }
        };

        let transformed: Element<'a, Message> = Element::new(BottomPopTransform {
            content: pill.into(),
            scale,
            dy,
        });

        container(transformed)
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

/// Applies `transformOrigin: Item.Bottom` scale + vertical slide matching `v2.1.0` `OsdPopup.qml`.
struct BottomPopTransform<'a, Message> {
    content: Element<'a, Message>,
    scale: f32,
    dy: f32,
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for BottomPopTransform<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn state(&self) -> tree::State {
        tree::State::None
    }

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
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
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
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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

        if (self.scale - 1.0).abs() > 0.002 || self.dy.abs() > 0.15 {
            let b = layout.bounds();
            let px = b.center_x();
            let py = b.y + b.height;
            let tx = Transformation::translate(px, py + self.dy)
                * Transformation::scale(self.scale)
                * Transformation::translate(-px, -py);
            renderer.with_transformation(tx, |renderer| {
                self.content
                    .as_widget()
                    .draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
            });
        } else {
            self.content
                .as_widget()
                .draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        }
    }
}
