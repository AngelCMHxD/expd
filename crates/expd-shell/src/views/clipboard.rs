//! Lazy-loaded M3 Expressive Clipboard History popup matching `v2.1.0` `ClipboardPopup.qml`.
//!
//! Backed directly by `expd-core`'s native `wl-clipboard-rs` watcher (`CoreSnapshots.clipboard`).

use expd_core::clipboard::ClipboardEntryView;
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::motion::{MotionScale, Spring, SpringPreset};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::widgets::tile::smooth_pill_button;
use iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use expd_ui::{UiInteractionEvent, emit_ui_interaction};
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{
    Id, Image, Space, column, container, image, mouse_area, row, scrollable, text, text_input,
};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Event, Length, Padding, Point,
    Rectangle, Shadow, Size, Transformation, Vector, mouse, window,
};
use std::time::{Duration, Instant};

const CARD_W: f32 = 448.0;
const CARD_H: f32 = 468.0;
const CARD_TOP_Y: f32 = 46.0;

const CLIP_POP: SpringPreset = SpringPreset {
    stiffness: 470.0,
    damping: 26.0,
};
const OPEN_FADE_MS: f32 = 90.0;
const CLOSE_FADE_MS: f32 = 110.0;
const CLOSE_MOTION_MS: f32 = 120.0;

pub fn clipboard_search_id() -> Id {
    Id::new("expd-clipboard-search-input")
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

#[derive(Debug, Clone)]
pub enum ClipboardMessage {
    SurfaceConfigured,
    BackdropClicked,
    QueryChanged(String),
    HoverIndex(usize),
    PickIndex(usize),
    PickSelected,
    DeleteEntry(String),
    ClearAll,
}

#[derive(Debug, Clone)]
pub enum ClipboardSurfaceAction {
    None,
    Open,
    Close(window::Id),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClipPhase {
    Hidden,
    AwaitingConfigure,
    Open,
    Closing,
}

pub struct ClipboardPopupState {
    pub surface_id: Option<window::Id>,
    pub query: String,
    pub selected_idx: usize,
    phase: ClipPhase,
    pub awaiting_surface_map: bool,
    surface_opened_at: Option<Instant>,
    fade_in_at: Option<Instant>,
    close_started_at: Option<Instant>,
    open_spring: Spring,
    opacity: f32,
    close_t: f32,
}

impl Default for ClipboardPopupState {
    fn default() -> Self {
        Self {
            surface_id: None,
            query: String::new(),
            selected_idx: 0,
            phase: ClipPhase::Hidden,
            awaiting_surface_map: false,
            surface_opened_at: None,
            fade_in_at: None,
            close_started_at: None,
            open_spring: Spring::new_normalized(0.0, CLIP_POP),
            opacity: 0.0,
            close_t: 0.0,
        }
    }
}

impl ClipboardPopupState {
    pub fn is_open(&self) -> bool {
        matches!(self.phase, ClipPhase::AwaitingConfigure | ClipPhase::Open)
    }

    pub fn toggle(&mut self) -> ClipboardSurfaceAction {
        if self.is_open() {
            self.close()
        } else {
            self.open()
        }
    }

    pub fn open(&mut self) -> ClipboardSurfaceAction {
        let now = Instant::now();
        self.query.clear();
        self.selected_idx = 0;
        self.close_started_at = None;
        self.close_t = 0.0;
        emit_ui_interaction(UiInteractionEvent::PanelOpen);

        if self.surface_id.is_some() {
            self.phase = ClipPhase::Open;
            self.fade_in_at = Some(now);
            self.open_spring.set_target(1.0);
            return ClipboardSurfaceAction::None;
        }
        self.phase = ClipPhase::AwaitingConfigure;
        self.awaiting_surface_map = true;
        self.surface_opened_at = Some(now);
        self.fade_in_at = None;
        self.opacity = 0.0;
        self.open_spring.snap(0.0);
        ClipboardSurfaceAction::Open
    }

    pub fn on_surface_configured(&mut self) {
        if self.awaiting_surface_map {
            self.awaiting_surface_map = false;
            self.surface_opened_at = None;
            if self.phase == ClipPhase::AwaitingConfigure {
                self.phase = ClipPhase::Open;
                self.fade_in_at = Some(Instant::now());
                self.open_spring.snap(0.0);
                self.open_spring.set_target(1.0);
            }
        }
    }

    pub fn close(&mut self) -> ClipboardSurfaceAction {
        if self.phase == ClipPhase::Hidden && self.surface_id.is_none() {
            return ClipboardSurfaceAction::None;
        }
        emit_ui_interaction(UiInteractionEvent::PanelClose);
        if self.surface_id.is_some() {
            if self.phase == ClipPhase::AwaitingConfigure {
                return self.finish_close();
            }
            self.phase = ClipPhase::Closing;
            self.close_started_at = Some(Instant::now());
            self.close_t = 0.0;
            return ClipboardSurfaceAction::None;
        }
        self.finish_close()
    }

    fn finish_close(&mut self) -> ClipboardSurfaceAction {
        self.phase = ClipPhase::Hidden;
        self.awaiting_surface_map = false;
        self.surface_opened_at = None;
        self.fade_in_at = None;
        self.close_started_at = None;
        self.opacity = 0.0;
        self.close_t = 0.0;
        self.open_spring.snap(0.0);
        if let Some(id) = self.surface_id.take() {
            ClipboardSurfaceAction::Close(id)
        } else {
            ClipboardSurfaceAction::None
        }
    }

    pub fn is_animating(&self) -> bool {
        self.awaiting_surface_map
            || self.phase == ClipPhase::Closing
            || self.fade_in_at.is_some()
            || !self.open_spring.is_settled()
    }

    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) -> ClipboardSurfaceAction {
        if self.awaiting_surface_map
            && let Some(t0) = self.surface_opened_at
            && now.saturating_duration_since(t0) >= Duration::from_millis(90)
        {
            self.on_surface_configured();
        }

        match self.phase {
            ClipPhase::Hidden | ClipPhase::AwaitingConfigure => {}
            ClipPhase::Open => {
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
                }
            }
            ClipPhase::Closing => {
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
        ClipboardSurfaceAction::None
    }

    pub fn filtered<'a>(&self, entries: &'a [ClipboardEntryView]) -> Vec<&'a ClipboardEntryView> {
        let q = self.query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return entries.iter().collect();
        }
        entries
            .iter()
            .filter(|e| e.preview.to_ascii_lowercase().contains(&q))
            .collect()
    }

    pub fn move_selection(&mut self, delta: i32, entries: &[ClipboardEntryView]) {
        let len = self.filtered(entries).len();
        if len == 0 {
            self.selected_idx = 0;
            return;
        }
        self.selected_idx = (self.selected_idx as i32 + delta).clamp(0, (len - 1) as i32) as usize;
    }
}

pub fn view<'a>(
    state: &'a ClipboardPopupState,
    entries: &'a [ClipboardEntryView],
    theme: &ExpdTheme,
) -> Element<'a, ClipboardMessage> {
    let fade_p = state.opacity.clamp(0.0, 1.0);
    let faded = theme.with_opacity(fade_p);
    let c = &faded.colors;
    let filtered = state.filtered(entries);

    // ── Header ──
    let mut header = row![
        vector_icon(IconName::Clipboard, 16.0, c.primary),
        text("Clipboard")
            .size(15)
            .font(theme.font_sans_semibold)
            .color(c.on_surface),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    if !entries.is_empty() {
        header = header.push(
            text(format!("({})", entries.len()))
                .size(11)
                .font(theme.font_mono)
                .color(c.on_surface_variant),
        );
    }
    header = header.push(Space::new().width(Length::Fill));

    if !entries.is_empty() {
        header = header.push(smooth_pill_button(
            text("Clear all")
                .size(11)
                .font(theme.font_sans_medium)
                .color(c.on_surface_variant),
            Length::Shrink,
            28.0,
            10.0,
            c.surface_container_high,
            with_alpha(c.error, 0.22),
            ClipboardMessage::ClearAll,
        ));
    }

    // ── Search Pill (height: 40, radius: 20) ──
    let fg_surf = c.on_surface;
    let fg_var = c.on_surface_variant;
    let prim_cont = c.primary_container;
    let search_input = text_input("Search clipboard history...", &state.query)
        .id(clipboard_search_id())
        .size(13)
        .font(theme.font_sans)
        .padding(Padding::from(0.0))
        .width(Length::Fill)
        .on_input(ClipboardMessage::QueryChanged)
        .on_submit(ClipboardMessage::PickSelected)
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
        row![
            vector_icon(IconName::Search, 15.0, c.primary),
            search_input,
        ]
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

    // ── Entries List or Empty State ──
    let body: Element<'a, ClipboardMessage> = if filtered.is_empty() {
        container(
            column![
                vector_icon(
                    IconName::Clipboard,
                    28.0,
                    with_alpha(c.on_surface_variant, 0.45),
                ),
                text(if state.query.trim().is_empty() {
                    "Clipboard history is empty"
                } else {
                    "No matching clipboard entries"
                })
                .size(12)
                .color(c.on_surface_variant),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else {
        let mut col = column![].spacing(6).width(Length::Fill);
        for (idx, entry) in filtered.iter().enumerate() {
            let is_sel = idx == state.selected_idx;
            let row_h = if entry.is_image { 80.0 } else { 48.0 };

            let leading: Element<'a, ClipboardMessage> = if entry.is_image {
                let raw_path = entry.image_path.trim_start_matches("file://");
                let thumb_bg = c.surface_container_highest;
                container(
                    Image::new(image::Handle::from_path(raw_path))
                        .width(Length::Fixed(72.0))
                        .height(Length::Fixed(60.0))
                        .content_fit(ContentFit::Cover)
                        .border_radius(10.0),
                )
                .width(Length::Fixed(72.0))
                .height(Length::Fixed(60.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(thumb_bg)),
                    border: Border {
                        radius: 10.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
            } else {
                let badge_bg = if is_sel {
                    with_alpha(c.on_primary_container, 0.14)
                } else {
                    c.surface_container_highest
                };
                let badge_fg = if is_sel {
                    c.on_primary_container
                } else {
                    c.on_surface_variant
                };
                container(vector_icon(IconName::FileText, 13.0, badge_fg))
                    .width(Length::Fixed(28.0))
                    .height(Length::Fixed(28.0))
                    .center_x(Length::Fixed(28.0))
                    .center_y(Length::Fixed(28.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(badge_bg)),
                        border: Border {
                            radius: 14.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .into()
            };

            let preview_text: String = if entry.is_image {
                entry.preview.clone()
            } else {
                entry
                    .preview
                    .lines()
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(96)
                    .collect()
            };

            let fg = if is_sel {
                c.on_primary_container
            } else {
                c.on_surface
            };

            let del_btn = smooth_pill_button(
                vector_icon(
                    IconName::Close,
                    12.0,
                    if is_sel {
                        c.on_primary_container
                    } else {
                        c.on_surface_variant
                    },
                ),
                Length::Fixed(26.0),
                26.0,
                0.0,
                Color::TRANSPARENT,
                with_alpha(c.error, 0.22),
                ClipboardMessage::DeleteEntry(entry.id.clone()),
            );

            let content_click = mouse_area(
                row![
                    leading,
                    text(preview_text)
                        .size(12)
                        .font(if is_sel {
                            theme.font_sans_medium
                        } else {
                            theme.font_sans
                        })
                        .color(fg)
                        .width(Length::Fill)
                        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(
                            if entry.is_image { 1 } else { 2 },
                        ))),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
            )
            .on_enter(ClipboardMessage::HoverIndex(idx))
            .on_press(ClipboardMessage::PickIndex(idx))
            .interaction(mouse::Interaction::Pointer);

            let row_bg = if is_sel {
                c.primary_container
            } else {
                c.surface_container
            };

            let card = container(
                row![content_click, del_btn]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fixed(row_h))
            .padding(Padding {
                top: 0.0,
                right: 8.0,
                bottom: 0.0,
                left: 12.0,
            })
            .center_y(Length::Fixed(row_h))
            .style(move |_| container::Style {
                background: Some(Background::Color(row_bg)),
                border: Border {
                    radius: 16.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

            col = col.push(card);
        }

        scrollable(col)
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new().width(5).scroller_width(5),
            ))
            .into()
    };

    let bg = c.glass_surface_high();
    let border_col = c.glass_border();
    let card = container(
        column![header, search_pill, body]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fixed(CARD_W))
    .height(Length::Fixed(CARD_H))
    .padding(Padding::from(18.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 28.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(Color::BLACK, 0.30 * fade_p),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 26.0,
        },
        ..Default::default()
    });

    let (scale, dy) = if state.phase == ClipPhase::Closing {
        let t = state.close_t;
        (1.0 - 0.08 * t, -14.0 * t)
    } else {
        let p = state.open_spring.value().clamp(0.0, 1.15);
        (0.92 + 0.08 * p, -16.0 * (1.0 - p))
    };

    Element::new(ClipboardHost {
        card: card.into(),
        awaiting_surface_map: state.awaiting_surface_map,
        scale,
        dy,
        fade_p,
    })
}

#[derive(Default)]
struct ClipboardHostState {
    notified_configured: bool,
}

struct ClipboardHost<'a> {
    card: Element<'a, ClipboardMessage>,
    awaiting_surface_map: bool,
    scale: f32,
    dy: f32,
    fade_p: f32,
}

impl<'a> Widget<ClipboardMessage, iced::Theme, iced::Renderer> for ClipboardHost<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ClipboardHostState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ClipboardHostState::default())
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
        let x = ((vp.width - sz.width) * 0.5).max(12.0);
        let y = CARD_TOP_Y.min((vp.height - sz.height - 12.0).max(12.0));
        card_node.move_to_mut(Point::new(x, y));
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
        shell: &mut Shell<'_, ClipboardMessage>,
        viewport: &Rectangle,
    ) {
        let card_layout = layout.children().next().unwrap();
        let card_bounds = card_layout.bounds();

        if let Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left | mouse::Button::Right,
        )) = event
            && !cursor.is_over(card_bounds)
            && cursor.position().is_some()
        {
            shell.publish(ClipboardMessage::BackdropClicked);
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

        let state = tree.state.downcast_mut::<ClipboardHostState>();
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
            shell.publish(ClipboardMessage::SurfaceConfigured);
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
        let scale = self.scale.clamp(0.86, 1.06);
        let dy = self.dy;

        if (scale - 1.0).abs() > 0.002 || dy.abs() > 0.15 {
            let pivot_x = b.center_x();
            let pivot_y = b.y;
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
