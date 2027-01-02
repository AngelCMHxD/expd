//! Full-screen `CaptureOverlay` canvas (`AnnotationCanvas` + `TeardropLoupe` + selection box +
//! circular-cutout tool scrim + window snap guide) with exact `v2.1.0` geometry and rendering.

use super::{AnnotationTool, CaptureMode, CaptureOutputSlot, CaptureState};
use expd_core::capture_image::Annotation;
use expd_ui::theme::{ExpdTheme, with_alpha};
use iced::widget::canvas::{self, Canvas, Frame, LineCap, LineJoin, Path, Stroke, Text};
use iced::{Color, Element, Length, Point, Rectangle, Size, mouse};
use std::f32::consts::{FRAC_PI_2, PI, SQRT_2};

const RECORD_RED: Color = Color::from_rgb(1.0, 0x5C as f32 / 255.0, 0x5C as f32 / 255.0);

/// Parse `#RRGGBB` or `#RGB` hex into an `iced::Color`.
pub fn parse_hex_color(hex: &str, alpha: f32) -> Color {
    let (r, g, b) = expd_core::util::parse_hex_rgb(hex).unwrap_or((255, 77, 79));
    Color::from_rgba(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        alpha.clamp(0.0, 1.0),
    )
}

/// High-contrast ink color matching `v2.1.0` `contrastColor()` (`luma > 0.58 ? #111827 : #FFFFFF`).
pub fn contrast_color_for_hex(hex: &str) -> Color {
    let (r, g, b) = expd_core::util::parse_hex_rgb(hex).unwrap_or((255, 77, 79));
    let luma = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
    if luma > 0.58 {
        Color::from_rgb8(0x11, 0x18, 0x27)
    } else {
        Color::WHITE
    }
}

pub fn capture_canvas_view<'a, M: 'a>(
    state: &'a CaptureState,
    slot: &'a CaptureOutputSlot,
    theme: &'a ExpdTheme,
) -> Element<'a, M> {
    Canvas::new(CaptureOverlayCanvas { state, slot, theme })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

struct CaptureOverlayCanvas<'a> {
    state: &'a CaptureState,
    slot: &'a CaptureOutputSlot,
    theme: &'a ExpdTheme,
}

impl<'a, M> canvas::Program<M> for CaptureOverlayCanvas<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _iced_theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let s = self.state;
        let off_x = self.slot.virtual_x - s.virtual_x;
        let off_y = self.slot.virtual_y - s.virtual_y;
        let w = bounds.width;
        let h = bounds.height;

        // ── 1. Scrim (4-rect selection cutout OR circular tool-clear cutout) ──
        let scrim_a = s.scrim_alpha.clamp(0.0, 1.0);
        if scrim_a > 0.005 {
            let scrim_col = Color::from_rgba(0.0, 0.0, 0.0, scrim_a);
            if s.has_selection {
                let vx = s.vis_x.value() - off_x;
                let vy = s.vis_y.value() - off_y;
                let vw = s.vis_w.value().max(0.0);
                let vh = s.vis_h.value().max(0.0);
                let x1 = vx.clamp(0.0, w);
                let y1 = vy.clamp(0.0, h);
                let x2 = (vx + vw).clamp(0.0, w);
                let y2 = (vy + vh).clamp(0.0, h);
                if x2 > x1 && y2 > y1 {
                    if y1 > 0.0 {
                        frame.fill_rectangle(Point::ORIGIN, Size::new(w, y1), scrim_col);
                    }
                    if y2 < h {
                        frame.fill_rectangle(Point::new(0.0, y2), Size::new(w, h - y2), scrim_col);
                    }
                    if x1 > 0.0 {
                        frame.fill_rectangle(Point::new(0.0, y1), Size::new(x1, y2 - y1), scrim_col);
                    }
                    if x2 < w {
                        frame.fill_rectangle(Point::new(x2, y1), Size::new(w - x2, y2 - y1), scrim_col);
                    }
                } else {
                    frame.fill_rectangle(Point::ORIGIN, Size::new(w, h), scrim_col);
                }
            } else {
                // Circular reveal cutout when user picks an annotation tool before selecting
                let cp = s.tool_clear_progress.clamp(0.0, 1.0);
                if cp <= 0.005 {
                    frame.fill_rectangle(Point::ORIGIN, Size::new(w, h), scrim_col);
                } else if cp < 0.995 {
                    let max_r = (w * 0.5).hypot(h * 0.5) + 4.0;
                    let hole_r = cp * max_r;
                    let ring_r = hole_r + max_r * 0.5;
                    let circle = Path::circle(Point::new(w * 0.5, h * 0.5), ring_r);
                    frame.stroke(
                        &circle,
                        Stroke::default().with_color(scrim_col).with_width(max_r),
                    );
                }
            }
        }

        // ── 2. Window Snap Guide (rgba(primary, 0.08) fill, 2px rgba(primary, 0.75) border) ──
        if s.ready
            && s.mode != CaptureMode::ColorPicker
            && !s.has_selection
            && (s.mode == CaptureMode::Record || s.active_tool == AnnotationTool::Select)
            && let Some(hw) = s.hovered_window
        {
            let pad = s.snap_pad.max(0.0);
            let gx = hw.x - off_x - pad;
            let gy = hw.y - off_y - pad;
            let gw = hw.w + pad * 2.0;
            let gh = hw.h + pad * 2.0;
            if gx + gw > 0.0 && gy + gh > 0.0 && gx < w && gy < h {
                let path = Path::rounded_rectangle(
                    Point::new(gx, gy),
                    Size::new(gw.max(1.0), gh.max(1.0)),
                    6.0.into(),
                );
                let accent = if s.mode == CaptureMode::Record {
                    RECORD_RED
                } else {
                    self.theme.colors.primary
                };
                frame.fill(&path, with_alpha(accent, 0.08));
                frame.stroke(
                    &path,
                    Stroke::default()
                        .with_color(with_alpha(accent, 0.75))
                        .with_width(2.0),
                );
            }
        }

        // ── 3. Vector Annotations (virtual desktop space translated by -off_x, -off_y) ──
        if s.mode == CaptureMode::Screenshot {
            for ann in &s.annotations {
                draw_annotation(&mut frame, ann, -off_x, -off_y, self.theme);
            }
            if let Some(cur) = &s.current_stroke {
                draw_annotation(&mut frame, cur, -off_x, -off_y, self.theme);
            }
        }

        // ── 4. Selection Box + 4 Corner Handle Dots + Live W × H Pill ──
        if s.has_selection && s.sel_w >= 2.0 && s.sel_h >= 2.0 {
            let vx = s.vis_x.value() - off_x;
            let vy = s.vis_y.value() - off_y;
            let vw = s.vis_w.value().max(1.0);
            let vh = s.vis_h.value().max(1.0);
            if vx + vw > -12.0 && vy + vh > -12.0 && vx < w + 12.0 && vy < h + 12.0 {
                let accent = if s.mode == CaptureMode::Record {
                    RECORD_RED
                } else {
                    self.theme.colors.primary
                };
                let rect_path = Path::rectangle(Point::new(vx, vy), Size::new(vw, vh));
                frame.stroke(
                    &rect_path,
                    Stroke::default().with_color(accent).with_width(2.0),
                );

                // 4 corner handle dots (10x10, radius 5, white fill, 2px accent border)
                for &(cx, cy) in &[
                    (vx, vy),
                    (vx + vw, vy),
                    (vx, vy + vh),
                    (vx + vw, vy + vh),
                ] {
                    let dot = Path::circle(Point::new(cx, cy), 5.0);
                    frame.fill(&dot, Color::WHITE);
                    frame.stroke(&dot, Stroke::default().with_color(accent).with_width(2.0));
                }

                // Live W × H pill (height 22, radius 11)
                let dim_text = format!("{} × {}", s.sel_w.round() as i32, s.sel_h.round() as i32);
                let pill_w = (dim_text.chars().count() as f32 * 6.5 + 18.0).max(56.0);
                let pill_h = 22.0;
                let pill_x = if vy > 32.0 { vx } else { vx + 8.0 };
                let pill_y = if vy > 32.0 { vy - 28.0 } else { vy + 8.0 };
                let pill_x = pill_x.clamp(6.0, (w - pill_w - 6.0).max(6.0));
                let pill_y = pill_y.clamp(6.0, (h - pill_h - 6.0).max(6.0));
                let pill_path = Path::rounded_rectangle(
                    Point::new(pill_x, pill_y),
                    Size::new(pill_w, pill_h),
                    11.0.into(),
                );
                frame.fill(&pill_path, self.theme.colors.glass_surface_high());
                frame.stroke(
                    &pill_path,
                    Stroke::default()
                        .with_color(self.theme.colors.glass_border())
                        .with_width(1.0),
                );
                frame.fill_text(Text {
                    content: dim_text,
                    position: Point::new(pill_x + pill_w * 0.5, pill_y + pill_h * 0.5),
                    color: self.theme.colors.on_surface,
                    size: 10.0.into(),
                    font: iced::Font {
                        weight: iced::font::Weight::Semibold,
                        ..self.theme.font_mono
                    },
                    align_x: iced::alignment::Horizontal::Center.into(),
                    align_y: iced::alignment::Vertical::Center,
                    ..Text::default()
                });
            }
        }

        // ── 5. TeardropLoupe (ColorPicker mode OR Screenshot Eyedropper tool) ──
        let show_loupe = s.should_show_loupe_on(&self.slot.output_name);
        if show_loupe && s.loupe_opacity > 0.01 {
            draw_teardrop_loupe(&mut frame, s, w, h, self.theme);
        }

        vec![frame.into_geometry()]
    }
}

fn draw_annotation(
    frame: &mut Frame,
    ann: &Annotation,
    tx: f32,
    ty: f32,
    theme: &ExpdTheme,
) {
    match ann {
        Annotation::Pen {
            color,
            width,
            points,
        }
        | Annotation::Highlighter {
            color,
            width,
            points,
        } => {
            let is_hi = matches!(ann, Annotation::Highlighter { .. });
            let col = parse_hex_color(color, if is_hi { 0.42 } else { 1.0 });
            let w = width.max(1.0);
            if points.len() == 1 {
                let p = Path::circle(Point::new(points[0].0 + tx, points[0].1 + ty), w * 0.5);
                frame.fill(&p, col);
            } else if points.len() >= 2 {
                let path = Path::new(|b| {
                    b.move_to(Point::new(points[0].0 + tx, points[0].1 + ty));
                    for &(x, y) in &points[1..] {
                        b.line_to(Point::new(x + tx, y + ty));
                    }
                });
                frame.stroke(
                    &path,
                    Stroke::default()
                        .with_color(col)
                        .with_width(w)
                        .with_line_cap(LineCap::Round)
                        .with_line_join(LineJoin::Round),
                );
            }
        }
        Annotation::Line {
            color,
            width,
            x1,
            y1,
            x2,
            y2,
        } => {
            let col = parse_hex_color(color, 1.0);
            let path = Path::line(Point::new(x1 + tx, y1 + ty), Point::new(x2 + tx, y2 + ty));
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(col)
                    .with_width(width.max(1.0))
                    .with_line_cap(LineCap::Round),
            );
        }
        Annotation::Arrow {
            color,
            width,
            x1,
            y1,
            x2,
            y2,
        } => {
            let col = parse_hex_color(color, 1.0);
            let w = width.max(1.0);
            let ax1 = x1 + tx;
            let ay1 = y1 + ty;
            let ax2 = x2 + tx;
            let ay2 = y2 + ty;
            let angle = (ay2 - ay1).atan2(ax2 - ax1);
            let head_len = 14.0f32.max(w * 3.0);
            let spread = PI / 5.2;
            let path = Path::new(|b| {
                b.move_to(Point::new(ax1, ay1));
                b.line_to(Point::new(ax2, ay2));
                b.move_to(Point::new(ax2, ay2));
                b.line_to(Point::new(
                    ax2 - head_len * (angle - spread).cos(),
                    ay2 - head_len * (angle - spread).sin(),
                ));
                b.move_to(Point::new(ax2, ay2));
                b.line_to(Point::new(
                    ax2 - head_len * (angle + spread).cos(),
                    ay2 - head_len * (angle + spread).sin(),
                ));
            });
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(col)
                    .with_width(w)
                    .with_line_cap(LineCap::Round)
                    .with_line_join(LineJoin::Round),
            );
        }
        Annotation::Rect {
            color,
            width,
            x,
            y,
            w,
            h,
        } => {
            let col = parse_hex_color(color, 1.0);
            let rx = if *w >= 0.0 { *x } else { *x + *w } + tx;
            let ry = if *h >= 0.0 { *y } else { *y + *h } + ty;
            let path = Path::rectangle(
                Point::new(rx, ry),
                Size::new(w.abs().max(1.0), h.abs().max(1.0)),
            );
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(col)
                    .with_width(width.max(1.0))
                    .with_line_join(LineJoin::Round),
            );
        }
        Annotation::Ellipse {
            color,
            width,
            x,
            y,
            w,
            h,
        } => {
            let col = parse_hex_color(color, 1.0);
            let rx = if *w >= 0.0 { *x } else { *x + *w } + tx;
            let ry = if *h >= 0.0 { *y } else { *y + *h } + ty;
            let rw = w.abs().max(1.0);
            let rh = h.abs().max(1.0);
            let path = Path::new(|b| {
                b.ellipse(canvas::path::arc::Elliptical {
                    center: Point::new(rx + rw * 0.5, ry + rh * 0.5),
                    radii: iced::Vector::new(rw * 0.5, rh * 0.5),
                    rotation: iced::Radians(0.0),
                    start_angle: iced::Radians(0.0),
                    end_angle: iced::Radians(2.0 * PI),
                });
            });
            frame.stroke(
                &path,
                Stroke::default().with_color(col).with_width(width.max(1.0)),
            );
        }
        Annotation::Text {
            color,
            size,
            x,
            y,
            text,
        } => {
            let col = parse_hex_color(color, 1.0);
            frame.fill_text(Text {
                content: text.clone(),
                position: Point::new(x + tx, y + ty),
                color: col,
                size: size.max(10.0).into(),
                font: theme.font_sans_bold,
                align_x: iced::alignment::Horizontal::Left.into(),
                align_y: iced::alignment::Vertical::Top,
                ..Text::default()
            });
        }
        Annotation::Number {
            color,
            x,
            y,
            radius,
            value,
        } => {
            let rad = radius.max(8.0);
            let cx = x + tx;
            let cy = y + ty;
            let circle = Path::circle(Point::new(cx, cy), rad);
            frame.fill(&circle, parse_hex_color(color, 1.0));
            frame.fill_text(Text {
                content: value.to_string(),
                position: Point::new(cx, cy),
                color: contrast_color_for_hex(color),
                size: (rad * 1.15).max(10.0).into(),
                font: theme.font_sans_bold,
                align_x: iced::alignment::Horizontal::Center.into(),
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        }
    }
}

/// Exact `v2.1.0` `TeardropLoupe.qml` renderer:
/// `loupeSize=92`, `pinRadius=70`, `tipRadius=10`, `tipOffset=(R-r)*sqrt(2)`,
/// 6-way edge flip, 4 upright cardinal chevrons (`r=60.5`), white ring (`102px`),
/// 9×9 circular pixel lens with gridlines + center reticle, and floating value pill.
fn draw_teardrop_loupe(
    frame: &mut Frame,
    s: &CaptureState,
    view_w: f32,
    view_h: f32,
    theme: &ExpdTheme,
) {
    let op = s.loupe_opacity.clamp(0.0, 1.0);
    let r_pin: f32 = 70.0;
    let r_tip: f32 = 10.0;
    let tip_off: f32 = (r_pin - r_tip) * SQRT_2; // ~84.853
    let cursor_gap: f32 = 24.0;
    let tip_dist: f32 = tip_off + r_tip + cursor_gap; // ~118.853
    let loupe_size: f32 = 92.0;
    let pill_gap: f32 = 6.0;
    let pill_h: f32 = 36.0;

    let angle = s.loupe_tip_angle;
    let cx = (s.pointer_x - tip_dist * angle.cos()).clamp(r_pin + 8.0, (view_w - r_pin - 8.0).max(r_pin + 8.0));
    let cy = (s.pointer_y - tip_dist * angle.sin()).clamp(r_pin + 8.0, (view_h - r_pin - 8.0).max(r_pin + 8.0));

    let body_color = if theme.colors.dark_mode {
        theme.colors.surface_container
    } else {
        Color::from_rgb8(0x2A, 0x24, 0x22)
    };
    let body_fg = if theme.colors.dark_mode {
        theme.colors.on_surface
    } else {
        Color::from_rgb8(0xF5, 0xF2, 0xF0)
    };

    // 1. Teardrop silhouette (shadow + body + subtle 1px border)
    let theta = ((r_pin - r_tip) / tip_off).clamp(-1.0, 1.0).acos(); // 45 deg
    let rot = angle - FRAC_PI_2;
    let build_teardrop = |ox: f32, oy: f32, expand: f32| {
        let rr = r_pin + expand;
        let rt = r_tip + expand * 0.5;
        let to_world = |lx: f32, ly: f32| {
            let rx = lx * rot.cos() - ly * rot.sin();
            let ry = lx * rot.sin() + ly * rot.cos();
            Point::new(ox + rx, oy + ry)
        };
        Path::new(|b| {
            // Sample smooth main arc from (pi/2 + theta) around to (pi/2 + 2*pi - theta)
            let a_start = FRAC_PI_2 + theta;
            let a_end = FRAC_PI_2 + 2.0 * PI - theta;
            let steps = 48usize;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = a_start + (a_end - a_start) * t;
                let pt = to_world(rr * a.cos(), rr * a.sin());
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
            // Tip arc centered at (0, tip_off) from (pi/2 - theta) to (pi/2 + theta)
            let t_start = FRAC_PI_2 - theta;
            let t_end = FRAC_PI_2 + theta;
            let tip_steps = 16usize;
            for i in 0..=tip_steps {
                let t = i as f32 / tip_steps as f32;
                let a = t_start + (t_end - t_start) * t;
                let pt = to_world(rt * a.cos(), tip_off + rt * a.sin());
                b.line_to(pt);
            }
            b.close();
        })
    };

    // Soft layered drop shadow under teardrop
    for &(dy, expand, a) in &[(4.0, 5.0, 0.12), (2.5, 2.5, 0.18), (1.5, 1.0, 0.22)] {
        let sh = build_teardrop(cx, cy + dy, expand);
        frame.fill(&sh, Color::from_rgba(0.0, 0.0, 0.0, a * op));
    }
    let body_path = build_teardrop(cx, cy, 0.0);
    frame.fill(&body_path, with_alpha(body_color, body_color.a * op));
    frame.stroke(
        &body_path,
        Stroke::default()
            .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.08 * op))
            .with_width(1.0),
    );

    // 2. Four upright cardinal chevrons at radius 60.5
    let chev_r = 60.5;
    let sz = 4.2;
    let chev_col = with_alpha(body_fg, body_fg.a * op);
    let chev_stroke = Stroke::default()
        .with_color(chev_col)
        .with_width(2.0)
        .with_line_cap(LineCap::Round)
        .with_line_join(LineJoin::Round);
    for &(dx, dy, ang) in &[
        (0.0, -chev_r, 0.0f32),
        (chev_r, 0.0, FRAC_PI_2),
        (0.0, chev_r, PI),
        (-chev_r, 0.0, -FRAC_PI_2),
    ] {
        let rot_pt = |px: f32, py: f32| {
            let rx = px * ang.cos() - py * ang.sin();
            let ry = px * ang.sin() + py * ang.cos();
            Point::new(cx + dx + rx, cy + dy + ry)
        };
        let p = Path::new(|b| {
            b.move_to(rot_pt(-sz, sz * 0.55));
            b.line_to(rot_pt(0.0, -sz * 0.55));
            b.line_to(rot_pt(sz, sz * 0.55));
        });
        frame.stroke(&p, chev_stroke);
    }

    // 3. White ring (102px diameter) + 9x9 circular pixel lens (92px diameter)
    let ring_r = (loupe_size + 10.0) * 0.5;
    let lens_r = loupe_size * 0.5;
    frame.fill(
        &Path::circle(Point::new(cx, cy), ring_r),
        Color::from_rgba(1.0, 1.0, 1.0, op),
    );

    let lens_left = cx - lens_r;
    let lens_top = cy - lens_r;
    if let Some(sample) = &s.sample {
        let n = sample.grid_size.max(1);
        let step = loupe_size / n as f32;
        for row in 0..n {
            for col in 0..n {
                let px = lens_left + col as f32 * step;
                let py = lens_top + row as f32 * step;
                let cell_cx = px + step * 0.5;
                let cell_cy = py + step * 0.5;
                // Clip each cell tightly to the circular lens radius
                let dist = (cell_cx - cx).hypot(cell_cy - cy);
                if dist - step * 0.72 > lens_r {
                    continue;
                }
                let hex = sample
                    .grid_hex
                    .get(row * n + col)
                    .map(String::as_str)
                    .unwrap_or("#000000");
                let cell_col = parse_hex_color(hex, op);
                if dist + step * 0.72 <= lens_r {
                    frame.fill_rectangle(
                        Point::new(px, py),
                        Size::new(step + 0.5, step + 0.5),
                        cell_col,
                    );
                } else {
                    // Clip boundary cell precisely against lens circle via polygon clip
                    let clipped = clip_rect_to_circle(px, py, step + 0.5, step + 0.5, cx, cy, lens_r);
                    if let Some(p) = clipped {
                        frame.fill(&p, cell_col);
                    }
                }
            }
        }

        // Subtle pixel gridlines clipped inside the circular lens
        let grid_col = Color::from_rgba(1.0, 1.0, 1.0, 0.28 * op);
        for i in 1..n {
            let off = i as f32 * step - lens_r;
            if off.abs() < lens_r {
                let half_chord = (lens_r * lens_r - off * off).max(0.0).sqrt();
                let gx = cx + off;
                frame.stroke(
                    &Path::line(Point::new(gx, cy - half_chord), Point::new(gx, cy + half_chord)),
                    Stroke::default().with_color(grid_col).with_width(1.0),
                );
                let gy = cy + off;
                frame.stroke(
                    &Path::line(Point::new(cx - half_chord, gy), Point::new(cx + half_chord, gy)),
                    Stroke::default().with_color(grid_col).with_width(1.0),
                );
            }
        }

        // Crisp circular white inner border clean-up around the lens perimeter
        frame.stroke(
            &Path::circle(Point::new(cx, cy), lens_r + 1.0),
            Stroke::default()
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, op))
                .with_width(2.5),
        );

        // Center pixel reticle (rounded rect inset 1px, radius 2.5, 2.5px white stroke)
        let mid = n / 2;
        let rx = lens_left + mid as f32 * step + 1.0;
        let ry = lens_top + mid as f32 * step + 1.0;
        let rw = (step - 2.0).max(2.0);
        let reticle = Path::rounded_rectangle(
            Point::new(rx, ry),
            Size::new(rw, rw),
            2.5.into(),
        );
        frame.stroke(
            &reticle,
            Stroke::default()
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, op))
                .with_width(2.5),
        );
    }

    // 4. Floating color value pill above/below loupe
    let display_text = s.loupe_display_text();
    let pill_w = (display_text.chars().count() as f32 * 8.8 + 30.0).max(106.0);
    let pill_x = (cx - pill_w * 0.5).clamp(4.0, (view_w - pill_w - 4.0).max(4.0));
    let pill_center_y = cy + s.loupe_pill_side * (r_pin + pill_gap + pill_h * 0.5);
    let pill_y = (pill_center_y - pill_h * 0.5).clamp(4.0, (view_h - pill_h - 4.0).max(4.0));

    let sh_path = Path::rounded_rectangle(
        Point::new(pill_x - 1.0, pill_y + 3.0),
        Size::new(pill_w + 2.0, pill_h + 2.0),
        19.0.into(),
    );
    frame.fill(&sh_path, Color::from_rgba(0.0, 0.0, 0.0, 0.28 * op));

    let pill_path = Path::rounded_rectangle(
        Point::new(pill_x, pill_y),
        Size::new(pill_w, pill_h),
        18.0.into(),
    );
    frame.fill(&pill_path, with_alpha(body_color, body_color.a * op));
    frame.stroke(
        &pill_path,
        Stroke::default()
            .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.08 * op))
            .with_width(1.0),
    );
    frame.fill_text(Text {
        content: display_text,
        position: Point::new(pill_x + pill_w * 0.5, pill_y + pill_h * 0.5),
        color: with_alpha(body_fg, body_fg.a * op),
        size: 14.0.into(),
        font: iced::Font {
            weight: iced::font::Weight::Medium,
            ..theme.font_mono
        },
        align_x: iced::alignment::Horizontal::Center.into(),
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

fn clip_rect_to_circle(
    rx: f32,
    ry: f32,
    rw: f32,
    rh: f32,
    cx: f32,
    cy: f32,
    radius: f32,
) -> Option<Path> {
    // Subdivide the cell into a 3x3 micro-grid and emit only sub-cells whose center lies inside the lens
    let sub = 3;
    let sw = rw / sub as f32;
    let sh = rh / sub as f32;
    let mut any = false;
    let path = Path::new(|b| {
        for sy in 0..sub {
            for sx in 0..sub {
                let px = rx + sx as f32 * sw;
                let py = ry + sy as f32 * sh;
                if (px + sw * 0.5 - cx).hypot(py + sh * 0.5 - cy) <= radius {
                    b.rectangle(Point::new(px, py), Size::new(sw + 0.3, sh + 0.3));
                    any = true;
                }
            }
        }
    });
    any.then_some(path)
}
