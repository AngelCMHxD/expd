//! Full multi-monitor Material 3 Expressive `TopBar` with all 8 built-in modules,
//! uniform bar pill geometry, per-pill surface overrides, 4 background styles,
//! live `Canvas` media spectrum visualizer, `MarqueeText`, and HiDPI `Canvas` battery capsule.

use expd_core::audio::AudioState;
use expd_core::audio_viz::BAND_COUNT;
use expd_core::bluetooth::BluetoothState;
use expd_core::config::{BarConfig, PillOverride, ShellConfig};
use expd_core::desktop::AppCatalog;
use expd_core::mpris::MediaState;
use expd_core::network::NetworkState;
use expd_core::runtime::MemoryStats;
use expd_core::tray::TrayItem;
use expd_core::umbriel::UmbrielState;
use expd_core::upower::BatteryState;
use expd_ui::icons::{AppIconCache, IconName, ResolvedIcon, vector_icon};
use expd_ui::theme::{ExpdTheme, with_alpha};
use expd_ui::widgets::MarqueeText;
use iced::gradient::Linear;
use iced::widget::canvas::{self, Canvas, Geometry, Path};
use iced::widget::{Space, button, container, image, mouse_area, row, stack, svg, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};
use std::cell::RefCell;

#[derive(Debug, Clone)]
pub enum TopBarMessage {
    ToggleShade(String),
    CloseOverlays,
    FocusWorkspace { index: i32, output: String },
    PrevWorkspace,
    NextWorkspace,
    ToggleOverview,
    FocusWindow(String),
    ToggleScratchpad(String),
    MediaTogglePlay,
    MediaHover(bool),
    NextKeyboardLayout,
    TrayActivate { service: String, object_path: String },
    TrayMenu { service: String, menu_path: String },
    ShowTooltip(String),
    HideTooltip,
}

pub struct TopBarContext<'a> {
    pub output_name: &'a str,
    pub cfg: &'a ShellConfig,
    pub theme: &'a ExpdTheme,
    pub compositor: &'a UmbrielState,
    pub audio: &'a AudioState,
    pub spectrum: &'a [f32; BAND_COUNT],
    pub media: &'a MediaState,
    pub network: &'a NetworkState,
    pub bluetooth: &'a BluetoothState,
    pub battery: &'a BatteryState,
    pub tray: &'a [TrayItem],
    pub notif_count: usize,
    pub dnd: bool,
    pub memory: MemoryStats,
    pub apps: &'a AppCatalog,
    pub icon_cache: &'a RefCell<AppIconCache>,
    pub active_shade: Option<&'a str>,
    pub media_hovered: bool,
    pub now_local: chrono::DateTime<chrono::Local>,
}

/// Uniform bar pill surface styling honoring global `bar.pill_surface_mode` & per-module `pill_overrides`.
struct PillStyle {
    bg: Color,
    fg: Color,
    border: Color,
    border_width: f32,
    radius: f32,
}

fn resolve_pill_style(
    module_id: &str,
    default_filled: bool,
    active_override: bool,
    bar: &BarConfig,
    theme: &ExpdTheme,
) -> PillStyle {
    let c = theme.colors;
    let ov: Option<&PillOverride> = bar.pill_overrides.get(module_id);
    let mode = ov
        .map(|o| o.surface.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(bar.pill_surface_mode.as_str());

    let radius = if bar.pill_radius < 0 {
        theme.radii.full
    } else {
        (bar.pill_radius as f32).clamp(0.0, 24.0)
    };
    let bw = ov
        .filter(|o| o.border_width >= 0)
        .map(|o| o.border_width.min(6) as f32)
        .unwrap_or(bar.pill_border_width.min(6) as f32);
    let pill_alpha = (bar.pill_opacity as f32).clamp(0.15, 1.0);

    if active_override {
        return PillStyle {
            bg: c.primary,
            fg: c.on_primary,
            border: Color::TRANSPARENT,
            border_width: 0.0,
            radius,
        };
    }

    let (base_bg, fg) = match ov.map(|o| o.bg_tone.as_str()).unwrap_or("") {
        "primary" => (c.primary, c.on_primary),
        "primaryContainer" => (c.primary_container, c.on_primary_container),
        "secondary" => (c.secondary, c.surface),
        "secondaryContainer" => (c.secondary_container, c.on_secondary_container),
        "tertiary" => (c.tertiary, c.surface),
        "surface" => (c.surface_container, c.on_surface),
        _ => (c.surface_container_high, c.on_surface),
    };

    let (bg, border, border_width) = match mode {
        "none" => (Color::TRANSPARENT, Color::TRANSPARENT, 0.0),
        "border" => (Color::TRANSPARENT, c.glass_border(), bw.max(1.0)),
        "filled" => (with_alpha(base_bg, 0.78 * pill_alpha), c.glass_border(), bw),
        _ => {
            // "default": filled only for default_filled modules (workspaces, media)
            if default_filled {
                (with_alpha(base_bg, 0.78 * pill_alpha), c.glass_border(), bw)
            } else {
                (with_alpha(base_bg, 0.56 * pill_alpha), c.glass_border(), bw.min(1.0))
            }
        }
    };

    PillStyle {
        bg,
        fg,
        border,
        border_width,
        radius,
    }
}

fn bar_pill<'a>(
    content: impl Into<Element<'a, TopBarMessage>>,
    style: PillStyle,
    height: f32,
    pad_x: f32,
) -> container::Container<'a, TopBarMessage> {
    container(content)
        .height(Length::Fixed(height))
        .padding([0.0, pad_x])
        .center_y(Length::Fixed(height))
        .style(move |_| container::Style {
            background: Some(Background::Color(style.bg)),
            border: Border {
                color: style.border,
                width: style.border_width,
                radius: style.radius.into(),
            },
            ..Default::default()
        })
}

pub fn view<'a>(ctx: &TopBarContext<'a>) -> Element<'a, TopBarMessage> {
    let bar = &ctx.cfg.bar;
    let bar_h = (bar.height.clamp(26, 64)) as f32;
    let pill_h = (bar_h - 8.0).clamp(22.0, 32.0);
    let spacing = bar.section_spacing.min(32) as f32;
    let edge = bar.edge_margin.min(48) as f32;

    let build_section = |ids: &[String]| -> Element<'a, TopBarMessage> {
        let mut r = row![].spacing(spacing).align_y(Alignment::Center);
        for id in ids {
            if let Some(el) = render_module(id, ctx, pill_h) {
                r = r.push(el);
            }
        }
        r.into()
    };

    let left = build_section(&bar.top_bar_left);
    let center = build_section(&bar.top_bar_center);
    let right = build_section(&bar.top_bar_right);

    let bar_row = row![
        left,
        Space::new().width(Length::Fill),
        center,
        Space::new().width(Length::Fill),
        right,
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([0.0, edge]);

    let c = ctx.theme.colors;
    let bg_op = (bar.bg_opacity as f32).clamp(0.0, 1.0);
    let is_bottom = bar.position == "bottom";
    let floating_r = if bar.pill_radius < 0 {
        ctx.theme.radii.full
    } else {
        (bar.pill_radius as f32).clamp(0.0, 24.0)
    };

    let bar_bg = bar.bg_style.as_str();
    let styled_bar: Element<'a, TopBarMessage> = match bar_bg {
        "transparent" => container(bar_row)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill)
            .into(),
        "solid" => container(bar_row)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(c.surface, bg_op))),
                ..Default::default()
            })
            .into(),
        "floating" => container(
            container(bar_row)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_y(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(with_alpha(c.surface_container_low, bg_op))),
                    border: Border {
                        color: c.glass_border(),
                        width: 1.0,
                        radius: floating_r.into(),
                    },
                    ..Default::default()
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(iced::Padding {
            top: if is_bottom { 2.0 } else { 4.0 },
            bottom: if is_bottom { 4.0 } else { 2.0 },
            left: edge,
            right: edge,
        })
        .into(),
        _ => {
            // "gradient": 3-stop vertical scrim (surface @ op -> 0.54*op @ 62% -> transparent)
            let angle = if is_bottom { 0.0 } else { std::f32::consts::PI };
            let grad = Linear::new(angle)
                .add_stop(0.0, with_alpha(c.surface, bg_op))
                .add_stop(0.62, with_alpha(c.surface, bg_op * 0.54))
                .add_stop(1.0, Color::TRANSPARENT);
            container(bar_row)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_y(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Gradient(iced::Gradient::Linear(grad))),
                    ..Default::default()
                })
                .into()
        }
    };

    mouse_area(styled_bar)
        .on_press(TopBarMessage::CloseOverlays)
        .into()
}

fn render_module<'a>(
    id: &str,
    ctx: &TopBarContext<'a>,
    pill_h: f32,
) -> Option<Element<'a, TopBarMessage>> {
    match id {
        "clock" => Some(render_clock(ctx, pill_h)),
        "pss" => render_pss(ctx, pill_h),
        "workspaces" => Some(render_workspaces(ctx, pill_h)),
        "media" => render_media(ctx, pill_h),
        "tray" => render_tray(ctx, pill_h),
        "keyboard" => render_keyboard(ctx, pill_h),
        "notifications" => render_notifications(ctx, pill_h),
        "status" => Some(render_status(ctx, pill_h)),
        _ => None, // Phase 7 plugin slots hook in here!
    }
}

fn render_clock<'a>(ctx: &TopBarContext<'a>, pill_h: f32) -> Element<'a, TopBarMessage> {
    let bar = &ctx.cfg.bar;
    let now = ctx.now_local;
    let use_24h = ctx.cfg.appearance.use_24h_clock;

    let label = if bar.clock_date_format == "custom" && !bar.clock_strftime.trim().is_empty() {
        now.format(bar.clock_strftime.trim()).to_string()
    } else {
        let time_fmt = match (use_24h, bar.clock_show_seconds) {
            (true, true) => "%H:%M:%S",
            (true, false) => "%H:%M",
            (false, true) => "%-I:%M:%S %p",
            (false, false) => "%-I:%M %p",
        };
        let time_str = now.format(time_fmt).to_string();
        if bar.clock_show_date {
            let date_fmt = match bar.clock_date_format.as_str() {
                "numeric" => "%m/%d",
                "iso" => "%Y-%m-%d",
                "weekday" => "%A",
                _ => "%a, %b %-d",
            };
            format!("{time_str}  {}", now.format(date_fmt))
        } else {
            time_str
        }
    };

    let active = ctx.active_shade == Some("calendar");
    let st = resolve_pill_style("clock", false, active, bar, ctx.theme);
    let fg = st.fg;
    let pill_box = bar_pill(
        text(label).size(ctx.theme.typo.label).color(fg),
        st,
        pill_h,
        11.0,
    );

    mouse_area(pill_box)
        .on_press(TopBarMessage::ToggleShade("calendar".into()))
        .into()
}

fn render_pss<'a>(ctx: &TopBarContext<'a>, pill_h: f32) -> Option<Element<'a, TopBarMessage>> {
    if ctx.memory.pss_mib <= 0.05 {
        return None;
    }
    let st = resolve_pill_style("pss", false, false, &ctx.cfg.bar, ctx.theme);
    let fg = ctx.theme.colors.on_surface_variant;
    Some(
        bar_pill(
            text(format!("PSS {:.1} MiB", ctx.memory.pss_mib))
                .size(10.5)
                .font(iced::Font::MONOSPACE)
                .color(fg),
            st,
            pill_h,
            9.0,
        )
        .into(),
    )
}

fn render_workspaces<'a>(ctx: &TopBarContext<'a>, pill_h: f32) -> Element<'a, TopBarMessage> {
    let bar = &ctx.cfg.bar;
    let c = ctx.theme.colors;
    let st = resolve_pill_style("workspaces", true, false, bar, ctx.theme);

    let mut ws_list: Vec<&expd_core::umbriel::Workspace> = ctx
        .compositor
        .workspaces
        .iter()
        .filter(|w| ctx.output_name.is_empty() || w.output.is_empty() || w.output == ctx.output_name)
        .filter(|w| !bar.ws_hide_empty || w.occupied || w.active || w.focused)
        .collect();
    ws_list.sort_by_key(|w| w.index);

    let mut items = row![].spacing(6).align_y(Alignment::Center);

    if ws_list.is_empty() {
        // Fallback indicator when compositor IPC hasn't reported workspaces yet.
        items = items.push(
            container(Space::new().width(18.0).height(8.0)).style(move |_| container::Style {
                background: Some(Background::Color(c.primary)),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    } else {
        for ws in ws_list {
            let is_active = ws.active || ws.focused;
            let ws_index = ws.index;
            let ws_output = ws.output.clone();

            if is_active {
                let wins = ctx.compositor.windows_in_workspace(&ws.id);
                let mut active_row = row![].spacing(4).align_y(Alignment::Center);
                if wins.is_empty() {
                    active_row = active_row.push(
                        text(if ws.name.is_empty() {
                            ws.index.to_string()
                        } else {
                            ws.name.clone()
                        })
                        .size(11.0)
                        .color(c.on_primary_container),
                    );
                } else {
                    for win in wins.into_iter().take(6) {
                        let focused = win.focused;
                        let wid = win.id.clone();
                        let icon_key = ctx
                            .apps
                            .icon_for_app_id(&win.app_id)
                            .unwrap_or_else(|| win.app_id.clone());
                        let icon_el = render_small_app_icon(
                            &icon_key,
                            &win.app_id,
                            14.0,
                            c.on_primary_container,
                            ctx.icon_cache,
                        );
                        let halo_bg = if focused {
                            with_alpha(c.primary, 0.34)
                        } else {
                            Color::TRANSPARENT
                        };
                        let win_chip = mouse_area(
                            container(icon_el)
                                .width(Length::Fixed(18.0))
                                .height(Length::Fixed(18.0))
                                .center_x(Length::Fixed(18.0))
                                .center_y(Length::Fixed(18.0))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(halo_bg)),
                                    border: Border {
                                        radius: 999.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }),
                        )
                        .on_press(TopBarMessage::FocusWindow(wid));
                        active_row = active_row.push(win_chip);
                    }
                }
                let pill_inner = container(active_row)
                    .height(Length::Fixed((pill_h - 6.0).max(18.0)))
                    .padding([0.0, 8.0])
                    .center_y(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c.primary_container)),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    });
                items = items.push(
                    mouse_area(pill_inner).on_press(TopBarMessage::FocusWorkspace {
                        index: ws_index,
                        output: ws_output,
                    }),
                );
            } else {
                let dot_sz = if ws.occupied { 8.0 } else { 6.0 };
                let dot_col = if ws.urgent {
                    c.error
                } else if ws.occupied {
                    c.on_surface_variant
                } else {
                    with_alpha(c.outline, 0.55)
                };
                let dot = container(Space::new().width(dot_sz).height(dot_sz)).style(move |_| {
                    container::Style {
                        background: Some(Background::Color(dot_col)),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                });
                items = items.push(
                    mouse_area(
                        container(dot)
                            .padding([4.0, 2.0])
                            .center_y(Length::Shrink),
                    )
                    .on_press(TopBarMessage::FocusWorkspace {
                        index: ws_index,
                        output: ws_output,
                    }),
                );
            }
        }
    }

    // Scratchpad chips
    if bar.ws_show_scratchpads {
        let pads = ctx.compositor.scratchpads();
        if !pads.is_empty() {
            items = items.push(
                container(Space::new().width(1.0).height(12.0)).style(move |_| container::Style {
                    background: Some(Background::Color(with_alpha(c.outline_variant, 0.7))),
                    ..Default::default()
                }),
            );
            for sp in pads {
                let sp_name = sp.name.clone();
                let icon_key = ctx
                    .apps
                    .icon_for_app_id(&sp.app_id)
                    .unwrap_or_else(|| sp.app_id.clone());
                let chip_fg = if sp.visible {
                    c.on_primary_container
                } else {
                    c.on_surface_variant
                };
                let chip_bg = if sp.visible {
                    c.primary_container
                } else {
                    with_alpha(c.surface_container_highest, 0.65)
                };
                let mut sp_row = row![render_small_app_icon(
                    &icon_key,
                    &sp.app_id,
                    13.0,
                    chip_fg,
                    ctx.icon_cache
                )]
                .spacing(4)
                .align_y(Alignment::Center);
                if sp.visible {
                    sp_row = sp_row.push(text(sp.name.clone()).size(10.5).color(chip_fg));
                }
                items = items.push(
                    mouse_area(
                        container(sp_row)
                            .height(Length::Fixed(20.0))
                            .padding([0.0, if sp.visible { 7.0 } else { 4.0 }])
                            .center_y(Length::Fixed(20.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(chip_bg)),
                                border: Border {
                                    radius: 999.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                    )
                    .on_press(TopBarMessage::ToggleScratchpad(sp_name)),
                );
            }
        }
    }

    let box_el = bar_pill(items, st, pill_h, 8.0);
    let mut area = mouse_area(box_el).on_middle_press(TopBarMessage::ToggleOverview);
    if bar.ws_scroll_switch {
        area = area.on_scroll(|delta| match delta {
            mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => {
                if y > 0.0 {
                    TopBarMessage::PrevWorkspace
                } else {
                    TopBarMessage::NextWorkspace
                }
            }
        });
    }
    area.into()
}

struct SpectrumBgProgram {
    bands: [f32; BAND_COUNT],
    color: Color,
}

impl<Message> canvas::Program<Message> for SpectrumBgProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        if bounds.width <= 4.0 || bounds.height <= 4.0 {
            return vec![frame.into_geometry()];
        }
        let n = BAND_COUNT as f32;
        let step = bounds.width / n;
        let bar_w = (step * 0.58).max(1.5);
        for (i, &val) in self.bands.iter().enumerate() {
            let v = val.clamp(0.0, 1.0);
            if v < 0.02 {
                continue;
            }
            let h = (v * bounds.height * 0.85).max(2.0);
            let x = i as f32 * step + (step - bar_w) * 0.5;
            let y = bounds.height - h;
            frame.fill_rectangle(Point::new(x, y), Size::new(bar_w, h), self.color);
        }
        vec![frame.into_geometry()]
    }
}

fn render_media<'a>(ctx: &TopBarContext<'a>, pill_h: f32) -> Option<Element<'a, TopBarMessage>> {
    let bar = &ctx.cfg.bar;
    let has_media = !ctx.media.bus_name.is_empty() && !ctx.media.title.is_empty();
    if !has_media && !bar.media_always_show {
        return None;
    }

    let c = ctx.theme.colors;
    let active_shade = ctx.active_shade == Some("media");
    let mut st = resolve_pill_style("media", true, active_shade, bar, ctx.theme);
    if !active_shade && ctx.media.is_playing && bar.media_dynamic_color {
        st.bg = with_alpha(c.primary_container, 0.88);
        st.fg = c.on_primary_container;
    }
    let fg = st.fg;
    let max_w = (bar.media_max_width.clamp(96, 360)) as f32;

    let label = if !has_media {
        "No media".to_string()
    } else if bar.media_show_artist && !ctx.media.artist.is_empty() {
        format!("{} · {}", ctx.media.title, ctx.media.artist)
    } else {
        ctx.media.title.clone()
    };

    let play_icon = if ctx.media.is_playing {
        IconName::Pause
    } else {
        IconName::Play
    };

    let mut content_row = row![].spacing(6).align_y(Alignment::Center);
    if bar.media_show_play_controls {
        content_row = content_row.push(
            mouse_area(vector_icon(play_icon, 13.0, fg)).on_press(TopBarMessage::MediaTogglePlay),
        );
    }
    content_row = content_row.push(MarqueeText::new(
        text(label).size(ctx.theme.typo.label).color(fg),
        (max_w - 34.0).max(48.0),
        ctx.media_hovered,
    ));

    let show_viz = ctx.media.is_playing && ctx.cfg.media.visualizer_enabled;
    let inner: Element<'a, TopBarMessage> = if show_viz {
        stack![
            Canvas::new(SpectrumBgProgram {
                bands: *ctx.spectrum,
                color: with_alpha(c.primary, 0.24),
            })
            .width(Length::Fill)
            .height(Length::Fixed(pill_h)),
            container(content_row)
                .height(Length::Fixed(pill_h))
                .padding([0.0, 10.0])
                .center_y(Length::Fixed(pill_h)),
        ]
        .into()
    } else {
        container(content_row)
            .height(Length::Fixed(pill_h))
            .padding([0.0, 10.0])
            .center_y(Length::Fixed(pill_h))
            .into()
    };

    let pill_box = container(inner)
        .max_width(max_w)
        .height(Length::Fixed(pill_h))
        .style(move |_| container::Style {
            background: Some(Background::Color(st.bg)),
            border: Border {
                color: st.border,
                width: st.border_width,
                radius: st.radius.into(),
            },
            ..Default::default()
        });

    let right_msg = if bar.media_right_click_volume {
        TopBarMessage::ToggleShade("mediaVolume".into())
    } else {
        TopBarMessage::MediaTogglePlay
    };

    Some(
        mouse_area(pill_box)
            .on_press(TopBarMessage::ToggleShade("media".into()))
            .on_middle_press(TopBarMessage::MediaTogglePlay)
            .on_right_press(right_msg)
            .on_enter(TopBarMessage::MediaHover(true))
            .on_exit(TopBarMessage::MediaHover(false))
            .into(),
    )
}

fn render_tray<'a>(ctx: &TopBarContext<'a>, pill_h: f32) -> Option<Element<'a, TopBarMessage>> {
    if ctx.tray.is_empty() {
        return None;
    }
    let st = resolve_pill_style("tray", false, false, &ctx.cfg.bar, ctx.theme);
    let icon_sz = (ctx.cfg.bar.tray_icon_size.clamp(12, 24)) as f32;
    let c = ctx.theme.colors;

    let mut r = row![].spacing(6).align_y(Alignment::Center);
    for item in ctx.tray {
        let icon_el: Element<'a, TopBarMessage> = if let Some(px) = &item.pixmap
            && px.width > 0
            && px.height > 0
            && !px.rgba.is_empty()
        {
            let handle =
                image::Handle::from_rgba(px.width as u32, px.height as u32, px.rgba.clone());
            image(handle)
                .width(Length::Fixed(icon_sz))
                .height(Length::Fixed(icon_sz))
                .into()
        } else {
            render_small_app_icon(
                &item.icon_name,
                &item.id,
                icon_sz,
                c.on_surface,
                ctx.icon_cache,
            )
        };

        let svc = item.service.clone();
        let obj = item.object_path.clone();
        let menu_svc = item.service.clone();
        let menu_path = item.menu_path.clone();
        let tip = if !item.title.is_empty() {
            item.title.clone()
        } else {
            item.id.clone()
        };

        let mut ma = mouse_area(
            container(icon_el)
                .width(Length::Fixed(icon_sz + 4.0))
                .height(Length::Fixed(icon_sz + 4.0))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .on_press(TopBarMessage::TrayActivate {
            service: svc,
            object_path: obj,
        })
        .on_enter(TopBarMessage::ShowTooltip(tip))
        .on_exit(TopBarMessage::HideTooltip);

        if !menu_path.is_empty() {
            ma = ma.on_right_press(TopBarMessage::TrayMenu {
                service: menu_svc,
                menu_path,
            });
        }
        r = r.push(ma);
    }

    Some(bar_pill(r, st, pill_h, 8.0).into())
}

fn render_keyboard<'a>(ctx: &TopBarContext<'a>, pill_h: f32) -> Option<Element<'a, TopBarMessage>> {
    if !ctx.compositor.has_multiple_layouts() && !ctx.cfg.bar.kb_always_show {
        return None;
    }
    let active = ctx.active_shade == Some("keyboard");
    let st = resolve_pill_style("keyboard", false, active, &ctx.cfg.bar, ctx.theme);
    let fg = st.fg;
    let code = ctx.compositor.current_layout_code();
    let label = if code.is_empty() {
        "KB".to_string()
    } else {
        code
    };

    Some(
        mouse_area(bar_pill(
            text(label).size(ctx.theme.typo.label).color(fg),
            st,
            pill_h,
            9.0,
        ))
        .on_press(TopBarMessage::ToggleShade("keyboard".into()))
        .on_right_press(TopBarMessage::NextKeyboardLayout)
        .into(),
    )
}

fn render_notifications<'a>(
    ctx: &TopBarContext<'a>,
    pill_h: f32,
) -> Option<Element<'a, TopBarMessage>> {
    let bar = &ctx.cfg.bar;
    if bar.notif_hide_when_empty && ctx.notif_count == 0 && !ctx.dnd {
        return None;
    }
    let active = ctx.active_shade == Some("notifications");
    let st = resolve_pill_style("notifications", false, active, bar, ctx.theme);
    let fg = st.fg;
    let c = ctx.theme.colors;
    let icon = if ctx.dnd {
        IconName::BellOff
    } else {
        IconName::Bell
    };

    let mut r = row![vector_icon(icon, 14.0, fg)]
        .spacing(4)
        .align_y(Alignment::Center);
    if bar.notif_show_badge && ctx.notif_count > 0 && !ctx.dnd {
        let dot_col = if active { c.on_primary } else { c.primary };
        r = r.push(
            container(Space::new().width(6.0).height(6.0)).style(move |_| container::Style {
                background: Some(Background::Color(dot_col)),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }

    Some(
        mouse_area(bar_pill(r, st, pill_h, 8.0))
            .on_press(TopBarMessage::ToggleShade("notifications".into()))
            .into(),
    )
}

struct BatteryCapsuleProgram {
    percent: u32,
    charging: bool,
    fg: Color,
    fill: Color,
    outline: Color,
}

impl<Message> canvas::Program<Message> for BatteryCapsuleProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let body_w = (bounds.width - 3.0).max(12.0);
        let body_h = (bounds.height - 2.0).max(8.0);
        let y0 = (bounds.height - body_h) * 0.5;

        // Outer shell
        let body = Path::rounded_rectangle(Point::new(0.5, y0), Size::new(body_w, body_h), 3.5.into());
        frame.stroke(
            &body,
            canvas::Stroke::default()
                .with_color(self.outline)
                .with_width(1.3),
        );

        // Positive terminal nub
        frame.fill_rectangle(
            Point::new(body_w + 1.2, bounds.height * 0.5 - 2.5),
            Size::new(2.0, 5.0),
            self.outline,
        );

        // Fill bar
        let frac = (self.percent.min(100) as f32) / 100.0;
        let inner_w = ((body_w - 4.0) * frac).max(if self.percent > 0 { 2.0 } else { 0.0 });
        if inner_w > 0.0 {
            let fill_rect = Path::rounded_rectangle(
                Point::new(2.5, y0 + 2.0),
                Size::new(inner_w, (body_h - 4.0).max(2.0)),
                2.0.into(),
            );
            frame.fill(&fill_rect, self.fill);
        }

        // Tiny charging lightning bolt centered
        if self.charging {
            let cx = 0.5 + body_w * 0.5;
            let cy = bounds.height * 0.5;
            let bolt = Path::new(|b| {
                b.move_to(Point::new(cx + 1.0, cy - 4.0));
                b.line_to(Point::new(cx - 2.0, cy + 0.5));
                b.line_to(Point::new(cx + 0.5, cy + 0.5));
                b.line_to(Point::new(cx - 1.0, cy + 4.0));
            });
            frame.stroke(
                &bolt,
                canvas::Stroke::default()
                    .with_color(self.fg)
                    .with_width(1.3),
            );
        }

        vec![frame.into_geometry()]
    }
}

fn render_status<'a>(ctx: &TopBarContext<'a>, pill_h: f32) -> Element<'a, TopBarMessage> {
    let bar = &ctx.cfg.bar;
    let c = ctx.theme.colors;
    let active = ctx.active_shade == Some("qs");
    let st = resolve_pill_style("status", false, active, bar, ctx.theme);
    let fg = st.fg;

    let mut r = row![].spacing(7).align_y(Alignment::Center);

    // 1. Mic muted indicator
    if ctx.audio.mic_muted {
        r = r.push(vector_icon(
            IconName::MicOff,
            13.5,
            if active { fg } else { c.error },
        ));
    }

    // 2. Network (Ethernet / Wi-Fi)
    if bar.status_show_network {
        let net_icon = if ctx.network.ethernet_connected {
            IconName::Ethernet
        } else if ctx.network.wifi_enabled && ctx.network.wifi_connected {
            IconName::Wifi
        } else {
            IconName::WifiOff
        };
        let net_col = if ctx.network.ethernet_connected || ctx.network.wifi_connected {
            fg
        } else {
            with_alpha(fg, 0.5)
        };
        r = r.push(vector_icon(net_icon, 14.0, net_col));
    }

    // 3. Bluetooth
    if bar.status_show_bluetooth && ctx.bluetooth.available && ctx.bluetooth.powered {
        let bt_col = if !ctx.bluetooth.connected_name.is_empty() {
            if active { fg } else { c.primary }
        } else {
            with_alpha(fg, 0.7)
        };
        r = r.push(vector_icon(IconName::Bluetooth, 13.5, bt_col));
    }

    // 4. Audio speaker + optional %
    if bar.status_show_audio {
        let vol_icon = if ctx.audio.muted || ctx.audio.volume <= 0.005 {
            IconName::VolumeMute
        } else if ctx.audio.volume < 0.45 {
            IconName::VolumeLow
        } else {
            IconName::VolumeHigh
        };
        r = r.push(vector_icon(vol_icon, 14.0, fg));
        if bar.status_show_volume_pct {
            r = r.push(
                text(format!("{}%", (ctx.audio.volume * 100.0).round() as i32))
                    .size(11.0)
                    .color(fg),
            );
        }
    }

    // 5. HiDPI Canvas battery capsule + optional %
    if bar.status_show_battery && ctx.battery.has_battery {
        let fill_col = if ctx.battery.charging {
            Color::from_rgb8(116, 224, 152)
        } else if ctx.battery.percent <= 20 {
            c.error
        } else {
            fg
        };
        r = r.push(
            Canvas::new(BatteryCapsuleProgram {
                percent: ctx.battery.percent,
                charging: ctx.battery.charging,
                fg: c.surface,
                fill: fill_col,
                outline: with_alpha(fg, 0.8),
            })
            .width(Length::Fixed(25.0))
            .height(Length::Fixed(14.0)),
        );
        if bar.status_show_battery_pct {
            r = r.push(
                text(format!("{}%", ctx.battery.percent))
                    .size(11.0)
                    .color(fg),
            );
        }
    }

    mouse_area(bar_pill(r, st, pill_h, 10.0))
        .on_press(TopBarMessage::ToggleShade("qs".into()))
        .into()
}

fn render_small_app_icon<'a>(
    icon_key: &str,
    fallback_name: &str,
    size: f32,
    tint: Color,
    cache: &RefCell<AppIconCache>,
) -> Element<'a, TopBarMessage> {
    match cache.borrow_mut().resolve(icon_key) {
        ResolvedIcon::Svg(handle) => svg(handle)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into(),
        ResolvedIcon::Raster(handle) => image(handle)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into(),
        ResolvedIcon::Missing => {
            let initial = fallback_name
                .chars()
                .next()
                .unwrap_or('•')
                .to_ascii_uppercase()
                .to_string();
            button(
                container(text(initial).size((size * 0.72).max(9.0)).color(tint))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .padding(0)
            .style(|_, _| button::Style {
                background: None,
                ..Default::default()
            })
            .into()
        }
    }
}
