//! Exact `v2.1.0` `NotificationsShadeContent` & `NotificationGroupCard` (`388px` wide):
//! - Opens straight into the `92px` empty-state card or the rounded `22px` M3E grouped
//!   notification stack (`3px` gap, `22px` outer / `6px` inner radii, hidden scrollbar)
//! - Smooth `AnimatedReveal` height & opacity springs when expanding/collapsing groups and
//!   individual notifications (syncs cleanly with `MorphBox`)
//! - Android 17 Overflow Shelf at the bottom of the scroll viewport: shows `18×18` app icons
//!   of groups scrolled below the fold inside a `40px` `radius: 20` rounded pill (masking the
//!   bottom edge cleanly and scrolling down `+200px` on click)
//! - True circular context avatars (`border_radius(18.0)`) with `16×16` corner app badges,
//!   centered `smooth_pill_button` `[ N v/^ ]` group badges, rounded `BigPicture` attachments,
//!   M3E text action links, and `[DND 48×38] [Clear all Fill×38] [Settings 48×38]` footer

use expd_core::notifications::NotificationEntry;
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::motion::{EFFECTS_FAST, MotionScale, Spring, SpringPreset};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::widgets::smooth_pill_button;
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::border::Radius;
use iced::widget::{
    Space, button, column, container, image, mouse_area, row, scrollable, stack, svg, text,
};
use iced::{
    Alignment, Background, Border, ContentFit, Element, Event, Length, Padding, Rectangle, Size,
    mouse, window,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

const MAX_LIST_HEIGHT: f32 = 460.0;
const REVEAL_SPRING: SpringPreset = SpringPreset {
    stiffness: 420.0,
    damping: 30.0,
};

pub fn notif_scroll_id() -> iced::widget::Id {
    iced::widget::Id::new("expd-notif-shade-scroll")
}

#[derive(Debug, Clone)]
pub enum NotificationsShadeMessage {
    ToggleGroup(String),
    ToggleItemExpand(u32),
    OpenItem {
        id: u32,
        desktop_entry: String,
        app_name: String,
        has_default_action: bool,
    },
    InvokeAction {
        id: u32,
        action_key: String,
    },
    DismissItem(u32),
    DismissGroup(Vec<u32>),
    ClearAll,
    ToggleDnd,
    OpenQuickSettings,
    Scrolled {
        offset_y: f32,
        viewport_h: f32,
        content_h: f32,
    },
    ScrollShelfDown,
}

#[derive(Debug)]
pub struct NotificationsShadeState {
    pub expanded_groups: HashSet<String>,
    pub expanded_items: HashSet<u32>,
    pub scroll_y: f32,
    pub viewport_h: f32,
    pub content_h: f32,
    pub has_scroll_metrics: bool,
    shelf_t: Spring,
}

impl Default for NotificationsShadeState {
    fn default() -> Self {
        Self {
            expanded_groups: HashSet::new(),
            expanded_items: HashSet::new(),
            scroll_y: 0.0,
            viewport_h: MAX_LIST_HEIGHT,
            content_h: 0.0,
            has_scroll_metrics: false,
            shelf_t: Spring::new_normalized(0.0, EFFECTS_FAST),
        }
    }
}

impl NotificationsShadeState {
    pub fn sync_shelf_target(&mut self, notifications: &[NotificationEntry], snap: bool) {
        let groups = group_notifications(notifications);
        let has_overflow = !overflowing_groups(&groups, self).is_empty();
        let target = if has_overflow { 1.0 } else { 0.0 };
        if snap {
            self.shelf_t.snap(target);
        } else if (self.shelf_t.target() - target).abs() > 0.01 {
            self.shelf_t.set_target(target);
        }
    }

    pub fn toggle_group(&mut self, key: &str, notifications: &[NotificationEntry]) {
        if !self.expanded_groups.remove(key) {
            self.expanded_groups.insert(key.to_string());
        }
        self.has_scroll_metrics = false;
        self.sync_shelf_target(notifications, false);
    }

    pub fn toggle_item(&mut self, id: u32, notifications: &[NotificationEntry]) {
        if !self.expanded_items.remove(&id) {
            self.expanded_items.insert(id);
        }
        self.has_scroll_metrics = false;
        self.sync_shelf_target(notifications, false);
    }

    pub fn on_scrolled(
        &mut self,
        offset_y: f32,
        viewport_h: f32,
        content_h: f32,
        notifications: &[NotificationEntry],
    ) {
        self.scroll_y = offset_y.max(0.0);
        self.viewport_h = viewport_h.max(1.0);
        self.content_h = content_h.max(0.0);
        self.has_scroll_metrics = true;
        self.sync_shelf_target(notifications, false);
    }

    pub fn reset_scroll(&mut self, notifications: &[NotificationEntry]) {
        self.scroll_y = 0.0;
        self.has_scroll_metrics = false;
        self.sync_shelf_target(notifications, true);
    }

    pub fn next_shelf_scroll_y(&self) -> f32 {
        let max_y = (self.content_h - self.viewport_h).max(0.0);
        if max_y > 0.0 {
            (self.scroll_y + 200.0).min(max_y)
        } else {
            self.scroll_y + 200.0
        }
    }

    pub fn is_animating(&self) -> bool {
        !self.shelf_t.is_settled()
    }

    pub fn tick(&mut self, dt: f32, notifications: &[NotificationEntry], scale: MotionScale) {
        self.sync_shelf_target(notifications, false);
        if dt > 0.0 {
            self.shelf_t.step(dt, scale);
        }
    }
}

struct NotifGroup<'a> {
    app_key: String,
    app_name: String,
    latest_time: String,
    items: Vec<&'a NotificationEntry>,
}

fn group_notifications(items: &[NotificationEntry]) -> Vec<NotifGroup<'_>> {
    let mut index_map: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<NotifGroup<'_>> = Vec::new();

    for n in items {
        let app_name = if n.app_name.is_empty() {
            "Notification"
        } else {
            n.app_name.as_str()
        };
        let key = app_name.to_ascii_lowercase();
        if let Some(&idx) = index_map.get(&key) {
            groups[idx].items.push(n);
        } else {
            let idx = groups.len();
            index_map.insert(key.clone(), idx);
            groups.push(NotifGroup {
                app_key: key,
                app_name: app_name.to_string(),
                latest_time: n.time_label.clone(),
                items: vec![n],
            });
        }
    }
    groups
}

/// Estimate each group card's rendered height so we know which groups sit below the scroll fold
/// immediately (both before the first scroll event and as the user scrolls).
fn estimate_group_height(grp: &NotifGroup<'_>, state: &NotificationsShadeState) -> f32 {
    if grp.items.len() == 1 {
        let n = grp.items[0];
        let exp = state.expanded_items.contains(&n.id);
        let mut h: f32 = 24.0 + 24.0; // padding + header/title
        if !n.body.is_empty() {
            h += if exp { 36.0 } else { 16.0 };
        }
        if exp {
            if !n.attachment_path.is_empty() {
                h += 140.0;
            }
            if !n.actions.is_empty() {
                h += 24.0;
            }
        }
        h.max(60.0)
    } else if state.expanded_groups.contains(&grp.app_key) {
        let mut h = 44.0; // group header
        for n in &grp.items {
            let exp = state.expanded_items.contains(&n.id);
            let mut rh = 20.0 + 20.0;
            if !n.body.is_empty() {
                rh += if exp { 36.0 } else { 16.0 };
            }
            if exp && !n.attachment_path.is_empty() {
                rh += 140.0;
            }
            if exp && !n.actions.is_empty() {
                rh += 24.0;
            }
            h += 1.0 + rh;
        }
        h
    } else {
        let preview_lines = grp.items.len().min(2) as f32;
        (24.0 + 24.0 + preview_lines * 19.0).max(66.0)
    }
}

/// Returns indices of groups whose cards extend below the visible scroll fold (for the A17 Overflow Shelf).
fn overflowing_groups(groups: &[NotifGroup<'_>], state: &NotificationsShadeState) -> Vec<usize> {
    if groups.is_empty() {
        return Vec::new();
    }
    let mut y = 0.0f32;
    let mut spans = Vec::with_capacity(groups.len());
    for (i, grp) in groups.iter().enumerate() {
        let h = estimate_group_height(grp, state);
        spans.push((i, y, y + h));
        y += h + if i + 1 < groups.len() { 3.0 } else { 0.0 };
    }
    let total_h = if state.has_scroll_metrics && state.content_h > 1.0 {
        state.content_h
    } else {
        y
    };
    let cy = state.scroll_y;
    if total_h <= MAX_LIST_HEIGHT + 6.0 || cy >= (total_h - MAX_LIST_HEIGHT - 6.0).max(0.0) {
        return Vec::new();
    }
    let scale = if y > 1.0 { total_h / y } else { 1.0 };
    let cutoff = cy + MAX_LIST_HEIGHT - 46.0;
    let mut out = Vec::new();
    for (i, _top, bot) in spans {
        if bot * scale > cutoff {
            out.push(i);
        }
    }
    out
}

fn resolve_app_icon<'a>(
    n: &NotificationEntry,
    size: f32,
    icon_cache: &RefCell<AppIconCache>,
) -> Option<Element<'a, NotificationsShadeMessage>> {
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

fn render_avatar<'a>(
    n: &NotificationEntry,
    theme: &ExpdTheme,
    icon_cache: &RefCell<AppIconCache>,
) -> Element<'a, NotificationsShadeMessage> {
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
            .width(Length::Fixed(36.0))
            .height(Length::Fixed(36.0))
            .content_fit(ContentFit::Cover)
            .border_radius(18.0);

        if let Some(badge_ic) = resolve_app_icon(n, 11.0, icon_cache) {
            let badge = container(badge_ic)
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0))
                .center_x(Length::Fixed(16.0))
                .center_y(Length::Fixed(16.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.surface_container_high)),
                    border: Border {
                        color: c.surface_container_high,
                        width: 1.5,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                });

            stack![
                container(main_img)
                    .width(Length::Fixed(38.0))
                    .height(Length::Fixed(38.0))
                    .center_x(Length::Fixed(38.0))
                    .center_y(Length::Fixed(38.0)),
                container(badge)
                    .width(Length::Fixed(38.0))
                    .height(Length::Fixed(38.0))
                    .align_x(iced::alignment::Horizontal::Right)
                    .align_y(iced::alignment::Vertical::Bottom),
            ]
            .width(Length::Fixed(38.0))
            .height(Length::Fixed(38.0))
            .into()
        } else {
            container(main_img)
                .width(Length::Fixed(38.0))
                .height(Length::Fixed(38.0))
                .center_x(Length::Fixed(38.0))
                .center_y(Length::Fixed(38.0))
                .into()
        }
    } else {
        let inner = resolve_app_icon(n, 28.0, icon_cache)
            .unwrap_or_else(|| vector_icon(IconName::Bell, 16.0, c.on_primary_container).into());
        container(inner)
            .width(Length::Fixed(36.0))
            .height(Length::Fixed(36.0))
            .center_x(Length::Fixed(36.0))
            .center_y(Length::Fixed(36.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.primary_container)),
                border: Border {
                    radius: 18.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }
}

fn small_icon_circle<'a>(
    icon: IconName,
    theme: &ExpdTheme,
    hover_primary: bool,
    msg: NotificationsShadeMessage,
) -> Element<'a, NotificationsShadeMessage> {
    let c = theme.colors;
    let bg_rest = with_alpha(c.on_surface, 0.10);
    let bg_hov = if hover_primary {
        c.primary_container
    } else {
        c.surface_container_highest
    };
    smooth_pill_button(
        vector_icon(icon, 12.0, c.on_surface_variant),
        Length::Fixed(24.0),
        24.0,
        0.0,
        bg_rest,
        bg_hov,
        msg,
    )
}

fn render_expanded_extras<'a>(
    n: &'a NotificationEntry,
    theme: &ExpdTheme,
) -> Option<Element<'a, NotificationsShadeMessage>> {
    let c = theme.colors;
    let attach_path = n
        .attachment_path
        .strip_prefix("file://")
        .unwrap_or(&n.attachment_path);
    let has_attach = !attach_path.is_empty() && std::path::Path::new(attach_path).is_file();
    let has_actions = !n.actions.is_empty();
    if !has_attach && !has_actions {
        return None;
    }

    let mut col = column![].spacing(6).width(Length::Fill);
    if has_attach {
        col = col.push(
            image(image::Handle::from_path(attach_path))
                .width(Length::Fill)
                .height(Length::Fixed(132.0))
                .content_fit(ContentFit::Cover)
                .border_radius(14.0),
        );
    }

    if has_actions {
        let mut act_row = row![].spacing(14).align_y(Alignment::Center);
        for act in n.actions.iter().take(3) {
            act_row = act_row.push(
                button(
                    text(act.label.as_str())
                        .size(12.0)
                        .font(theme.font_sans_semibold),
                )
                .padding([2.0, 2.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: None,
                        text_color: if hov { c.on_surface } else { c.primary },
                        ..Default::default()
                    }
                })
                .on_press(NotificationsShadeMessage::InvokeAction {
                    id: n.id,
                    action_key: act.id.clone(),
                }),
            );
        }
        col = col.push(act_row);
    }

    Some(col.into())
}

pub fn view<'a>(
    state: &'a NotificationsShadeState,
    notifications: &'a [NotificationEntry],
    dnd: bool,
    icon_cache: &RefCell<AppIconCache>,
    theme: &ExpdTheme,
) -> Element<'a, NotificationsShadeMessage> {
    let c = theme.colors;
    let groups = group_notifications(notifications);
    let has_notifs = !notifications.is_empty();

    // 1. Body: `92px` empty state card OR grouped notification stack + Android 17 Overflow Shelf
    let body: Element<'_, NotificationsShadeMessage> = if groups.is_empty() {
        container(
            column![
                text(if dnd {
                    "Do Not Disturb is active"
                } else {
                    "No notifications"
                })
                .size(13.0)
                .font(theme.font_sans_semibold)
                .color(c.on_surface),
                text(if dnd {
                    "Notifications are silenced"
                } else {
                    "You're all caught up"
                })
                .size(11.0)
                .font(theme.font_sans)
                .color(c.on_surface_variant),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(92.0))
        .center_x(Length::Fill)
        .center_y(Length::Fixed(92.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(c.surface_container_high)),
            border: Border {
                radius: 22.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        let count = groups.len();
        let mut list = column![].spacing(3).width(Length::Fill);

        for (idx, grp) in groups.iter().enumerate() {
            let top_r = if idx == 0 { 22.0 } else { 6.0 };
            let bot_r = if idx + 1 == count { 22.0 } else { 6.0 };
            let radius = Radius {
                top_left: top_r,
                top_right: top_r,
                bottom_left: bot_r,
                bottom_right: bot_r,
            };

            let card_inner: Element<'_, NotificationsShadeMessage> = if grp.items.len() == 1 {
                let n = grp.items[0];
                let expanded = state.expanded_items.contains(&n.id);
                let title_str = if n.summary.is_empty() {
                    grp.app_name.clone()
                } else {
                    n.summary.clone()
                };

                let mut title_col = column![].spacing(2).width(Length::Fill);
                if expanded && title_str != grp.app_name {
                    title_col = title_col.push(
                        text(format!("{}  ·  {}", grp.app_name, n.time_label))
                            .size(11.0)
                            .font(theme.font_sans)
                            .color(c.on_surface_variant)
                            .width(Length::Fill)
                            .wrapping(text::Wrapping::Glyph)
                            .ellipsize(iced::advanced::text::Ellipsize::End(
                                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                            )),
                    );
                }

                let mut main_title_row = row![
                    text(title_str.clone())
                        .size(12.0)
                        .font(theme.font_sans_semibold)
                        .color(c.on_surface)
                        .wrapping(text::Wrapping::Glyph)
                        .ellipsize(iced::advanced::text::Ellipsize::End(
                            iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                        )),
                ]
                .spacing(5)
                .align_y(Alignment::Center)
                .width(Length::Fill);

                if (!expanded || title_str == grp.app_name) && !n.time_label.is_empty() {
                    main_title_row = main_title_row.push(
                        text(format!("·  {}", n.time_label))
                            .size(11.0)
                            .font(theme.font_sans)
                            .color(c.on_surface_variant),
                    );
                }
                title_col = title_col.push(main_title_row);

                let actions_col = row![
                    small_icon_circle(
                        IconName::Close,
                        theme,
                        true,
                        NotificationsShadeMessage::DismissItem(n.id),
                    ),
                    small_icon_circle(
                        if expanded {
                            IconName::ChevronUp
                        } else {
                            IconName::ChevronDown
                        },
                        theme,
                        false,
                        NotificationsShadeMessage::ToggleItemExpand(n.id),
                    ),
                ]
                .spacing(4)
                .align_y(Alignment::Start);

                let mut text_col = column![
                    row![title_col, actions_col]
                        .spacing(6)
                        .align_y(Alignment::Start),
                ]
                .spacing(2)
                .width(Length::Fill);

                if !n.body.is_empty() {
                    let body_line: Element<'_, NotificationsShadeMessage> = if expanded {
                        text(n.body.as_str())
                            .size(11.0)
                            .font(theme.font_sans)
                            .color(c.on_surface_variant)
                            .width(Length::Fill)
                            .into()
                    } else {
                        text(n.body.replace('\n', " "))
                            .size(11.0)
                            .font(theme.font_sans)
                            .color(c.on_surface_variant)
                            .width(Length::Fill)
                            .wrapping(text::Wrapping::Glyph)
                            .ellipsize(iced::advanced::text::Ellipsize::End(
                                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                            ))
                            .into()
                    };
                    text_col = text_col.push(body_line);
                }

                if let Some(extras) = render_expanded_extras(n, theme) {
                    text_col = text_col.push(Element::new(AnimatedReveal::new(
                        expanded,
                        container(extras)
                            .padding(Padding {
                                top: 6.0,
                                right: 0.0,
                                bottom: 0.0,
                                left: 0.0,
                            })
                            .width(Length::Fill)
                            .into(),
                    )));
                }

                let row_el = row![render_avatar(n, theme, icon_cache), text_col]
                    .spacing(12)
                    .align_y(Alignment::Start);

                mouse_area(
                    container(row_el)
                        .padding(Padding {
                            top: 12.0,
                            right: 12.0,
                            bottom: 12.0,
                            left: 14.0,
                        })
                        .width(Length::Fill),
                )
                .on_press(NotificationsShadeMessage::OpenItem {
                    id: n.id,
                    desktop_entry: n.desktop_entry.clone(),
                    app_name: n.app_name.clone(),
                    has_default_action: n.has_default_action,
                })
                .on_right_press(NotificationsShadeMessage::DismissItem(n.id))
                .interaction(mouse::Interaction::Pointer)
                .into()
            } else {
                // Multi-notification group card with smooth `AnimatedReveal` expand/collapse!
                let expanded = state.expanded_groups.contains(&grp.app_key);
                let ids: Vec<u32> = grp.items.iter().map(|n| n.id).collect();
                let first = grp.items[0];

                // Centered `[ N v/^ ]` smooth pill badge (fixes vertical misalignment!)
                let pill_badge = smooth_pill_button(
                    row![
                        text(grp.items.len().to_string())
                            .size(11.0)
                            .font(theme.font_sans_semibold)
                            .color(c.on_surface),
                        vector_icon(
                            if expanded {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            },
                            11.0,
                            c.on_surface_variant,
                        ),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                    Length::Shrink,
                    24.0,
                    9.0,
                    with_alpha(c.on_surface, 0.10),
                    c.surface_container_highest,
                    NotificationsShadeMessage::ToggleGroup(grp.app_key.clone()),
                );

                // Collapsed preview section
                let collapsed_preview: Element<'_, NotificationsShadeMessage> = {
                    let app_circle = {
                        let inner = resolve_app_icon(first, 26.0, icon_cache).unwrap_or_else(|| {
                            vector_icon(IconName::Bell, 16.0, c.on_primary_container).into()
                        });
                        container(inner)
                            .width(Length::Fixed(36.0))
                            .height(Length::Fixed(36.0))
                            .center_x(Length::Fixed(36.0))
                            .center_y(Length::Fixed(36.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(c.primary_container)),
                                border: Border {
                                    radius: 18.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                    };

                    let hdr_row = row![
                        text(format!("{}  ·  {}", grp.app_name, grp.latest_time))
                            .size(11.0)
                            .font(theme.font_sans_medium)
                            .color(c.on_surface_variant)
                            .width(Length::Fill)
                            .wrapping(text::Wrapping::Glyph)
                            .ellipsize(iced::advanced::text::Ellipsize::End(
                                iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                            )),
                        small_icon_circle(
                            IconName::Close,
                            theme,
                            true,
                            NotificationsShadeMessage::DismissGroup(ids.clone()),
                        ),
                        smooth_pill_button(
                            row![
                                text(grp.items.len().to_string())
                                    .size(11.0)
                                    .font(theme.font_sans_semibold)
                                    .color(c.on_surface),
                                vector_icon(IconName::ChevronDown, 11.0, c.on_surface_variant),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                            Length::Shrink,
                            24.0,
                            9.0,
                            with_alpha(c.on_surface, 0.10),
                            c.surface_container_highest,
                            NotificationsShadeMessage::ToggleGroup(grp.app_key.clone()),
                        ),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center);

                    let mut right_col = column![hdr_row].spacing(4).width(Length::Fill);
                    for n in grp.items.iter().take(2) {
                        let summary = if n.summary.is_empty() {
                            grp.app_name.clone()
                        } else {
                            n.summary.clone()
                        };
                        let mut preview_line = row![
                            text(summary)
                                .size(11.5)
                                .font(theme.font_sans_semibold)
                                .color(c.on_surface)
                                .wrapping(text::Wrapping::Glyph)
                                .ellipsize(iced::advanced::text::Ellipsize::End(
                                    iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                                )),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center)
                        .width(Length::Fill);

                        if !n.body.is_empty() {
                            preview_line = preview_line.push(
                                text(n.body.replace('\n', " "))
                                    .size(11.0)
                                    .font(theme.font_sans)
                                    .color(c.on_surface_variant)
                                    .width(Length::Fill)
                                    .wrapping(text::Wrapping::Glyph)
                                    .ellipsize(iced::advanced::text::Ellipsize::End(
                                        iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                                    )),
                            );
                        }
                        right_col = right_col.push(preview_line);
                    }

                    mouse_area(
                        container(
                            row![app_circle, right_col]
                                .spacing(12)
                                .align_y(Alignment::Start),
                        )
                        .padding(Padding {
                            top: 12.0,
                            right: 12.0,
                            bottom: 12.0,
                            left: 14.0,
                        })
                        .width(Length::Fill),
                    )
                    .on_press(NotificationsShadeMessage::ToggleGroup(grp.app_key.clone()))
                    .on_right_press(NotificationsShadeMessage::DismissGroup(ids.clone()))
                    .interaction(mouse::Interaction::Pointer)
                    .into()
                };

                // Expanded stack section (header + hairline-divided child items)
                let expanded_stack: Element<'_, NotificationsShadeMessage> = {
                    let hdr_row = row![
                        resolve_app_icon(first, 18.0, icon_cache).unwrap_or_else(|| {
                            vector_icon(IconName::Bell, 14.0, c.primary).into()
                        }),
                        text(grp.app_name.clone())
                            .size(12.0)
                            .font(theme.font_sans_semibold)
                            .color(c.on_surface),
                        text(format!("·  {}", grp.latest_time))
                            .size(11.0)
                            .font(theme.font_sans)
                            .color(c.on_surface_variant),
                        Space::new().width(Length::Fill),
                        small_icon_circle(
                            IconName::Close,
                            theme,
                            true,
                            NotificationsShadeMessage::DismissGroup(ids.clone()),
                        ),
                        pill_badge,
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center);

                    let mut grp_col = column![
                        mouse_area(
                            container(hdr_row)
                                .padding([10.0, 12.0])
                                .width(Length::Fill),
                        )
                        .on_press(NotificationsShadeMessage::ToggleGroup(grp.app_key.clone()))
                        .on_right_press(NotificationsShadeMessage::DismissGroup(ids))
                        .interaction(mouse::Interaction::Pointer)
                    ]
                    .width(Length::Fill);

                    for n in &grp.items {
                        let item_exp = state.expanded_items.contains(&n.id);
                        let hairline = container(Space::new().width(Length::Fill).height(1.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(c.glass_border())),
                                ..Default::default()
                            });

                        let mut c_text = column![
                            row![
                                text(if n.summary.is_empty() {
                                    grp.app_name.clone()
                                } else {
                                    n.summary.clone()
                                })
                                .size(12.0)
                                .font(theme.font_sans_semibold)
                                .color(c.on_surface)
                                .width(Length::Fill)
                                .wrapping(text::Wrapping::Glyph)
                                .ellipsize(iced::advanced::text::Ellipsize::End(
                                    iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                                )),
                                text(n.time_label.as_str())
                                    .size(10.5)
                                    .font(theme.font_sans)
                                    .color(c.on_surface_variant),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(2)
                        .width(Length::Fill);

                        if !n.body.is_empty() {
                            if item_exp {
                                c_text = c_text.push(
                                    text(n.body.as_str())
                                        .size(11.0)
                                        .font(theme.font_sans)
                                        .color(c.on_surface_variant)
                                        .width(Length::Fill),
                                );
                            } else {
                                c_text = c_text.push(
                                    text(n.body.replace('\n', " "))
                                        .size(11.0)
                                        .font(theme.font_sans)
                                        .color(c.on_surface_variant)
                                        .width(Length::Fill)
                                        .wrapping(text::Wrapping::Glyph)
                                        .ellipsize(iced::advanced::text::Ellipsize::End(
                                            iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                                        )),
                                );
                            }
                        }

                        if let Some(extras) = render_expanded_extras(n, theme) {
                            c_text = c_text.push(Element::new(AnimatedReveal::new(
                                item_exp,
                                container(extras)
                                    .padding(Padding {
                                        top: 6.0,
                                        right: 0.0,
                                        bottom: 0.0,
                                        left: 0.0,
                                    })
                                    .width(Length::Fill)
                                    .into(),
                            )));
                        }

                        let child_row = row![
                            c_text,
                            small_icon_circle(
                                IconName::Close,
                                theme,
                                true,
                                NotificationsShadeMessage::DismissItem(n.id),
                            ),
                            small_icon_circle(
                                if item_exp {
                                    IconName::ChevronUp
                                } else {
                                    IconName::ChevronDown
                                },
                                theme,
                                false,
                                NotificationsShadeMessage::ToggleItemExpand(n.id),
                            ),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Start);

                        grp_col = grp_col.push(hairline).push(
                            mouse_area(
                                container(child_row)
                                    .padding([10.0, 12.0])
                                    .width(Length::Fill),
                            )
                            .on_press(NotificationsShadeMessage::OpenItem {
                                id: n.id,
                                desktop_entry: n.desktop_entry.clone(),
                                app_name: n.app_name.clone(),
                                has_default_action: n.has_default_action,
                            })
                            .on_right_press(NotificationsShadeMessage::DismissItem(n.id))
                            .interaction(mouse::Interaction::Pointer),
                        );
                    }

                    grp_col.into()
                };

                column![
                    Element::new(AnimatedReveal::new(!expanded, collapsed_preview)),
                    Element::new(AnimatedReveal::new(expanded, expanded_stack)),
                ]
                .width(Length::Fill)
                .into()
            };

            list = list.push(
                container(card_inner)
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c.surface_container_high)),
                        border: Border {
                            radius,
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            );
        }

        // Scrollable list + Android 17 Overflow Shelf stacked cleanly in a column
        // (no translucent mask over the list, zero text bleed, and Scrollable stays at index 0
        // so its scroll offset never resets when the shelf smoothly reveals or collapses!).
        let overflow_indices = overflowing_groups(&groups, state);
        let has_shelf = !overflow_indices.is_empty();
        let shelf_p = state.shelf_t.value().clamp(0.0, 1.0);
        let shelf_h = if has_shelf || shelf_p > 0.01 {
            43.0 * shelf_p
        } else {
            0.0
        };
        let scroll_max_h = (MAX_LIST_HEIGHT - shelf_h).max(120.0);

        let scroll_el: Element<'_, NotificationsShadeMessage> = scrollable(list)
            .id(notif_scroll_id())
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::hidden(),
            ))
            .on_scroll(|vp| NotificationsShadeMessage::Scrolled {
                offset_y: vp.absolute_offset().y,
                viewport_h: vp.bounds().height,
                content_h: vp.content_bounds().height,
            })
            .height(Length::Shrink)
            .into();

        let mut icon_row = row![].spacing(8).align_y(Alignment::Center);
        for &gi in overflow_indices.iter().take(10) {
            if let Some(first) = groups[gi].items.first() {
                let ic = resolve_app_icon(first, 18.0, icon_cache).unwrap_or_else(|| {
                    vector_icon(IconName::Bell, 14.0, c.on_surface_variant).into()
                });
                icon_row = icon_row.push(
                    container(ic)
                        .width(Length::Fixed(18.0))
                        .height(Length::Fixed(18.0))
                        .center_x(Length::Fixed(18.0))
                        .center_y(Length::Fixed(18.0)),
                );
            }
        }

        let shelf_pill = smooth_pill_button(
            container(icon_row)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([0.0, 16.0])
                .center_y(Length::Fill),
            Length::Fill,
            40.0,
            0.0,
            c.surface_container_high,
            c.surface_container_highest,
            NotificationsShadeMessage::ScrollShelfDown,
        );

        let shelf_bar = container(shelf_pill)
            .width(Length::Fill)
            .padding(Padding {
                top: 3.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            });

        column![
            container(scroll_el)
                .width(Length::Fill)
                .max_height(scroll_max_h),
            Element::new(AnimatedReveal::new(has_shelf, shelf_bar.into())),
        ]
        .width(Length::Fill)
        .into()
    };

    // 2. Exact v2.1.0 Bottom Action Bar: `[DND 48×38] [Clear all Fill×38] [Settings 48×38]`
    let dnd_fg = if dnd { c.on_primary } else { c.on_surface };
    let dnd_btn = smooth_pill_button(
        vector_icon(
            if dnd { IconName::BellOff } else { IconName::Bell },
            16.0,
            dnd_fg,
        ),
        Length::Fixed(48.0),
        38.0,
        0.0,
        if dnd {
            c.primary
        } else {
            c.surface_container_high
        },
        if dnd {
            c.primary
        } else {
            c.surface_container_highest
        },
        NotificationsShadeMessage::ToggleDnd,
    );

    let clear_btn: Element<'_, NotificationsShadeMessage> = if has_notifs {
        smooth_pill_button(
            text("Clear all")
                .size(12.0)
                .font(theme.font_sans_semibold)
                .color(c.on_surface),
            Length::Fill,
            38.0,
            12.0,
            c.surface_container_high,
            c.surface_container_highest,
            NotificationsShadeMessage::ClearAll,
        )
    } else {
        container(
            text("Clear all")
                .size(12.0)
                .font(theme.font_sans_semibold)
                .color(with_alpha(c.on_surface, 0.55)),
        )
        .width(Length::Fill)
        .height(Length::Fixed(38.0))
        .center_x(Length::Fill)
        .center_y(Length::Fixed(38.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                c.surface_container_high,
                0.55,
            ))),
            border: Border {
                radius: 19.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let qs_btn = smooth_pill_button(
        vector_icon(IconName::Settings, 16.0, c.on_surface),
        Length::Fixed(48.0),
        38.0,
        0.0,
        c.surface_container_high,
        c.surface_container_highest,
        NotificationsShadeMessage::OpenQuickSettings,
    );

    let footer = row![dnd_btn, clear_btn, qs_btn]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    column![body, footer]
        .spacing(12)
        .width(Length::Fill)
        .into()
}

// ───────────────────── Smooth Spring Height Reveal Widget ─────────────────────

struct RevealState {
    height: Spring,
    initialized: bool,
    last_frame: Option<Instant>,
}

impl Default for RevealState {
    fn default() -> Self {
        Self {
            height: Spring::new(0.0, REVEAL_SPRING),
            initialized: false,
            last_frame: None,
        }
    }
}

struct AnimatedReveal<'a, Message> {
    expanded: bool,
    child: Element<'a, Message>,
}

impl<'a, Message> AnimatedReveal<'a, Message> {
    fn new(expanded: bool, child: Element<'a, Message>) -> Self {
        Self { expanded, child }
    }
}

impl<'a, Message: Clone + 'a> Widget<Message, iced::Theme, iced::Renderer>
    for AnimatedReveal<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<RevealState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(RevealState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.child));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_mut::<RevealState>();
        let child_node = self
            .child
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let natural = child_node.size();
        let target_h = if self.expanded { natural.height } else { 0.0 };

        if !state.initialized {
            state.height.snap(target_h);
            state.initialized = true;
        } else if (state.height.target() - target_h).abs() > 0.25 {
            state.height.set_target(target_h);
        }

        let cur_h = state.height.value().clamp(0.0, natural.height);
        Node::with_children(Size::new(natural.width, cur_h), vec![child_node])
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
        let state = tree.state.downcast_mut::<RevealState>();
        let cur_h = state.height.value();

        // Only forward pointer events when visible/expanded
        if cur_h > 2.0 && self.expanded {
            self.child.as_widget_mut().update(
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

        let state = tree.state.downcast_mut::<RevealState>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if !state.height.is_settled() {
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
                let moving = state.height.step(dt, MotionScale::default());
                shell.invalidate_layout();
                if moving {
                    shell.request_redraw();
                } else {
                    state.last_frame = None;
                }
            } else {
                state.last_frame = None;
            }
        } else if !state.height.is_settled() {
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
        let state = tree.state.downcast_ref::<RevealState>();
        if state.height.value() > 2.0 && self.expanded && cursor.is_over(layout.bounds()) {
            self.child.as_widget().mouse_interaction(
                &tree.children[0],
                layout.children().next().unwrap(),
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
        if self.expanded {
            self.child.as_widget_mut().operate(
                &mut tree.children[0],
                layout.children().next().unwrap(),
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

        let bounds = layout.bounds();
        if bounds.height <= 0.5 {
            return;
        }
        let ch_l = layout.children().next().unwrap();
        let clip = bounds.intersection(viewport).unwrap_or(bounds);
        renderer.with_layer(clip, |renderer| {
            self.child.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                ch_l,
                cursor,
                &clip,
            );
        });
    }
}
