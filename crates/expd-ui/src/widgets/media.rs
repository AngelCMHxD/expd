//! Android 17 Media Shade widgets:
//! - `SquigglySeekBar`: animated sine-wave active track + vertical pill thumb + click/drag seek
//! - `SparkleRipple`: multi-wave radial glow + 48 twinkling sparkle particles on Play/Pause

use iced::widget::canvas::{self, Canvas, Geometry, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};
use std::time::Instant;

// ───────────────────── Android 17 Squiggly Seek Bar ─────────────────────

const SEEK_DRAG_THROTTLE: std::time::Duration = std::time::Duration::from_millis(150);

#[derive(Debug, Default)]
pub struct SquigglySeekState {
    dragging: bool,
    drag_frac: f32,
    last_emitted_frac: Option<f32>,
    last_emit_at: Option<Instant>,
    dirty: bool,
}

pub struct SquigglySeekBar<'a, Message> {
    progress: f32,
    wave_amp: f32,
    wave_phase: f32,
    interactive: bool,
    active_color: Color,
    track_color: Color,
    on_seek: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<'a, Message: 'a> SquigglySeekBar<'a, Message> {
    pub fn new(
        progress: f32,
        wave_amp: f32,
        wave_phase: f32,
        interactive: bool,
        on_seek: impl Fn(f32) -> Message + 'a,
    ) -> Self {
        Self {
            progress: progress.clamp(0.0, 1.0),
            wave_amp: wave_amp.clamp(0.0, 1.0),
            wave_phase,
            interactive,
            active_color: Color::WHITE,
            track_color: Color::from_rgba(1.0, 1.0, 1.0, 0.34),
            on_seek: Box::new(on_seek),
        }
    }

    pub fn colors(mut self, active: Color, track: Color) -> Self {
        self.active_color = active;
        self.track_color = track;
        self
    }
}

impl<'a, Message: 'a> canvas::Program<Message> for SquigglySeekBar<'a, Message> {
    type State = SquigglySeekState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        if !self.interactive || bounds.width <= 1.0 {
            return None;
        }
        let frac_at = |x: f32| ((x - bounds.x) / bounds.width).clamp(0.0, 1.0);
        let now = Instant::now();
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let f = frac_at(bounds.x + pos.x);
                    state.dragging = true;
                    state.drag_frac = f;
                    state.last_emitted_frac = Some(f);
                    state.last_emit_at = Some(now);
                    state.dirty = false;
                    return Some(canvas::Action::publish((self.on_seek)(f)).and_capture());
                }
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let f = frac_at(position.x);
                state.drag_frac = f;
                let moved = state
                    .last_emitted_frac
                    .is_none_or(|prev| (f - prev).abs() >= 0.004);
                let due = state
                    .last_emit_at
                    .is_none_or(|t| now.saturating_duration_since(t) >= SEEK_DRAG_THROTTLE);
                if moved && due {
                    state.last_emitted_frac = Some(f);
                    state.last_emit_at = Some(now);
                    state.dirty = false;
                    return Some(canvas::Action::publish((self.on_seek)(f)).and_capture());
                }
                state.dirty = moved;
                return Some(canvas::Action::request_redraw().and_capture());
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.dragging =>
            {
                state.dragging = false;
                let f = state.drag_frac;
                let need_flush = state.dirty
                    || state
                        .last_emitted_frac
                        .is_none_or(|prev| (f - prev).abs() >= 0.002);
                state.dirty = false;
                if need_flush {
                    state.last_emitted_frac = Some(f);
                    state.last_emit_at = Some(now);
                    return Some(canvas::Action::publish((self.on_seek)(f)).and_capture());
                }
                return Some(canvas::Action::request_redraw().and_capture());
            }
            _ => {}
        }
        None
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if !self.interactive {
            return mouse::Interaction::default();
        }
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let cy = h * 0.5;
        let frac = if state.dragging {
            state.drag_frac
        } else {
            self.progress
        };

        let thumb_w = 4.0_f32;
        let thumb_h = 16.0_f32;
        let pad_x = thumb_w * 0.5 + 2.0;
        let usable_w = (w - pad_x * 2.0).max(1.0);
        let thumb_x = pad_x + usable_w * frac;
        let gap = 5.0_f32;

        // Active left squiggly sine-wave track
        let left_end = (thumb_x - thumb_w * 0.5 - gap).max(pad_x);
        if left_end > pad_x + 1.5 {
            let amp = 2.4 * self.wave_amp;
            let k = std::f32::consts::TAU / 24.0;
            let mut pb = canvas::path::Builder::new();
            let steps = ((left_end - pad_x) / 2.0).ceil().max(4.0) as usize;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let x = pad_x + (left_end - pad_x) * t;
                let edge_taper = ((x - pad_x) / 6.0).min((left_end - x) / 6.0).clamp(0.0, 1.0);
                let y = cy + (x * k - self.wave_phase).sin() * amp * edge_taper;
                if i == 0 {
                    pb.move_to(Point::new(x, y));
                } else {
                    pb.line_to(Point::new(x, y));
                }
            }
            frame.stroke(
                &pb.build(),
                Stroke {
                    style: canvas::Style::Solid(self.active_color),
                    width: 2.6,
                    line_cap: canvas::LineCap::Round,
                    line_join: canvas::LineJoin::Round,
                    ..Default::default()
                },
            );
        }

        // Inactive right track
        let right_start = thumb_x + thumb_w * 0.5 + gap;
        let right_end = w - pad_x;
        if right_end > right_start + 1.5 {
            let line = Path::line(Point::new(right_start, cy), Point::new(right_end, cy));
            frame.stroke(
                &line,
                Stroke {
                    style: canvas::Style::Solid(self.track_color),
                    width: 2.6,
                    line_cap: canvas::LineCap::Round,
                    ..Default::default()
                },
            );
        }

        // Detached vertical pill thumb
        let thumb = Path::rounded_rectangle(
            Point::new(thumb_x - thumb_w * 0.5, cy - thumb_h * 0.5),
            Size::new(thumb_w, thumb_h),
            2.0.into(),
        );
        frame.fill(&thumb, self.active_color);

        vec![frame.into_geometry()]
    }
}

pub fn squiggly_seek_bar<'a, Message: 'a>(
    progress: f32,
    wave_amp: f32,
    wave_phase: f32,
    interactive: bool,
    on_seek: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    Canvas::new(SquigglySeekBar::new(
        progress,
        wave_amp,
        wave_phase,
        interactive,
        on_seek,
    ))
    .width(Length::Fill)
    .height(Length::Fixed(24.0))
    .into()
}

// ───────────────────── Multi-Wave Sparkle Ripple Canvas ─────────────────────

#[derive(Debug, Clone, Copy)]
pub struct SparklePoint {
    pub angle: f32,
    pub dist_frac: f32,
    pub size: f32,
    pub phase: f32,
}

#[derive(Debug, Clone)]
pub struct SparkleWave {
    pub origin_frac: (f32, f32),
    pub started_at: Instant,
    pub sparkles: Vec<SparklePoint>,
}

impl SparkleWave {
    pub const DURATION_MS: f32 = 1450.0;

    pub fn spawn(origin_frac: (f32, f32), seed: u64) -> Self {
        let mut s = seed ^ 0x9E37_79B9_7F4A_7C15;
        let mut next_f = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 33) as f32) / (u32::MAX as f32 * 0.5)
        };
        let mut sparkles = Vec::with_capacity(48);
        for _ in 0..48 {
            sparkles.push(SparklePoint {
                angle: next_f() * std::f32::consts::TAU,
                dist_frac: 0.08 + next_f() * 0.92,
                size: 0.7 + next_f() * 0.9,
                phase: next_f() * std::f32::consts::TAU,
            });
        }
        Self {
            origin_frac,
            started_at: Instant::now(),
            sparkles,
        }
    }

    pub fn is_alive(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started_at).as_secs_f32() * 1000.0 < Self::DURATION_MS
    }
}

/// Evaluates the exact `v2.1.0` 5-stop radial wave gradient (`MediaShadeContent.qml`)
/// at normalized radial position `u = dist / r` (`0.0..=1.0`), returning premultiplied-ready
/// straight RGBA `(r, g, b, a)` in `0.0..=1.0`.
#[inline]
fn eval_wave_gradient(u: f32, lr: f32, lg: f32, lb: f32, alpha: f32) -> (f32, f32, f32, f32) {
    if u >= 1.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    // Stops:
    // 0.00 -> (lr, lg, lb, 0.12 * alpha)
    // 0.32 -> (lr, lg, lb, 0.24 * alpha)
    // 0.62 -> (lr, lg, lb, 0.34 * alpha)
    // 0.82 -> (1,  1,  1,  0.22 * alpha)
    // 1.00 -> (1,  1,  1,  0.00)
    let (r, g, b, a) = if u < 0.32 {
        let t = u / 0.32;
        (lr, lg, lb, (0.12 + 0.12 * t) * alpha)
    } else if u < 0.62 {
        let t = (u - 0.32) / 0.30;
        (lr, lg, lb, (0.24 + 0.10 * t) * alpha)
    } else if u < 0.82 {
        let t = (u - 0.62) / 0.20;
        (
            lr + (1.0 - lr) * t,
            lg + (1.0 - lg) * t,
            lb + (1.0 - lb) * t,
            (0.34 - 0.12 * t) * alpha,
        )
    } else {
        let t = (u - 0.82) / 0.18;
        (1.0, 1.0, 1.0, 0.22 * (1.0 - t) * alpha)
    };
    (r, g, b, a.clamp(0.0, 1.0))
}

/// Renders the smooth radial gradient glow of all active `SparkleWave`s into a tiny `160×80`
/// RGBA image that GPU-upscales smoothly and clips cleanly via `image(...).border_radius(28.0)`.
fn build_ripple_glow_handle(
    waves: &[SparkleWave],
    now: Instant,
    accent: Color,
) -> Option<iced::widget::image::Handle> {
    if waves.is_empty() {
        return None;
    }
    const GW: usize = 160;
    const GH: usize = 80;
    let wf = GW as f32;
    let hf = GH as f32;
    let max_r = wf.hypot(hf) * 1.22;

    let lr = (accent.r * 0.45 + 0.55).min(1.0);
    let lg = (accent.g * 0.45 + 0.55).min(1.0);
    let lb = (accent.b * 0.45 + 0.55).min(1.0);

    // Precompute active wave parameters
    let mut active: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(waves.len());
    for wave in waves {
        let elapsed_ms = now
            .saturating_duration_since(wave.started_at)
            .as_secs_f32()
            * 1000.0;
        let raw_p = (elapsed_ms / SparkleWave::DURATION_MS).clamp(0.0, 1.0);
        let p = 1.0 - (1.0 - raw_p) * (1.0 - raw_p);
        if p <= 0.0 || p >= 1.0 {
            continue;
        }
        let ox = wf * wave.origin_frac.0;
        let oy = hf * wave.origin_frac.1;
        let r = (max_r * p).max(10.0);
        let fade_in = (p / 0.14).min(1.0);
        let fade_out = (1.0 - p).powf(1.15);
        let alpha = fade_in * fade_out;
        if alpha > 0.004 {
            active.push((ox, oy, r, alpha));
        }
    }
    if active.is_empty() {
        return None;
    }

    let mut rgba = vec![0u8; GW * GH * 4];
    for y in 0..GH {
        let py = y as f32 + 0.5;
        for x in 0..GW {
            let px = x as f32 + 0.5;
            // Porter-Duff source-over composite across concurrent waves (in premultiplied float)
            let mut pr = 0.0_f32;
            let mut pg = 0.0_f32;
            let mut pb = 0.0_f32;
            let mut pa = 0.0_f32;

            for &(ox, oy, r, alpha) in &active {
                let d = (px - ox).hypot(py - oy);
                if d >= r {
                    continue;
                }
                let (sr, sg, sb, sa) = eval_wave_gradient(d / r, lr, lg, lb, alpha);
                if sa <= 0.001 {
                    continue;
                }
                let inv = 1.0 - sa;
                pr = sr * sa + pr * inv;
                pg = sg * sa + pg * inv;
                pb = sb * sa + pb * inv;
                pa = sa + pa * inv;
            }

            if pa > 0.001 {
                let idx = (y * GW + x) * 4;
                // Convert back to straight RGBA for `image::Handle::from_rgba`
                rgba[idx] = ((pr / pa).clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[idx + 1] = ((pg / pa).clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[idx + 2] = ((pb / pa).clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[idx + 3] = (pa.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }

    Some(iced::widget::image::Handle::from_rgba(GW as u32, GH as u32, rgba))
}

pub struct SparkleRipple<'a> {
    waves: &'a [SparkleWave],
    now: Instant,
    corner_radius: f32,
}

impl<'a, Message> canvas::Program<Message> for SparkleRipple<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        if self.waves.is_empty() {
            return Vec::new();
        }
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let max_r = w.hypot(h) * 1.22;
        let rad = self.corner_radius;

        let inside_rounded = |px: f32, py: f32, margin: f32| -> bool {
            if px < margin || py < margin || px > w - margin || py > h - margin {
                return false;
            }
            let r_in = (rad - margin).max(0.0);
            let cx = if px < rad {
                rad - px
            } else if px > w - rad {
                px - (w - rad)
            } else {
                0.0
            };
            let cy = if py < rad {
                rad - py
            } else if py > h - rad {
                py - (h - rad)
            } else {
                0.0
            };
            cx * cx + cy * cy <= r_in * r_in
        };

        for wave in self.waves {
            let elapsed_ms = self
                .now
                .saturating_duration_since(wave.started_at)
                .as_secs_f32()
                * 1000.0;
            let raw_p = (elapsed_ms / SparkleWave::DURATION_MS).clamp(0.0, 1.0);
            let p = 1.0 - (1.0 - raw_p) * (1.0 - raw_p);
            if p <= 0.0 || p >= 1.0 {
                continue;
            }

            let ox = w * wave.origin_frac.0;
            let oy = h * wave.origin_frac.1;
            let r = (max_r * p).max(24.0);
            let fade_in = (p / 0.14).min(1.0);
            let fade_out = (1.0 - p).powf(1.15);
            let alpha = fade_in * fade_out;

            // 48 crisp twinkling sparkle dots strictly inside the rounded card
            let band_half = (max_r * 0.34).max(55.0);
            let wave_center = r * 0.68;
            for sp in &wave.sparkles {
                let d = sp.dist_frac * max_r;
                let delta = (d - wave_center).abs();
                if delta > band_half {
                    continue;
                }
                let env = (1.0 - delta / band_half) * alpha;
                let twinkle = 0.5 + 0.5 * (p * 14.0 + sp.phase).sin();
                let a = (env * twinkle * 0.48).min(0.45);
                if a <= 0.015 {
                    continue;
                }
                let px = ox + sp.angle.cos() * d;
                let py = oy + sp.angle.sin() * d;
                if !inside_rounded(px, py, sp.size + 1.5) {
                    continue;
                }
                frame.fill(
                    &Path::circle(Point::new(px, py), sp.size),
                    Color::from_rgba(1.0, 1.0, 1.0, a),
                );
            }
        }

        vec![frame.into_geometry()]
    }
}

/// Renders the exact `v2.1.0` multi-wave `SparkleRipple` clipped strictly to `corner_radius`:
/// smooth GPU-rounded 5-stop radial wave glow + crisp vector twinkling sparkle dots.
pub fn sparkle_ripple<'a, Message: 'a>(
    waves: &'a [SparkleWave],
    now: Instant,
    accent: Color,
    corner_radius: f32,
) -> Element<'a, Message> {
    let dots: Element<'a, Message> = Canvas::new(SparkleRipple {
        waves,
        now,
        corner_radius,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into();

    if let Some(glow) = build_ripple_glow_handle(waves, now, accent) {
        iced::widget::stack![
            iced::widget::image(glow)
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(iced::ContentFit::Fill)
                .border_radius(corner_radius),
            dots,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        dots
    }
}
