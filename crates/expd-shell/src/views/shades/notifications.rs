//! Exact `v2.1.0` `NotificationsShadeContent` & `NotificationGroupCard` (`388px` wide):
//! - Case-insensitive per-app grouping ordered by recency
//! - M3E grouped card radii (`22px` outer, `6px` inner, `3px` vertical gap)
//! - Expandable single notifications & grouped stacks, context images + app badges,
//!   `BigPicture` attachments, action buttons, right-click dismiss, and DND / Clear All footer

use expd_core::notifications::NotificationEntry;
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::theme::{ExpdTheme, with_alpha};
use iced::border::Radius;
use iced::widget::{
    Space, button, column, container, image, mouse_area, row, scrollable, stack, svg, text,
};
use iced::{Alignment, Background, Border, ContentFit, Element, Length};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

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
}

#[derive(Debug, Default)]
pub struct NotificationsShadeState {
    pub expanded_groups: HashSet<String>,
    pub expanded_items: HashSet<u32>,
}

impl NotificationsShadeState {
    pub fn toggle_group(&mut self, key: &str) {
        if !self.expanded_groups.remove(key) {
            self.expanded_groups.insert(key.to_string());
        }
    }

    pub fn toggle_item(&mut self, id: u32) {
        if !self.expanded_items.remove(&id) {
            self.expanded_items.insert(id);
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

fn resolve_app_icon<'a>(
    n: &NotificationEntry,
    size: f32,
    theme: &ExpdTheme,
    icon_cache: &RefCell<AppIconCache>,
) -> Element<'a, NotificationsShadeMessage> {
    let c = theme.colors;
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
        ResolvedIcon::Raster(h) => image(h)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Contain)
            .into(),
        ResolvedIcon::Svg(h) => svg(h)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into(),
        ResolvedIcon::Missing => {
            let initial = n
                .app_name
                .chars()
                .next()
                .map(|ch| ch.to_ascii_uppercase().to_string())
                .unwrap_or_else(|| "?".into());
            container(
                text(initial)
                    .size((size * 0.48).max(10.0))
                    .font(theme.font_sans_bold)
                    .color(c.on_primary_container),
            )
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.primary_container)),
                border: Border {
                    radius: (size * 0.5).into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        }
    }
}

fn render_avatar<'a>(
    n: &NotificationEntry,
    theme: &ExpdTheme,
    icon_cache: &RefCell<AppIconCache>,
) -> Element<'a, NotificationsShadeMessage> {
    let c = theme.colors;
    let ctx_img: Option<image::Handle> = if let Some(img) = &n.image_data {
        if img.width > 0 && img.height > 0 && img.rgba.len() == (img.width * img.height * 4) as usize {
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
        let main_img = container(
            image(handle)
                .width(Length::Fixed(36.0))
                .height(Length::Fixed(36.0))
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fixed(36.0))
        .height(Length::Fixed(36.0))
        .clip(true)
        .style(move |_| container::Style {
            border: Border {
                radius: 18.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });

        let badge = container(resolve_app_icon(n, 14.0, theme, icon_cache))
            .width(Length::Fixed(16.0))
            .height(Length::Fixed(16.0))
            .center_x(Length::Fixed(16.0))
            .center_y(Length::Fixed(16.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.surface_container)),
                border: Border {
                    color: c.surface_container,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            });

        stack![
            main_img,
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
        container(resolve_app_icon(n, 28.0, theme, icon_cache))
            .width(Length::Fixed(36.0))
            .height(Length::Fixed(36.0))
            .center_x(Length::Fixed(36.0))
            .center_y(Length::Fixed(36.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(c.surface_container_highest, 0.7))),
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
    button(
        container(vector_icon(icon, 12.0, c.on_surface_variant))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(24.0))
    .height(Length::Fixed(24.0))
    .padding(0)
    .style(move |_, status| {
        let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if hov {
            if hover_primary {
                c.primary_container
            } else {
                c.surface_container_highest
            }
        } else {
            with_alpha(c.on_surface, 0.08)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if hov && hover_primary {
                c.on_primary_container
            } else {
                c.on_surface_variant
            },
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press(msg)
    .into()
}

fn render_expanded_extras<'a>(
    n: &'a NotificationEntry,
    theme: &ExpdTheme,
) -> Option<Element<'a, NotificationsShadeMessage>> {
    let c = theme.colors;
    let attach_path = n.attachment_path.strip_prefix("file://").unwrap_or(&n.attachment_path);
    let has_attach = !attach_path.is_empty() && std::path::Path::new(attach_path).is_file();
    let has_actions = !n.actions.is_empty();
    if !has_attach && !has_actions {
        return None;
    }

    let mut col = column![].spacing(6).width(Length::Fill);
    if has_attach {
        col = col.push(
            container(
                image(image::Handle::from_path(attach_path))
                    .width(Length::Fill)
                    .height(Length::Fixed(130.0))
                    .content_fit(ContentFit::Cover),
            )
            .width(Length::Fill)
            .clip(true)
            .style(|_| container::Style {
                border: Border {
                    radius: 12.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }

    if has_actions {
        let mut act_row = row![].spacing(6);
        for act in n.actions.iter().take(3) {
            act_row = act_row.push(
                button(
                    text(act.label.as_str())
                        .size(11.0)
                        .font(theme.font_sans_semibold),
                )
                .padding([5.0, 12.0])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hov {
                            c.primary
                        } else {
                            c.primary_container
                        })),
                        text_color: if hov {
                            c.on_primary
                        } else {
                            c.on_primary_container
                        },
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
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

    // Header
    let mut header = row![
        text("Notifications")
            .size(15.0)
            .font(theme.font_sans_semibold)
            .color(c.on_surface),
        Space::new().width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    if !notifications.is_empty() {
        header = header.push(
            container(
                text(notifications.len().to_string())
                    .size(11.0)
                    .font(theme.font_sans_semibold)
                    .color(c.on_primary_container),
            )
            .padding([2.0, 8.0])
            .style(move |_| container::Style {
                background: Some(Background::Color(c.primary_container)),
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }

    // Body: grouped notification cards or empty state
    let body: Element<'_, NotificationsShadeMessage> = if groups.is_empty() {
        container(
            column![
                vector_icon(
                    if dnd { IconName::BellOff } else { IconName::Bell },
                    26.0,
                    with_alpha(c.on_surface_variant, 0.55),
                ),
                text(if dnd {
                    "Do Not Disturb is on"
                } else {
                    "No notifications"
                })
                .size(12.0)
                .font(theme.font_sans_medium)
                .color(c.on_surface_variant),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([28.0, 12.0])
        .center_x(Length::Fill)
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
                let has_more = !n.body.is_empty() || !n.actions.is_empty() || !n.attachment_path.is_empty();

                let mut text_col = column![
                    row![
                        text(if n.summary.is_empty() {
                            grp.app_name.clone()
                        } else {
                            n.summary.clone()
                        })
                        .size(12.5)
                        .font(theme.font_sans_semibold)
                        .color(c.on_surface)
                        .wrapping(if expanded {
                            text::Wrapping::Word
                        } else {
                            text::Wrapping::None
                        })
                        .width(Length::Fill),
                        text(n.time_label.as_str())
                            .size(10.0)
                            .font(theme.font_sans)
                            .color(c.on_surface_variant),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                ]
                .spacing(2)
                .width(Length::Fill);

                if !n.body.is_empty() {
                    let display_body: String = if expanded {
                        n.body.clone()
                    } else {
                        let single = n.body.replace('\n', " ");
                        if single.chars().count() > 84 {
                            format!("{}…", single.chars().take(83).collect::<String>())
                        } else {
                            single
                        }
                    };
                    text_col = text_col.push(
                        text(display_body)
                            .size(11.5)
                            .font(theme.font_sans)
                            .color(c.on_surface_variant),
                    );
                }

                if expanded
                    && let Some(extras) = render_expanded_extras(n, theme)
                {
                    text_col = text_col.push(Space::new().height(4.0)).push(extras);
                }

                let mut actions_col = row![
                    small_icon_circle(
                        IconName::Close,
                        theme,
                        true,
                        NotificationsShadeMessage::DismissItem(n.id),
                    ),
                ]
                .spacing(4);
                if has_more {
                    actions_col = actions_col.push(small_icon_circle(
                        if expanded {
                            IconName::ChevronUp
                        } else {
                            IconName::ChevronDown
                        },
                        theme,
                        false,
                        NotificationsShadeMessage::ToggleItemExpand(n.id),
                    ));
                }

                let row_el = row![render_avatar(n, theme, icon_cache), text_col, actions_col]
                    .spacing(10)
                    .align_y(Alignment::Start);

                mouse_area(container(row_el).padding([10.0, 12.0]).width(Length::Fill))
                    .on_press(NotificationsShadeMessage::OpenItem {
                        id: n.id,
                        desktop_entry: n.desktop_entry.clone(),
                        app_name: n.app_name.clone(),
                        has_default_action: n.has_default_action,
                    })
                    .on_right_press(NotificationsShadeMessage::DismissItem(n.id))
                    .into()
            } else {
                // Multi-notification group card
                let expanded = state.expanded_groups.contains(&grp.app_key);
                let ids: Vec<u32> = grp.items.iter().map(|n| n.id).collect();
                let first = grp.items[0];

                let pill_badge = container(
                    row![
                        text(grp.items.len().to_string())
                            .size(10.5)
                            .font(theme.font_sans_bold)
                            .color(c.on_primary_container),
                        vector_icon(
                            if expanded {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            },
                            11.0,
                            c.on_primary_container,
                        ),
                    ]
                    .spacing(3)
                    .align_y(Alignment::Center),
                )
                .padding([3.0, 8.0])
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.primary_container)),
                    border: Border {
                        radius: 10.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });

                let hdr_row = row![
                    resolve_app_icon(first, 20.0, theme, icon_cache),
                    text(grp.app_name.clone())
                        .size(12.0)
                        .font(theme.font_sans_semibold)
                        .color(c.on_surface),
                    text(format!("· {}", grp.latest_time))
                        .size(10.5)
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

                let hdr_clickable = mouse_area(container(hdr_row).padding([10.0, 12.0]).width(Length::Fill))
                    .on_press(NotificationsShadeMessage::ToggleGroup(grp.app_key.clone()))
                    .on_right_press(NotificationsShadeMessage::DismissGroup(ids));

                let mut grp_col = column![hdr_clickable].width(Length::Fill);

                if !expanded {
                    let mut preview_col = column![].spacing(3).width(Length::Fill);
                    for n in grp.items.iter().take(2) {
                        let line = if n.body.is_empty() {
                            n.summary.clone()
                        } else if n.summary.is_empty() {
                            n.body.replace('\n', " ")
                        } else {
                            format!("{}: {}", n.summary, n.body.replace('\n', " "))
                        };
                        let trimmed = if line.chars().count() > 54 {
                            format!("{}…", line.chars().take(53).collect::<String>())
                        } else {
                            line
                        };
                        preview_col = preview_col.push(
                            text(trimmed)
                                .size(11.0)
                                .font(theme.font_sans)
                                .color(c.on_surface_variant)
                                .wrapping(text::Wrapping::None),
                        );
                    }
                    grp_col = grp_col.push(
                        mouse_area(
                            container(preview_col)
                                .padding(iced::Padding {
                                    top: 0.0,
                                    right: 12.0,
                                    bottom: 10.0,
                                    left: 38.0,
                                })
                                .width(Length::Fill),
                        )
                        .on_press(NotificationsShadeMessage::ToggleGroup(grp.app_key.clone())),
                    );
                } else {
                    for n in &grp.items {
                        let item_exp = state.expanded_items.contains(&n.id);
                        let hairline = container(Space::new().width(Length::Fill).height(1.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(with_alpha(
                                    c.outline_variant,
                                    0.35,
                                ))),
                                ..Default::default()
                            });
                        let mut c_text = column![
                            row![
                                text(n.summary.as_str())
                                    .size(12.0)
                                    .font(theme.font_sans_semibold)
                                    .color(c.on_surface)
                                    .width(Length::Fill),
                                text(n.time_label.as_str())
                                    .size(10.0)
                                    .color(c.on_surface_variant),
                            ]
                            .spacing(6),
                        ]
                        .spacing(2)
                        .width(Length::Fill);

                        if !n.body.is_empty() {
                            c_text = c_text.push(
                                text(n.body.as_str())
                                    .size(11.0)
                                    .font(theme.font_sans)
                                    .color(c.on_surface_variant),
                            );
                        }
                        if item_exp
                            && let Some(extras) = render_expanded_extras(n, theme)
                        {
                            c_text = c_text.push(Space::new().height(4.0)).push(extras);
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
                        .spacing(6)
                        .align_y(Alignment::Start);

                        grp_col = grp_col.push(hairline).push(
                            mouse_area(container(child_row).padding([8.0, 12.0]).width(Length::Fill))
                                .on_press(NotificationsShadeMessage::OpenItem {
                                    id: n.id,
                                    desktop_entry: n.desktop_entry.clone(),
                                    app_name: n.app_name.clone(),
                                    has_default_action: n.has_default_action,
                                })
                                .on_right_press(NotificationsShadeMessage::DismissItem(n.id)),
                        );
                    }
                }

                grp_col.into()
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

        scrollable(list)
            .height(Length::Shrink)
            .into()
    };

    // Footer: DND toggle circle, Clear all pill, Quick Settings circle
    let dnd_fg = if dnd { c.on_primary } else { c.on_surface };
    let dnd_btn = button(
        container(vector_icon(
            if dnd { IconName::BellOff } else { IconName::Bell },
            15.0,
            dnd_fg,
        ))
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(Length::Fixed(34.0))
    .height(Length::Fixed(34.0))
    .padding(0)
    .style(move |_, status| {
        let bg = if dnd {
            c.primary
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            c.surface_container_highest
        } else {
            c.surface_container_high
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: dnd_fg,
            border: Border {
                radius: 17.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press(NotificationsShadeMessage::ToggleDnd);

    let qs_btn = button(
        container(vector_icon(IconName::Sliders, 15.0, c.on_surface))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(34.0))
    .height(Length::Fixed(34.0))
    .padding(0)
    .style(move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => c.surface_container_highest,
            _ => c.surface_container_high,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: c.on_surface,
            border: Border {
                radius: 17.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press(NotificationsShadeMessage::OpenQuickSettings);

    let mut footer = row![dnd_btn].spacing(8).align_y(Alignment::Center);

    if !notifications.is_empty() {
        footer = footer.push(
            button(
                container(
                    text("Clear all")
                        .size(12.0)
                        .font(theme.font_sans_semibold),
                )
                .height(Length::Fill)
                .center_y(Length::Fill),
            )
            .height(Length::Fixed(34.0))
            .padding([0.0, 14.0])
            .style(move |_, status| {
                let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if hov {
                        c.surface_container_highest
                    } else {
                        c.surface_container_high
                    })),
                    text_color: c.on_surface,
                    border: Border {
                        radius: 17.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(NotificationsShadeMessage::ClearAll),
        );
    }

    footer = footer.push(Space::new().width(Length::Fill)).push(qs_btn);

    column![
        header,
        container(body).max_height(460.0),
        footer,
    ]
    .spacing(12)
    .width(Length::Fill)
    .into()
}
