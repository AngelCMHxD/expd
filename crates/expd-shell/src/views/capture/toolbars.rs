//! Floating toolbars, popovers, and docks for `CaptureOverlay` (`v2.1.0` parity):
//! - `AnnotationToolbar` (top pill)
//! - `ColorPickerPopover` (7 swatches + eyedropper + rainbow hue bar + custom hex input)
//! - `ScreenshotActionToolbar` (bottom pill with `bottomBarNear` auto-fade)
//! - `DelayRetakePopup` (delay numeric input + 0..10s slider + Retake button)
//! - `ColorPickerDock` (floating format preview pill + gliding HEX/RGB/HSL switcher + recent swatches)
//! - `InlineTextOverlay` + `ErrorPill`

use super::canvas::{contrast_color_for_hex, parse_hex_color};
use super::{
    AnnotationTool, CaptureMessage, CaptureMode, CaptureState, capture_delay_input_id,
    capture_hex_input_id, capture_inline_text_id,
};
use expd_core::capture_image::format_rgb_color;
use expd_core::config::ShellConfig;
use expd_ui::icons::{IconName, vector_icon};
use expd_ui::theme::{ExpdTheme, with_alpha};
use iced::advanced::layout::{Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget};
use iced::widget::{Space, button, column, container, mouse_area, row, text, text_input};
use iced::{
    Alignment, Background, Border, Color, Element, Event, Length, Padding, Point, Rectangle,
    Shadow, Size, Vector, mouse,
};

pub const PALETTE_COLORS: [&str; 7] = [
    "#FF4D4F", "#FAAD14", "#52C41A", "#1890FF", "#9254DE", "#FFFFFF", "#111827",
];

fn toolbar_divider<'a>(color: Color, height: f32) -> Element<'a, CaptureMessage> {
    container(Space::new().width(Length::Fixed(1.0)).height(Length::Fixed(height)))
        .width(Length::Fixed(1.0))
        .height(Length::Fixed(height))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            ..Default::default()
        })
        .into()
}

fn icon_btn<'a>(
    icon: IconName,
    icon_size: f32,
    box_size: f32,
    radius: f32,
    fg: Color,
    hover_bg: Color,
    active_bg: Option<Color>,
    opacity: f32,
    msg: Option<CaptureMessage>,
) -> Element<'a, CaptureMessage> {
    let fg_eff = with_alpha(fg, fg.a * opacity);
    let has_msg = msg.is_some();
    let mut b = button(
        container(vector_icon(icon, icon_size, fg_eff))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(box_size))
    .height(Length::Fixed(box_size))
    .padding(0)
    .style(move |_t, status| {
        let bg = if let Some(abg) = active_bg {
            abg
        } else if has_msg
            && matches!(status, button::Status::Hovered | button::Status::Pressed)
        {
            hover_bg
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg_eff,
            border: Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    });
    if let Some(m) = msg {
        b = b.on_press(m);
    }
    b.into()
}

// ───────────────────── 1. Top AnnotationToolbar (height 46, radius 23) ─────────────────────

pub fn annotation_toolbar<'a>(
    state: &'a CaptureState,
    theme: &ExpdTheme,
) -> Element<'a, CaptureMessage> {
    let c = &theme.colors;
    let hover_bg = with_alpha(c.on_surface, 0.10);
    let div_col = c.glass_border();

    let close_btn = icon_btn(
        IconName::Close,
        15.0,
        32.0,
        10.0,
        c.on_surface,
        hover_bg,
        None,
        1.0,
        Some(CaptureMessage::CloseRequested),
    );

    let can_undo = !state.annotations.is_empty();
    let can_redo = !state.redo_stack.is_empty();
    let undo_btn = icon_btn(
        IconName::Undo,
        15.0,
        32.0,
        10.0,
        c.on_surface,
        hover_bg,
        None,
        if can_undo { 1.0 } else { 0.35 },
        can_undo.then_some(CaptureMessage::Undo),
    );
    let redo_btn = icon_btn(
        IconName::Redo,
        15.0,
        32.0,
        10.0,
        c.on_surface,
        hover_bg,
        None,
        if can_redo { 1.0 } else { 0.35 },
        can_redo.then_some(CaptureMessage::Redo),
    );

    let tools: [(AnnotationTool, IconName); 10] = [
        (AnnotationTool::Select, IconName::SelectMarquee),
        (AnnotationTool::Pen, IconName::Pen),
        (AnnotationTool::Highlighter, IconName::Highlighter),
        (AnnotationTool::Line, IconName::LineTool),
        (AnnotationTool::Arrow, IconName::ArrowTool),
        (AnnotationTool::Rect, IconName::RectTool),
        (AnnotationTool::Ellipse, IconName::EllipseTool),
        (AnnotationTool::Text, IconName::TextTool),
        (AnnotationTool::Number, IconName::NumberBadge),
        (AnnotationTool::Eraser, IconName::Eraser),
    ];

    let mut r = row![
        close_btn,
        toolbar_divider(div_col, 18.0),
        undo_btn,
        redo_btn,
        toolbar_divider(div_col, 18.0),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    for (tool, icon) in tools {
        let active = state.active_tool == tool;
        r = r.push(icon_btn(
            icon,
            16.0,
            34.0,
            11.0,
            if active { c.on_primary } else { c.on_surface },
            hover_bg,
            active.then_some(c.primary),
            1.0,
            Some(CaptureMessage::SelectTool(tool)),
        ));
    }

    r = r.push(toolbar_divider(div_col, 18.0));

    // Color swatch (30x30, radius 9) with centered stroke-size dot (6 / 9 / 12px)
    let swatch_col = parse_hex_color(&state.active_color, 1.0);
    let dot_col = contrast_color_for_hex(&state.active_color);
    let dot_sz = if state.stroke_width <= 3.0 {
        6.0
    } else if state.stroke_width <= 6.0 {
        9.0
    } else {
        12.0
    };
    let swatch_border = if state.color_picker_open {
        c.primary
    } else {
        div_col
    };
    let swatch_btn = button(
        container(
            container(
                Space::new()
                    .width(Length::Fixed(dot_sz))
                    .height(Length::Fixed(dot_sz)),
            )
            .width(Length::Fixed(dot_sz))
            .height(Length::Fixed(dot_sz))
            .style(move |_| container::Style {
                background: Some(Background::Color(dot_col)),
                border: Border {
                    radius: (dot_sz * 0.5).into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(Length::Fixed(30.0))
    .height(Length::Fixed(30.0))
    .padding(0)
    .on_press(CaptureMessage::ToggleColorPicker)
    .style(move |_t, _st| button::Style {
        background: Some(Background::Color(swatch_col)),
        border: Border {
            color: swatch_border,
            width: 2.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    });
    r = r.push(swatch_btn);

    // Stroke size cycle button (S / M / L)
    let size_lbl = if state.stroke_width <= 3.0 {
        "S"
    } else if state.stroke_width <= 6.0 {
        "M"
    } else {
        "L"
    };
    let fg_surf = c.on_surface;
    let stroke_btn = button(
        container(
            text(size_lbl)
                .size(11)
                .font(theme.font_sans_bold)
                .color(fg_surf),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(Length::Fixed(30.0))
    .height(Length::Fixed(30.0))
    .padding(0)
    .on_press(CaptureMessage::CycleStrokeWidth)
    .style(move |_t, status| {
        let bg = if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            hover_bg
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg_surf,
            border: Border {
                radius: 9.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    });
    r = r.push(stroke_btn);

    let bg = c.glass_surface_high();
    let border = c.glass_border();
    let pill = container(r)
        .height(Length::Fixed(46.0))
        .padding(Padding {
            top: 0.0,
            right: 10.0,
            bottom: 0.0,
            left: 10.0,
        })
        .center_y(Length::Fixed(46.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border,
                width: 1.0,
                radius: 23.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(Color::BLACK, 0.28),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..Default::default()
        });

    // Absorb pointer events so clicking empty pill space does not leak to canvas
    mouse_area(pill)
        .on_press(CaptureMessage::Noop)
        .on_right_press(CaptureMessage::Noop)
        .into()
}

// ───────────────────── 2. Annotation ColorPickerPopover ─────────────────────

pub fn color_picker_popover<'a>(
    state: &'a CaptureState,
    theme: &ExpdTheme,
) -> Element<'a, CaptureMessage> {
    let c = &theme.colors;
    let border_col = c.glass_border();
    let prim = c.primary;

    // Row 1: 7 preset swatches + Eyedropper button
    let mut sw_row = row![].spacing(8).align_y(Alignment::Center);
    for hex in PALETTE_COLORS {
        let active = state.active_color.eq_ignore_ascii_case(hex);
        let col = parse_hex_color(hex, 1.0);
        let bcol = if active { prim } else { border_col };
        let bw = if active { 2.5 } else { 1.0 };
        let hex_owned = hex.to_string();
        sw_row = sw_row.push(
            button(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fixed(22.0))
                .height(Length::Fixed(22.0))
                .padding(0)
                .on_press(CaptureMessage::PickAnnotationColor(hex_owned, true))
                .style(move |_t, _st| button::Style {
                    background: Some(Background::Color(col)),
                    border: Border {
                        color: bcol,
                        width: bw,
                        radius: 11.0.into(),
                    },
                    ..Default::default()
                }),
        );
    }

    let eye_active = state.active_tool == AnnotationTool::Eyedrop;
    let eye_bg = if eye_active {
        c.primary
    } else {
        c.surface_container_high
    };
    let eye_hover = if eye_active {
        c.primary
    } else {
        c.surface_container_highest
    };
    let eye_fg = if eye_active {
        c.on_primary
    } else {
        c.on_surface
    };
    sw_row = sw_row.push(
        button(
            container(vector_icon(IconName::Pipette, 14.0, eye_fg))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(Length::Fixed(26.0))
        .height(Length::Fixed(26.0))
        .padding(0)
        .on_press(CaptureMessage::StartEyedrop)
        .style(move |_t, status| {
            let bg = if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                eye_hover
            } else {
                eye_bg
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: eye_fg,
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }),
    );

    // Row 2: Rainbow Hue Bar (height 16, radius 8)
    let hue_bar: Element<'a, CaptureMessage> = Element::new(HueBarWidget {
        border_color: border_col,
    });

    // Row 3: Live preview chip (18x18, radius 6) + custom hex input (height 26, radius 8)
    let preview_col = parse_hex_color(&state.active_color, 1.0);
    let chip = container(Space::new().width(Length::Fixed(18.0)).height(Length::Fixed(18.0)))
        .width(Length::Fixed(18.0))
        .height(Length::Fixed(18.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(preview_col)),
            border: Border {
                color: border_col,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        });

    let surf_high = c.surface_container_high;
    let fg_surf = c.on_surface;
    let fg_var = c.on_surface_variant;
    let prim_cont = c.primary_container;
    let hex_in = text_input("#FF4D4F", &state.hex_input)
        .id(capture_hex_input_id())
        .size(11)
        .font(theme.font_mono)
        .padding(Padding {
            top: 4.0,
            right: 8.0,
            bottom: 4.0,
            left: 8.0,
        })
        .width(Length::Fill)
        .on_input(CaptureMessage::HexInputChanged)
        .on_submit(CaptureMessage::HexInputSubmitted)
        .style(move |_t, status| {
            let bcol = if matches!(status, text_input::Status::Focused { .. }) {
                prim
            } else {
                border_col
            };
            text_input::Style {
                background: Background::Color(surf_high),
                border: Border {
                    color: bcol,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                icon: fg_var,
                placeholder: fg_var,
                value: fg_surf,
                selection: prim_cont,
            }
        });

    let hex_row = row![chip, hex_in]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let bg = c.glass_surface_high();
    let card = container(
        column![sw_row, hue_bar, hex_row]
            .spacing(10)
            .width(Length::Fixed(240.0)),
    )
    .padding(Padding {
        top: 10.0,
        right: 12.0,
        bottom: 10.0,
        left: 12.0,
    })
    .style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(Color::BLACK, 0.30),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        },
        ..Default::default()
    });

    mouse_area(card)
        .on_press(CaptureMessage::Noop)
        .on_right_press(CaptureMessage::Noop)
        .into()
}

#[derive(Default)]
struct HueBarState {
    dragging: bool,
}

struct HueBarWidget {
    border_color: Color,
}

impl HueBarWidget {
    fn hue_hex_at(bounds: Rectangle, x: f32) -> String {
        let h = ((x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0);
        hsl_to_hex(h * 360.0, 0.92, 0.55)
    }
}

impl Widget<CaptureMessage, iced::Theme, iced::Renderer> for HueBarWidget {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<HueBarState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(HueBarState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(16.0))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &iced::Renderer, limits: &Limits) -> Node {
        Node::new(Size::new(limits.max().width, 16.0))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, CaptureMessage>,
        _viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let st = tree.state.downcast_mut::<HueBarState>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_over(b) {
                    st.dragging = true;
                    shell.publish(CaptureMessage::PickAnnotationColor(
                        Self::hue_hex_at(b, pos.x),
                        false,
                    ));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if st.dragging => {
                shell.publish(CaptureMessage::PickAnnotationColor(
                    Self::hue_hex_at(b, position.x),
                    false,
                ));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if st.dragging => {
                st.dragging = false;
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let st = tree.state.downcast_ref::<HueBarState>();
        if st.dragging || cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let b = layout.bounds();
        let segs = 36usize;
        let sw = b.width / segs as f32;
        for i in 0..segs {
            let h = (i as f32 + 0.5) / segs as f32 * 360.0;
            let (r, g, bl) = hsl_to_rgb(h, 0.92, 0.55);
            let rad = if i == 0 {
                iced::border::Radius {
                    top_left: 8.0,
                    top_right: 0.0,
                    bottom_right: 0.0,
                    bottom_left: 8.0,
                }
            } else if i + 1 == segs {
                iced::border::Radius {
                    top_left: 0.0,
                    top_right: 8.0,
                    bottom_right: 8.0,
                    bottom_left: 0.0,
                }
            } else {
                0.0.into()
            };
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: b.x + i as f32 * sw,
                        y: b.y,
                        width: sw + 0.6,
                        height: b.height,
                    },
                    border: Border {
                        radius: rad,
                        ..Default::default()
                    },
                    ..Quad::default()
                },
                Background::Color(Color::from_rgb8(r, g, bl)),
            );
        }
        renderer.fill_quad(
            Quad {
                bounds: b,
                border: Border {
                    color: self.border_color,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..Quad::default()
            },
            Background::Color(Color::TRANSPARENT),
        );
    }
}

// ───────────────────── 3. Bottom ScreenshotActionToolbar (height 52, radius 26) ─────────────────────

pub fn screenshot_action_toolbar<'a>(
    state: &'a CaptureState,
    theme: &ExpdTheme,
) -> Element<'a, CaptureMessage> {
    let faded = theme.with_opacity(state.bottom_bar_opacity.clamp(0.15, 1.0));
    let c = &faded.colors;
    let op = state.bottom_bar_opacity.clamp(0.15, 1.0);

    let mut r = row![].spacing(8).align_y(Alignment::Center);

    if state.mode == CaptureMode::Screenshot {
        let delay_bg = if state.delay_popup_open {
            c.primary_container
        } else {
            c.surface_container_high
        };
        let delay_hover = if state.delay_popup_open {
            c.primary_container
        } else {
            c.surface_container_highest
        };
        let delay_fg = if state.delay_popup_open {
            c.on_primary_container
        } else {
            c.on_surface
        };
        r = r.push(
            button(
                container(vector_icon(IconName::Timer, 15.0, delay_fg))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(Length::Fixed(36.0))
            .height(Length::Fixed(36.0))
            .padding(0)
            .on_press(CaptureMessage::ToggleDelayPopup)
            .style(move |_t, status| button::Style {
                background: Some(Background::Color(
                    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        delay_hover
                    } else {
                        delay_bg
                    },
                )),
                text_color: delay_fg,
                border: Border {
                    radius: 18.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }

    // Full screen button (both screenshot & record)
    let fs_bg = c.surface_container_high;
    let fs_hover = c.surface_container_highest;
    let fs_fg = c.on_surface;
    r = r.push(
        button(
            container(row![
                vector_icon(IconName::Fullscreen, 15.0, fs_fg),
                text("Full screen")
                    .size(12)
                    .font(faded.font_sans_medium)
                    .color(fs_fg),
            ]
            .spacing(6)
            .align_y(Alignment::Center))
            .height(Length::Fill)
            .center_y(Length::Fill),
        )
        .height(Length::Fixed(36.0))
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        })
        .on_press(CaptureMessage::SelectFullScreen)
        .style(move |_t, status| button::Style {
            background: Some(Background::Color(
                if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    fs_hover
                } else {
                    fs_bg
                },
            )),
            text_color: fs_fg,
            border: Border {
                radius: 18.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }),
    );

    if state.mode == CaptureMode::Screenshot {
        // Copy button
        let copy_bg = c.surface_container_high;
        let copy_hover = c.primary_container;
        let copy_fg = c.on_surface;
        let copy_fg_hover = c.on_primary_container;
        r = r.push(
            button(
                container(row![
                    vector_icon(IconName::Copy, 15.0, copy_fg),
                    text("Copy")
                        .size(12)
                        .font(faded.font_sans_semibold)
                        .color(copy_fg),
                ]
                .spacing(6)
                .align_y(Alignment::Center))
                .height(Length::Fill)
                .center_y(Length::Fill),
            )
            .height(Length::Fixed(36.0))
            .padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            })
            .on_press(CaptureMessage::CommitScreenshot {
                save: false,
                copy: true,
            })
            .style(move |_t, status| {
                let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if hov { copy_hover } else { copy_bg })),
                    text_color: if hov { copy_fg_hover } else { copy_fg },
                    border: Border {
                        radius: 18.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }),
        );

        // Save primary button
        let save_bg = c.primary;
        let save_hover = Color::from_rgba(
            (save_bg.r * 1.08).min(1.0),
            (save_bg.g * 1.08).min(1.0),
            (save_bg.b * 1.08).min(1.0),
            save_bg.a,
        );
        let save_fg = c.on_primary;
        r = r.push(
            button(
                container(row![
                    vector_icon(IconName::Save, 15.0, save_fg),
                    text("Save")
                        .size(12)
                        .font(faded.font_sans_semibold)
                        .color(save_fg),
                ]
                .spacing(6)
                .align_y(Alignment::Center))
                .height(Length::Fill)
                .center_y(Length::Fill),
            )
            .height(Length::Fixed(36.0))
            .padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            })
            .on_press(CaptureMessage::CommitScreenshot {
                save: true,
                copy: true, // app overrides with cfg.screenshots.copy_to_clipboard
            })
            .style(move |_t, status| button::Style {
                background: Some(Background::Color(
                    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        save_hover
                    } else {
                        save_bg
                    },
                )),
                text_color: save_fg,
                border: Border {
                    radius: 18.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    } else if state.mode == CaptureMode::Record {
        let rec_bg = Color::from_rgba(0xE5 as f32 / 255.0, 0x48 as f32 / 255.0, 0x4D as f32 / 255.0, op);
        let rec_hover = Color::from_rgba(1.0, 0x6B as f32 / 255.0, 0x6B as f32 / 255.0, op);
        let rec_fg = Color::from_rgba(1.0, 1.0, 1.0, op);
        r = r.push(
            button(
                container(row![
                    vector_icon(IconName::Record, 15.0, rec_fg),
                    text("Start Recording")
                        .size(12)
                        .font(faded.font_sans_semibold)
                        .color(rec_fg),
                ]
                .spacing(6)
                .align_y(Alignment::Center))
                .height(Length::Fill)
                .center_y(Length::Fill),
            )
            .height(Length::Fixed(36.0))
            .padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            })
            .on_press(CaptureMessage::CommitRecord)
            .style(move |_t, status| button::Style {
                background: Some(Background::Color(
                    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        rec_hover
                    } else {
                        rec_bg
                    },
                )),
                text_color: rec_fg,
                border: Border {
                    radius: 18.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }

    // Cancel button (36x36)
    r = r.push(icon_btn(
        IconName::Close,
        16.0,
        36.0,
        18.0,
        c.on_surface_variant,
        with_alpha(c.on_surface, 0.10 * op),
        None,
        1.0,
        Some(CaptureMessage::CloseRequested),
    ));

    let bg = c.glass_surface_high();
    let border = c.glass_border();
    let bar = container(r)
        .height(Length::Fixed(52.0))
        .padding(Padding {
            top: 0.0,
            right: 9.0,
            bottom: 0.0,
            left: 9.0,
        })
        .center_y(Length::Fixed(52.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border,
                width: 1.0,
                radius: 26.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(Color::BLACK, 0.28 * op),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..Default::default()
        });

    mouse_area(bar)
        .on_enter(CaptureMessage::BottomBarHovered(true))
        .on_exit(CaptureMessage::BottomBarHovered(false))
        .on_press(CaptureMessage::Noop)
        .on_right_press(CaptureMessage::Noop)
        .into()
}

// ───────────────────── 4. DelayRetakePopup (width 260, radius 20) ─────────────────────

pub fn delay_retake_popup<'a>(
    state: &'a CaptureState,
    theme: &ExpdTheme,
) -> Element<'a, CaptureMessage> {
    let c = &theme.colors;
    let border_col = c.glass_border();
    let prim = c.primary;
    let surf_highest = c.surface_container_highest;
    let fg_surf = c.on_surface;
    let fg_var = c.on_surface_variant;
    let prim_cont = c.primary_container;

    let num_input = text_input("3", &state.delay_input)
        .id(capture_delay_input_id())
        .size(11)
        .font(iced::Font {
            weight: iced::font::Weight::Semibold,
            ..theme.font_mono
        })
        .align_x(iced::alignment::Horizontal::Right)
        .padding(Padding {
            top: 3.0,
            right: 6.0,
            bottom: 3.0,
            left: 6.0,
        })
        .width(Length::Fixed(52.0))
        .on_input(CaptureMessage::DelayInputChanged)
        .on_submit(CaptureMessage::RequestRetake)
        .style(move |_t, status| {
            let bcol = if matches!(status, text_input::Status::Focused { .. }) {
                prim
            } else {
                Color::TRANSPARENT
            };
            text_input::Style {
                background: Background::Color(surf_highest),
                border: Border {
                    color: bcol,
                    width: 1.5,
                    radius: 12.0.into(),
                },
                icon: fg_var,
                placeholder: fg_var,
                value: fg_surf,
                selection: prim_cont,
            }
        });

    let header = row![
        vector_icon(IconName::Timer, 15.0, c.on_surface_variant),
        text("Delay")
            .size(12)
            .font(theme.font_sans_medium)
            .color(c.on_surface),
        Space::new().width(Length::Fill),
        num_input,
        text("s")
            .size(11)
            .font(theme.font_sans)
            .color(c.on_surface_variant),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let slider: Element<'a, CaptureMessage> = Element::new(DelaySliderWidget {
        value: state.retake_delay,
        track_bg: c.surface_container_highest,
        fill_col: c.primary,
    });

    let retake_bg = c.primary;
    let retake_hover = Color::from_rgba(
        (retake_bg.r * 1.10).min(1.0),
        (retake_bg.g * 1.10).min(1.0),
        (retake_bg.b * 1.10).min(1.0),
        retake_bg.a,
    );
    let retake_fg = c.on_primary;
    let retake_btn = button(
        container(
            row![
                vector_icon(IconName::Refresh, 14.0, retake_fg),
                text("Retake")
                    .size(12)
                    .font(theme.font_sans_semibold)
                    .color(retake_fg),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(34.0))
    .padding(0)
    .on_press(CaptureMessage::RequestRetake)
    .style(move |_t, status| button::Style {
        background: Some(Background::Color(
            if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                retake_hover
            } else {
                retake_bg
            },
        )),
        text_color: retake_fg,
        border: Border {
            radius: 17.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    let bg = c.glass_surface_high();
    let card = container(
        column![header, slider, retake_btn]
            .spacing(10)
            .width(Length::Fill),
    )
    .width(Length::Fixed(260.0))
    .padding(Padding::from(12.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 20.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(Color::BLACK, 0.30),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        },
        ..Default::default()
    });

    mouse_area(card)
        .on_press(CaptureMessage::Noop)
        .on_right_press(CaptureMessage::Noop)
        .into()
}

#[derive(Default)]
struct DelaySliderState {
    dragging: bool,
}

struct DelaySliderWidget {
    value: f32,
    track_bg: Color,
    fill_col: Color,
}

impl DelaySliderWidget {
    fn val_at(bounds: Rectangle, x: f32) -> f32 {
        let r = ((x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0);
        (r * 100.0).round() / 10.0 // 0.0..10.0 in 0.1s increments
    }
}

impl Widget<CaptureMessage, iced::Theme, iced::Renderer> for DelaySliderWidget {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DelaySliderState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(DelaySliderState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(24.0))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &iced::Renderer, limits: &Limits) -> Node {
        Node::new(Size::new(limits.max().width, 24.0))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, CaptureMessage>,
        _viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let st = tree.state.downcast_mut::<DelaySliderState>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_over(b) {
                    st.dragging = true;
                    shell.publish(CaptureMessage::SetRetakeDelay(Self::val_at(b, pos.x)));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if st.dragging => {
                shell.publish(CaptureMessage::SetRetakeDelay(Self::val_at(b, position.x)));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if st.dragging => {
                st.dragging = false;
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let st = tree.state.downcast_ref::<DelaySliderState>();
        if st.dragging || cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let b = layout.bounds();
        let ratio = (self.value / 10.0).clamp(0.0, 1.0);
        let track_y = b.y + (b.height - 6.0) * 0.5;
        let thumb_x = (b.x + ratio * b.width).clamp(b.x + 2.0, b.x + b.width - 2.0);

        // Background track
        renderer.fill_quad(
            Quad {
                bounds: Rectangle {
                    x: b.x,
                    y: track_y,
                    width: b.width,
                    height: 6.0,
                },
                border: Border {
                    radius: 3.0.into(),
                    ..Default::default()
                },
                ..Quad::default()
            },
            Background::Color(self.track_bg),
        );
        // Active track fill
        let fill_w = (thumb_x - b.x).max(0.0);
        if fill_w > 1.0 {
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: b.x,
                        y: track_y,
                        width: fill_w,
                        height: 6.0,
                    },
                    border: Border {
                        radius: 3.0.into(),
                        ..Default::default()
                    },
                    ..Quad::default()
                },
                Background::Color(self.fill_col),
            );
        }
        // Vertical 4x20 bar thumb
        renderer.fill_quad(
            Quad {
                bounds: Rectangle {
                    x: thumb_x - 2.0,
                    y: b.y + (b.height - 20.0) * 0.5,
                    width: 4.0,
                    height: 20.0,
                },
                border: Border {
                    radius: 2.0.into(),
                    ..Default::default()
                },
                ..Quad::default()
            },
            Background::Color(self.fill_col),
        );
    }
}

// ───────────────────── 5. ColorPickerDock (floating preview + format switcher + recents) ─────────────────────

pub fn color_picker_dock<'a>(
    state: &'a CaptureState,
    cfg: &'a ShellConfig,
    theme: &ExpdTheme,
) -> Element<'a, CaptureMessage> {
    let c = &theme.colors;
    let body_color = if theme.colors.dark_mode {
        c.surface_container
    } else {
        Color::from_rgb8(0x2A, 0x24, 0x22)
    };
    let body_fg = if theme.colors.dark_mode {
        c.on_surface
    } else {
        Color::from_rgb8(0xF5, 0xF2, 0xF0)
    };

    // Format switcher (HEX / RGB / HSL) with gliding primaryContainer pill
    let active_fmt = state.active_color_format(cfg);
    let fmts = ["hex", "rgb", "hsl"];
    let mut fmt_items: Vec<Element<'a, CaptureMessage>> = Vec::with_capacity(3);
    for fmt in fmts {
        let is_act = active_fmt == fmt;
        let lbl_col = if is_act {
            c.on_primary_container
        } else {
            c.on_surface_variant
        };
        let label = fmt.to_ascii_uppercase();
        let fmt_s = fmt.to_string();
        let fmt_h = fmt.to_string();
        let item = mouse_area(
            container(
                text(label)
                    .size(11)
                    .font(if is_act {
                        theme.font_sans_bold
                    } else {
                        theme.font_sans_medium
                    })
                    .color(lbl_col),
            )
            .width(Length::Fixed(44.0))
            .height(Length::Fixed(30.0))
            .center_x(Length::Fixed(44.0))
            .center_y(Length::Fixed(30.0)),
        )
        .on_press(CaptureMessage::SetColorFormat(fmt_s))
        .on_enter(CaptureMessage::HoverColorFormat(Some(fmt_h)))
        .on_exit(CaptureMessage::HoverColorFormat(None))
        .interaction(mouse::Interaction::Pointer);
        fmt_items.push(item.into());
    }

    let switcher: Element<'a, CaptureMessage> = Element::new(GlidingFormatSwitcher {
        items: fmt_items,
        pill_x: state.fmt_pill_x.value(),
        pill_w: state.fmt_pill_w.value(),
        pill_color: c.primary_container,
    });

    let mut dock_row = row![switcher].spacing(10).align_y(Alignment::Center);

    if !cfg.screenshots.recent_colors.is_empty() {
        dock_row = dock_row.push(toolbar_divider(c.outline_variant, 22.0));
        let mut sw_row = row![].spacing(6).align_y(Alignment::Center);
        for hex in cfg.screenshots.recent_colors.iter().take(6) {
            let col = parse_hex_color(hex, 1.0);
            let contrast = contrast_color_for_hex(hex);
            let b_rest = with_alpha(contrast, 0.35);
            let hex_l = hex.clone();
            let hex_r = hex.clone();
            let sw = mouse_area(
                container(Space::new().width(Length::Fixed(24.0)).height(Length::Fixed(24.0)))
                    .width(Length::Fixed(24.0))
                    .height(Length::Fixed(24.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(col)),
                        border: Border {
                            color: b_rest,
                            width: 1.5,
                            radius: 12.0.into(),
                        },
                        ..Default::default()
                    }),
            )
            .on_press(CaptureMessage::ClickRecentColor {
                hex: hex_l,
                keep_open: false,
            })
            .on_right_press(CaptureMessage::ClickRecentColor {
                hex: hex_r,
                keep_open: true,
            })
            .interaction(mouse::Interaction::Pointer);
            sw_row = sw_row.push(sw);
        }
        dock_row = dock_row.push(sw_row);
    }

    dock_row = dock_row.push(toolbar_divider(c.outline_variant, 22.0));

    let has_badge = !state.copied_badge.is_empty();
    let hint_text = if has_badge {
        state.copied_badge.as_str()
    } else {
        "Click copy  •  Shift+Click multi  •  Tab format  •  Esc"
    };
    dock_row = dock_row.push(
        text(hint_text)
            .size(11)
            .font(if has_badge {
                theme.font_sans_semibold
            } else {
                theme.font_sans
            })
            .color(if has_badge {
                c.primary
            } else {
                c.on_surface_variant
            }),
    );

    let dock_bg = with_alpha(c.surface_container, 0.94);
    let dock_border = with_alpha(c.outline_variant, 0.80);
    let dock_pill = container(dock_row)
        .padding(Padding {
            top: 8.0,
            right: 12.0,
            bottom: 8.0,
            left: 12.0,
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(dock_bg)),
            border: Border {
                color: dock_border,
                width: 1.5,
                radius: 26.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(Color::BLACK, 0.30),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..Default::default()
        });

    let mut stack_col = column![].spacing(10).align_x(Alignment::Center);

    // Floating format preview pill 10px above dock when dock hovered & sample exists
    if state.dock_hovered
        && let Some(sample) = &state.sample
    {
        let preview_fmt = state
            .hovered_format
            .as_deref()
            .unwrap_or(active_fmt);
        let val_str = format_rgb_color(sample.r, sample.g, sample.b, preview_fmt);
        let sw_col = Color::from_rgb8(sample.r, sample.g, sample.b);
        let preview_pill = container(
            row![
                container(
                    Space::new()
                        .width(Length::Fixed(12.0))
                        .height(Length::Fixed(12.0))
                )
                .width(Length::Fixed(12.0))
                .height(Length::Fixed(12.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(sw_col)),
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.35),
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..Default::default()
                }),
                text(val_str)
                    .size(13)
                    .font(iced::Font {
                        weight: iced::font::Weight::Medium,
                        ..theme.font_mono
                    })
                    .color(body_fg),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(36.0))
        .padding(Padding {
            top: 0.0,
            right: 14.0,
            bottom: 0.0,
            left: 14.0,
        })
        .center_y(Length::Fixed(36.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(body_color)),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                width: 1.0,
                radius: 18.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(Color::BLACK, 0.28),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            },
            ..Default::default()
        });
        stack_col = stack_col.push(preview_pill);
    }

    stack_col = stack_col.push(dock_pill);

    mouse_area(stack_col)
        .on_enter(CaptureMessage::DockHovered(true))
        .on_exit(CaptureMessage::DockHovered(false))
        .on_press(CaptureMessage::Noop)
        .on_right_press(CaptureMessage::Noop)
        .into()
}

struct GlidingFormatSwitcher<'a> {
    items: Vec<Element<'a, CaptureMessage>>,
    pill_x: f32,
    pill_w: f32,
    pill_color: Color,
}

impl<'a> Widget<CaptureMessage, iced::Theme, iced::Renderer> for GlidingFormatSwitcher<'a> {
    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.items);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(44.0 * 3.0 + 8.0), Length::Fixed(30.0))
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, _limits: &Limits) -> Node {
        let mut nodes = Vec::with_capacity(self.items.len());
        let mut x = 0.0;
        for (i, item) in self.items.iter_mut().enumerate() {
            let mut n = item.as_widget_mut().layout(
                &mut tree.children[i],
                renderer,
                &Limits::new(Size::ZERO, Size::new(44.0, 30.0)),
            );
            n.move_to_mut(Point::new(x, 0.0));
            x += 44.0 + 4.0;
            nodes.push(n);
        }
        Node::with_children(Size::new(44.0 * 3.0 + 8.0, 30.0), nodes)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, CaptureMessage>,
        viewport: &Rectangle,
    ) {
        for ((item, ctree), clayout) in self
            .items
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            item.as_widget_mut().update(
                ctree, event, clayout, cursor, renderer, clipboard, shell, viewport,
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
        for ((item, ctree), clayout) in self
            .items
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            let m = item
                .as_widget()
                .mouse_interaction(ctree, clayout, cursor, viewport, renderer);
            if m != mouse::Interaction::default() {
                return m;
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
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((item, ctree), clayout) in self
                .items
                .iter_mut()
                .zip(tree.children.iter_mut())
                .zip(layout.children())
            {
                item.as_widget_mut()
                    .operate(ctree, clayout, renderer, operation);
            }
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

        let b = layout.bounds();
        renderer.fill_quad(
            Quad {
                bounds: Rectangle {
                    x: b.x + self.pill_x,
                    y: b.y,
                    width: self.pill_w.max(20.0),
                    height: 30.0,
                },
                border: Border {
                    radius: 15.0.into(),
                    ..Default::default()
                },
                ..Quad::default()
            },
            Background::Color(self.pill_color),
        );

        for ((item, ctree), clayout) in self
            .items
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            item.as_widget()
                .draw(ctree, renderer, theme, style, clayout, cursor, viewport);
        }
    }
}

// ───────────────────── 6. Inline Text Input & Error Pill ─────────────────────

pub fn inline_text_box<'a>(
    state: &'a CaptureState,
    theme: &ExpdTheme,
) -> Element<'a, CaptureMessage> {
    let c = &theme.colors;
    let active_col = parse_hex_color(&state.active_color, 1.0);
    let bg = c.glass_surface_high();
    let prim_cont = c.primary_container;
    let w = (state.text_input_value.chars().count() as f32 * 10.5 + 32.0).max(140.0);

    let input = text_input("Type text…", &state.text_input_value)
        .id(capture_inline_text_id())
        .size(16)
        .font(theme.font_sans_bold)
        .padding(Padding {
            top: 4.0,
            right: 8.0,
            bottom: 4.0,
            left: 8.0,
        })
        .width(Length::Fixed(w))
        .on_input(CaptureMessage::TextInputChanged)
        .on_submit(CaptureMessage::TextInputSubmitted)
        .style(move |_t, _st| text_input::Style {
            background: Background::Color(bg),
            border: Border {
                color: active_col,
                width: 1.5,
                radius: 8.0.into(),
            },
            icon: active_col,
            placeholder: with_alpha(active_col, 0.55),
            value: active_col,
            selection: prim_cont,
        });

    mouse_area(input)
        .on_press(CaptureMessage::Noop)
        .on_right_press(CaptureMessage::Noop)
        .into()
}

pub fn error_pill<'a>(msg: &'a str, theme: &ExpdTheme) -> Element<'a, CaptureMessage> {
    let c = &theme.colors;
    let bg = c.glass_surface_high();
    let border = with_alpha(c.error, 0.50);
    let btn_bg = c.surface_container_highest;
    let btn_fg = c.on_surface;

    container(
        row![
            text(msg)
                .size(12)
                .font(theme.font_sans_medium)
                .color(c.error),
            button(
                container(
                    text("Close")
                        .size(11)
                        .font(theme.font_sans_semibold)
                        .color(btn_fg),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            )
            .width(Length::Fixed(64.0))
            .height(Length::Fixed(30.0))
            .padding(0)
            .on_press(CaptureMessage::CloseRequested)
            .style(move |_t, _st| button::Style {
                background: Some(Background::Color(btn_bg)),
                text_color: btn_fg,
                border: Border {
                    radius: 15.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(54.0))
    .padding(Padding {
        top: 0.0,
        right: 16.0,
        bottom: 0.0,
        left: 16.0,
    })
    .center_y(Length::Fixed(54.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border,
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(Color::BLACK, 0.30),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        },
        ..Default::default()
    })
    .into()
}

pub fn hsl_to_rgb(h_deg: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let h = h_deg.rem_euclid(360.0) / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r1, g1, b1) = if h < 1.0 {
        (c, x, 0.0)
    } else if h < 2.0 {
        (x, c, 0.0)
    } else if h < 3.0 {
        (0.0, c, x)
    } else if h < 4.0 {
        (0.0, x, c)
    } else if h < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = l - c * 0.5;
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

pub fn hsl_to_hex(h_deg: f32, s: f32, l: f32) -> String {
    let (r, g, b) = hsl_to_rgb(h_deg, s, l);
    format!("#{r:02X}{g:02X}{b:02X}")
}
