//! M3 Expressive Wallpaper Picker matching `v2.1.0` `WallpaperPickerContent.qml`.
//!
//! Features:
//! - Header bar with `Animated`/`Static` toggle pill, `Rotate On`/`Rotate Off` toggle pill,
//!   `Shuffle` pill button, and `Refresh` circle icon button
//! - 3-column thumbnail grid with off-thread low-RAM `320×180` cover-cropped RGBA thumbnail
//!   decoding (cleared on close so idle memory stays flat)
//! - Active `2px primary` border + top-right `22×22` primary checkmark badge, top-left media
//!   format badge (`GIF`/`WEBP`/`MP4`), bottom dark filename scrim, and empty state

use expd_core::wallpaper::WallpaperState;
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::widgets::tile::smooth_pill_button;
use iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use iced::widget::{Image, Space, button, column, container, image, row, scrollable, stack, text};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone)]
pub enum WallpaperPickerMessage {
    Apply(String),
    ToggleAnimate,
    ToggleAutoRotate,
    Random,
    Refresh,
}

#[derive(Default)]
pub struct WallpaperPickerState {
    pub thumbs: HashMap<String, Option<image::Handle>>,
    pub in_flight: HashSet<String>,
}

impl WallpaperPickerState {
    pub fn clear_cache(&mut self) {
        self.thumbs.clear();
        self.in_flight.clear();
    }

    pub fn next_paths_to_decode(&mut self, wallpapers: &[String], batch: usize) -> Vec<String> {
        let mut out = Vec::new();
        for p in wallpapers {
            if out.len() >= batch {
                break;
            }
            if !self.thumbs.contains_key(p) && !self.in_flight.contains(p) {
                self.in_flight.insert(p.clone());
                out.push(p.clone());
            }
        }
        out
    }

    pub fn store_thumb(&mut self, path: String, handle: Option<image::Handle>) {
        self.in_flight.remove(&path);
        self.thumbs.insert(path, handle);
    }
}

/// Off-thread low-RAM cover-cropped thumbnail decoder (`320×180` max RGBA).
pub fn decode_thumbnail_blocking(path: &str) -> Option<image::Handle> {
    if WallpaperState::is_video_file(path) {
        return None;
    }
    let img = ::image::open(path).ok()?;
    let thumb = img.resize_to_fill(320, 180, ::image::imageops::FilterType::Triangle);
    let rgba = thumb.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(image::Handle::from_rgba(w, h, rgba.into_raw()))
}

fn file_basename(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

fn media_badge(path: &str) -> Option<String> {
    if !WallpaperState::is_animated_file(path) {
        return None;
    }
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_uppercase())
}

pub fn view<'a>(
    state: &'a WallpaperPickerState,
    wp: &'a WallpaperState,
    theme: &ExpdTheme,
) -> Element<'a, WallpaperPickerMessage> {
    let c = &theme.colors;

    // ── Header Bar ──
    let anim_btn = smooth_pill_button(
        row![
            vector_icon(
                if wp.animate {
                    IconName::Play
                } else {
                    IconName::Pause
                },
                12.0,
                if wp.animate {
                    c.on_primary_container
                } else {
                    c.on_surface_variant
                },
            ),
            text(if wp.animate { "Animated" } else { "Static" })
                .size(11)
                .font(theme.font_sans_medium)
                .color(if wp.animate {
                    c.on_primary_container
                } else {
                    c.on_surface
                }),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        Length::Shrink,
        30.0,
        10.0,
        if wp.animate {
            c.primary_container
        } else {
            c.surface_container_high
        },
        if wp.animate {
            c.primary_container
        } else {
            c.surface_container_highest
        },
        WallpaperPickerMessage::ToggleAnimate,
    );

    let rot_btn = smooth_pill_button(
        row![
            vector_icon(
                IconName::Refresh,
                12.0,
                if wp.auto_rotate {
                    c.on_primary_container
                } else {
                    c.on_surface_variant
                },
            ),
            text(if wp.auto_rotate {
                "Rotate On"
            } else {
                "Rotate Off"
            })
            .size(11)
            .font(theme.font_sans_medium)
            .color(if wp.auto_rotate {
                c.on_primary_container
            } else {
                c.on_surface_variant
            }),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        Length::Shrink,
        30.0,
        10.0,
        if wp.auto_rotate {
            c.primary_container
        } else {
            c.surface_container_high
        },
        if wp.auto_rotate {
            c.primary_container
        } else {
            c.surface_container_highest
        },
        WallpaperPickerMessage::ToggleAutoRotate,
    );

    let shuffle_btn = smooth_pill_button(
        row![
            vector_icon(IconName::Shuffle, 12.0, c.on_surface),
            text("Shuffle")
                .size(11)
                .font(theme.font_sans_medium)
                .color(c.on_surface),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        Length::Shrink,
        30.0,
        10.0,
        c.surface_container_high,
        c.surface_container_highest,
        WallpaperPickerMessage::Random,
    );

    let refresh_btn = smooth_pill_button(
        vector_icon(IconName::Refresh, 14.0, c.on_surface),
        Length::Fixed(30.0),
        30.0,
        0.0,
        c.surface_container_high,
        c.surface_container_highest,
        WallpaperPickerMessage::Refresh,
    );

    let header = row![
        vector_icon(IconName::Wallpaper, 18.0, c.primary),
        text("Wallpapers")
            .size(15)
            .font(theme.font_sans_semibold)
            .color(c.on_surface),
        Space::new().width(Length::Fill),
        anim_btn,
        rot_btn,
        shuffle_btn,
        refresh_btn,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    // ── Thumbnail Grid or Empty State ──
    let body: Element<'a, WallpaperPickerMessage> = if wp.wallpapers.is_empty() {
        container(
            column![
                vector_icon(IconName::Wallpaper, 28.0, c.on_surface_variant),
                text("No wallpapers found")
                    .size(13)
                    .font(theme.font_sans_medium)
                    .color(c.on_surface_variant),
                text(if wp.dir.is_empty() {
                    "~/Pictures/Wallpapers".to_string()
                } else {
                    wp.dir.clone()
                })
                .size(11)
                .font(theme.font_mono)
                .color(with_alpha(c.on_surface_variant, 0.7)),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else {
        let cols = 3usize;
        let cell_h = 124.0;
        let mut grid_rows = column![].spacing(10).width(Length::Fill);

        for chunk in wp.wallpapers.chunks(cols) {
            let mut r = row![].spacing(10).width(Length::Fill);
            for path in chunk {
                r = r.push(thumb_card(state, path, wp.current == *path, cell_h, theme));
            }
            for _ in chunk.len()..cols {
                r = r.push(Space::new().width(Length::Fill).height(Length::Fixed(cell_h)));
            }
            grid_rows = grid_rows.push(r);
        }

        scrollable(grid_rows)
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new().width(5).scroller_width(5),
            ))
            .into()
    };

    column![header, body]
        .spacing(14)
        .padding(Padding::from(20.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn thumb_card<'a>(
    state: &'a WallpaperPickerState,
    path: &'a str,
    is_current: bool,
    cell_h: f32,
    theme: &ExpdTheme,
) -> Element<'a, WallpaperPickerMessage> {
    let c = &theme.colors;
    let base_name = file_basename(path);
    let badge = media_badge(path);

    let img_layer: Element<'a, WallpaperPickerMessage> = match state.thumbs.get(path) {
        Some(Some(handle)) => Image::new(handle.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Cover)
            .border_radius(if is_current { 12.0 } else { 14.0 })
            .into(),
        _ => container(vector_icon(
            IconName::Wallpaper,
            24.0,
            with_alpha(c.on_surface_variant, 0.45),
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style({
            let bg = c.surface_container_high;
            move |_| container::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    radius: if is_current { 12.0 } else { 14.0 }.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .into(),
    };

    // Top badges overlay (media format left + check badge right)
    let mut top_row = row![].align_y(Alignment::Center).width(Length::Fill);
    if let Some(b) = badge {
        let surf_bg = with_alpha(c.surface, 0.78);
        let prim = c.primary;
        top_row = top_row.push(
            container(
                text(b)
                    .size(9)
                    .font(theme.font_sans_bold)
                    .color(prim),
            )
            .height(Length::Fixed(18.0))
            .padding(Padding {
                top: 0.0,
                right: 5.0,
                bottom: 0.0,
                left: 5.0,
            })
            .center_y(Length::Fixed(18.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(surf_bg)),
                border: Border {
                    radius: 6.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }
    top_row = top_row.push(Space::new().width(Length::Fill));
    if is_current {
        let prim = c.primary;
        top_row = top_row.push(
            container(vector_icon(IconName::Check, 12.0, c.on_primary))
                .width(Length::Fixed(22.0))
                .height(Length::Fixed(22.0))
                .center_x(Length::Fixed(22.0))
                .center_y(Length::Fixed(22.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(prim)),
                    border: Border {
                        radius: 11.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        );
    }

    // Bottom filename scrim
    let scrim_r = if is_current { 12.0 } else { 14.0 };
    let scrim = container(
        text(base_name)
            .size(10)
            .font(theme.font_sans_medium)
            .color(Color::WHITE)
            .wrapping(text::Wrapping::None)
            .ellipsize(Ellipsize::Middle(EllipsizeHeightLimit::Lines(1))),
    )
    .width(Length::Fill)
    .height(Length::Fixed(26.0))
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 8.0,
    })
    .center_y(Length::Fixed(26.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.68))),
        border: Border {
            radius: iced::border::Radius {
                top_left: 0.0,
                top_right: 0.0,
                bottom_right: scrim_r,
                bottom_left: scrim_r,
            },
            ..Default::default()
        },
        ..Default::default()
    });

    let overlay_col = column![
        container(top_row).padding(Padding::from(8.0)),
        Space::new().height(Length::Fill),
        scrim,
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    let card_inner = stack![img_layer, overlay_col]
        .width(Length::Fill)
        .height(Length::Fill);

    let bg = c.surface_container_high;
    let prim = c.primary;
    let outline = c.outline_variant;

    button(card_inner)
        .width(Length::Fill)
        .height(Length::Fixed(cell_h))
        .padding(if is_current { 2 } else { 0 })
        .on_press(WallpaperPickerMessage::Apply(path.to_string()))
        .style(move |_t, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    color: if is_current {
                        prim
                    } else if hovered {
                        outline
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if is_current {
                        2.0
                    } else if hovered {
                        1.0
                    } else {
                        0.0
                    },
                    radius: 14.0.into(),
                },
                ..Default::default()
            }
        })
        .into()
}
