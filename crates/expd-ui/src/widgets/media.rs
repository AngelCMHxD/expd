//! Android 17 Media Shade widgets:
//! - `SquigglySeekBar`: animated sine-wave active track + vertical pill thumb + click/drag seek
//! - `SparkleRipple`: multi-wave radial glow + 48 twinkling sparkle particles on Play/Pause

use iced::widget::canvas::{self, Canvas, Geometry, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};
use std::time::Instant;

// ───────────────────── Android 17 Squiggly Seek Bar ─────────────────────

#[derive(Debug, Default)]
pub struct SquigglySeekState {
    dragging: bool,
    drag_frac: f32,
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
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let f = frac_at(bounds.x + pos.x);
                    state.dragging = true;
                    state.drag_frac = f;
                    return Some(canvas::Action::publish((self.on_seek)(f)).and_capture());
                }
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let f = frac_at(position.x);
                state.drag_frac = f;
                return Some(canvas::Action::publish((self.on_seek)(f)).and_capture());
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.dragging =>
            {
                state.dragging = false;
                return Some(canvas::Action::publish((self.on_seek)(state.drag_frac)).and_capture());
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

pub struct SparkleRipple<'a> {
    waves: &'a [SparkleWave],
    now: Instant,
    accent: Color,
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

        let lr = (self.accent.r * 0.45 + 0.55).min(1.0);
        let lg = (self.accent.g * 0.45 + 0.55).min(1.0);
        let lb = (self.accent.b * 0.45 + 0.55).min(1.0);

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

            // Soft layered radial glow rings
            for &(frac, a_mul, is_white) in &[
                (1.00_f32, 0.14_f32, true),
                (0.80_f32, 0.24_f32, false),
                (0.55_f32, 0.20_f32, false),
                (0.30_f32, 0.10_f32, false),
            ] {
                let col = if is_white {
                    Color::from_rgba(1.0, 1.0, 1.0, a_mul * alpha)
                } else {
                    Color::from_rgba(lr, lg, lb, a_mul * alpha)
                };
                frame.fill(&Path::circle(Point::new(ox, oy), r * frac), col);
            }

            // 48 twinkling sparkle dots along the wave front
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
                frame.fill(
                    &Path::circle(Point::new(px, py), sp.size),
                    Color::from_rgba(1.0, 1.0, 1.0, a),
                );
            }
        }

        vec![frame.into_geometry()]
    }
}

pub fn sparkle_ripple<'a, Message: 'a>(
    waves: &'a [SparkleWave],
    now: Instant,
    accent: Color,
) -> Element<'a, Message> {
    Canvas::new(SparkleRipple { waves, now, accent })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
