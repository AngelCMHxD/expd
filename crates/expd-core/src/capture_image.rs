//! Pure-Rust in-memory multi-monitor freeze-frame compositor, pixel loupe sampler,
//! and lossless `tiny-skia` annotation baker (ported from `host/ShellBridge.cpp`).

use serde::{Deserialize, Serialize};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapMut, Stroke, Transform,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RectI32 {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RectI32 {
    pub fn union(self, other: Self) -> Self {
        if self.width <= 0 || self.height <= 0 {
            return other;
        }
        if other.width <= 0 || other.height <= 0 {
            return self;
        }
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = (self.x + self.width).max(other.x + other.width);
        let y1 = (self.y + self.height).max(other.y + other.height);
        Self {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        }
    }
}

/// Straight-alpha RGBA8888 freeze-frame buffer in virtual desktop coordinates.
#[derive(Debug, Clone)]
pub struct FrozenFrame {
    pub bounds: RectI32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// One captured monitor's RGBA frame + its logical/virtual desktop placement.
pub struct OutputCaptureInput<'a> {
    pub placement: RectI32,
    pub src_width: u32,
    pub src_height: u32,
    pub rgba: &'a [u8],
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PixelSample {
    pub x: i32,
    pub y: i32,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub hex: String,
    pub rgb_str: String,
    pub hsl_str: String,
    pub hsv_str: String,
    pub grid_size: usize,
    /// `(2r+1)^2` hex colors for the TeardropLoupe magnified pixel grid.
    pub grid_hex: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "lowercase")]
pub enum Annotation {
    Pen {
        color: String,
        width: f32,
        points: Vec<(f32, f32)>,
    },
    Highlighter {
        color: String,
        width: f32,
        points: Vec<(f32, f32)>,
    },
    Line {
        color: String,
        width: f32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Arrow {
        color: String,
        width: f32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Rect {
        color: String,
        width: f32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Ellipse {
        color: String,
        width: f32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Number {
        color: String,
        x: f32,
        y: f32,
        radius: f32,
        value: u32,
    },
}

impl FrozenFrame {
    /// Composite one or more captured monitor RGBA buffers into a single in-memory
    /// virtual-desktop `FrozenFrame` (eliminating `/tmp/*.png` write/read round-trips).
    pub fn composite(inputs: &[OutputCaptureInput<'_>]) -> Option<Self> {
        let mut bounds = RectI32::default();
        for inp in inputs {
            bounds = bounds.union(inp.placement);
        }
        if bounds.width <= 0 || bounds.height <= 0 {
            return None;
        }
        let w = bounds.width as u32;
        let h = bounds.height as u32;
        let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
        // Opaque black background
        for px in out.chunks_exact_mut(4) {
            px[3] = 255;
        }

        for inp in inputs {
            if inp.src_width == 0 || inp.src_height == 0 || inp.placement.width <= 0 || inp.placement.height <= 0 {
                continue;
            }
            let dst_x0 = (inp.placement.x - bounds.x).max(0) as u32;
            let dst_y0 = (inp.placement.y - bounds.y).max(0) as u32;
            let dst_w = inp.placement.width as u32;
            let dst_h = inp.placement.height as u32;

            for dy in 0..dst_h {
                let py = dst_y0 + dy;
                if py >= h {
                    break;
                }
                let sy = ((dy as u64 * inp.src_height as u64) / dst_h.max(1) as u64)
                    .min(inp.src_height as u64 - 1) as usize;
                for dx in 0..dst_w {
                    let px = dst_x0 + dx;
                    if px >= w {
                        break;
                    }
                    let sx = ((dx as u64 * inp.src_width as u64) / dst_w.max(1) as u64)
                        .min(inp.src_width as u64 - 1) as usize;
                    let si = (sy * inp.src_width as usize + sx) * 4;
                    let di = (py as usize * w as usize + px as usize) * 4;
                    if si + 4 <= inp.rgba.len() && di + 4 <= out.len() {
                        out[di..di + 4].copy_from_slice(&inp.rgba[si..si + 4]);
                    }
                }
            }
        }

        Some(Self {
            bounds,
            width: w,
            height: h,
            rgba: out,
        })
    }

    pub fn pixel_at(&self, vx: i32, vy: i32) -> (u8, u8, u8) {
        if self.width == 0 || self.height == 0 {
            return (0, 0, 0);
        }
        let lx = (vx - self.bounds.x).clamp(0, self.width as i32 - 1) as usize;
        let ly = (vy - self.bounds.y).clamp(0, self.height as i32 - 1) as usize;
        let i = (ly * self.width as usize + lx) * 4;
        if i + 3 <= self.rgba.len() {
            (self.rgba[i], self.rgba[i + 1], self.rgba[i + 2])
        } else {
            (0, 0, 0)
        }
    }

    /// Sample center pixel color + `(2*radius + 1)^2` loupe grid around virtual `(vx, vy)`.
    pub fn sample_pixel_info(&self, vx: i32, vy: i32, radius: i32) -> PixelSample {
        let r_clamped = radius.clamp(1, 12);
        let grid_size = (2 * r_clamped + 1) as usize;
        let mut grid_hex = Vec::with_capacity(grid_size * grid_size);
        for dy in -r_clamped..=r_clamped {
            for dx in -r_clamped..=r_clamped {
                let (pr, pg, pb) = self.pixel_at(vx + dx, vy + dy);
                grid_hex.push(format!("#{pr:02X}{pg:02X}{pb:02X}"));
            }
        }
        let (r, g, b) = self.pixel_at(vx, vy);
        let (h_deg, s_hsl, l_hsl) = rgb_to_hsl(r, g, b);
        let (_, s_hsv, v_hsv) = rgb_to_hsv(r, g, b);
        PixelSample {
            x: vx,
            y: vy,
            r,
            g,
            b,
            hex: format!("#{r:02X}{g:02X}{b:02X}"),
            rgb_str: format!("rgb({r}, {g}, {b})"),
            hsl_str: format!("hsl({h_deg}, {s_hsl}%, {l_hsl}%)"),
            hsv_str: format!("hsv({h_deg}, {s_hsv}%, {v_hsv}%)"),
            grid_size,
            grid_hex,
        }
    }

    /// Crop to `crop` (in virtual coordinates) and bake all vector annotations losslessly
    /// with `tiny-skia`, returning straight-alpha RGBA8888 pixels of the cropped region.
    pub fn crop_and_bake(&self, crop: RectI32, annotations: &[Annotation]) -> Option<(u32, u32, Vec<u8>)> {
        let x0 = (crop.x - self.bounds.x).clamp(0, self.width as i32) as u32;
        let y0 = (crop.y - self.bounds.y).clamp(0, self.height as i32) as u32;
        let x1 = (crop.x + crop.width - self.bounds.x).clamp(0, self.width as i32) as u32;
        let y1 = (crop.y + crop.height - self.bounds.y).clamp(0, self.height as i32) as u32;
        let cw = x1.saturating_sub(x0);
        let ch = y1.saturating_sub(y0);
        if cw == 0 || ch == 0 {
            return None;
        }

        // tiny-skia expects premultiplied RGBA8888.
        let mut premul = vec![0u8; (cw as usize) * (ch as usize) * 4];
        for row in 0..ch {
            let src_off = ((y0 + row) as usize * self.width as usize + x0 as usize) * 4;
            let dst_off = (row as usize * cw as usize) * 4;
            for col in 0..cw as usize {
                let s = src_off + col * 4;
                let d = dst_off + col * 4;
                let a = self.rgba[s + 3] as u16;
                premul[d] = ((self.rgba[s] as u16 * a + 127) / 255) as u8;
                premul[d + 1] = ((self.rgba[s + 1] as u16 * a + 127) / 255) as u8;
                premul[d + 2] = ((self.rgba[s + 2] as u16 * a + 127) / 255) as u8;
                premul[d + 3] = a as u8;
            }
        }

        if !annotations.is_empty() {
            if let Some(mut pixmap) = PixmapMut::from_bytes(&mut premul, cw, ch) {
                let tx = -(crop.x as f32);
                let ty = -(crop.y as f32);
                paint_annotations(&mut pixmap, annotations, tx, ty);
            }
        }

        // Convert premultiplied back to straight RGBA8888 for PNG encoding.
        let mut straight = vec![0u8; premul.len()];
        for (s, d) in premul.chunks_exact(4).zip(straight.chunks_exact_mut(4)) {
            let a = s[3];
            if a == 255 {
                d.copy_from_slice(s);
            } else if a == 0 {
                d.fill(0);
            } else {
                let af = a as f32 / 255.0;
                d[0] = (s[0] as f32 / af).round().clamp(0.0, 255.0) as u8;
                d[1] = (s[1] as f32 / af).round().clamp(0.0, 255.0) as u8;
                d[2] = (s[2] as f32 / af).round().clamp(0.0, 255.0) as u8;
                d[3] = a;
            }
        }
        Some((cw, ch, straight))
    }

    pub fn save_png_cropped(
        &self,
        crop: RectI32,
        annotations: &[Annotation],
        out_path: &std::path::Path,
    ) -> anyhow::Result<()> {
        let (w, h, rgba) = self
            .crop_and_bake(crop, annotations)
            .ok_or_else(|| anyhow::anyhow!("empty crop region"))?;
        let mut pixmap = Pixmap::new(w, h).ok_or_else(|| anyhow::anyhow!("pixmap alloc failed"))?;
        for (src, dst) in rgba.chunks_exact(4).zip(pixmap.data_mut().chunks_exact_mut(4)) {
            let a = src[3] as u16;
            dst[0] = ((src[0] as u16 * a + 127) / 255) as u8;
            dst[1] = ((src[1] as u16 * a + 127) / 255) as u8;
            dst[2] = ((src[2] as u16 * a + 127) / 255) as u8;
            dst[3] = src[3];
        }
        let png_bytes = pixmap.encode_png()?;
        crate::util::write_atomic(out_path, &png_bytes)?;
        Ok(())
    }
}

fn parse_skia_color(hex: &str, alpha: f32) -> Color {
    let (r, g, b) = crate::util::parse_hex_rgb(hex).unwrap_or((255, 77, 79));
    Color::from_rgba(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        alpha.clamp(0.0, 1.0),
    )
    .unwrap_or(Color::from_rgba8(255, 77, 79, 255))
}

fn paint_annotations(pixmap: &mut PixmapMut<'_>, annotations: &[Annotation], tx: f32, ty: f32) {
    let transform = Transform::from_translate(tx, ty);
    for ann in annotations {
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
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(parse_skia_color(color, if is_hi { 0.42 } else { 1.0 }));
                let w = width.max(1.0);
                if points.len() == 1 {
                    if let Some(p) = PathBuilder::from_circle(points[0].0, points[0].1, w * 0.5) {
                        pixmap.fill_path(&p, &paint, FillRule::Winding, transform, None);
                    }
                } else if points.len() >= 2 {
                    let mut pb = PathBuilder::new();
                    pb.move_to(points[0].0, points[0].1);
                    for &(x, y) in &points[1..] {
                        pb.line_to(x, y);
                    }
                    if let Some(path) = pb.finish() {
                        let stroke = Stroke {
                            width: w,
                            line_cap: LineCap::Round,
                            line_join: LineJoin::Round,
                            ..Stroke::default()
                        };
                        pixmap.stroke_path(&path, &paint, &stroke, transform, None);
                    }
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
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(parse_skia_color(color, 1.0));
                let mut pb = PathBuilder::new();
                pb.move_to(*x1, *y1);
                pb.line_to(*x2, *y2);
                if let Some(path) = pb.finish() {
                    let stroke = Stroke {
                        width: width.max(1.0),
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    };
                    pixmap.stroke_path(&path, &paint, &stroke, transform, None);
                }
            }
            Annotation::Arrow {
                color,
                width,
                x1,
                y1,
                x2,
                y2,
            } => {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(parse_skia_color(color, 1.0));
                let w = width.max(1.0);
                let angle = (y2 - y1).atan2(x2 - x1);
                let head_len = (14.0f32).max(w * 3.0);
                let spread = 0.52f32;
                let mut pb = PathBuilder::new();
                pb.move_to(*x1, *y1);
                pb.line_to(*x2, *y2);
                pb.move_to(*x2, *y2);
                pb.line_to(
                    x2 - head_len * (angle - spread).cos(),
                    y2 - head_len * (angle - spread).sin(),
                );
                pb.move_to(*x2, *y2);
                pb.line_to(
                    x2 - head_len * (angle + spread).cos(),
                    y2 - head_len * (angle + spread).sin(),
                );
                if let Some(path) = pb.finish() {
                    let stroke = Stroke {
                        width: w,
                        line_cap: LineCap::Round,
                        line_join: LineJoin::Round,
                        ..Stroke::default()
                    };
                    pixmap.stroke_path(&path, &paint, &stroke, transform, None);
                }
            }
            Annotation::Rect {
                color,
                width,
                x,
                y,
                w,
                h,
            } => {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(parse_skia_color(color, 1.0));
                if let Some(rect) = tiny_skia::Rect::from_xywh(*x, *y, w.abs().max(1.0), h.abs().max(1.0)) {
                    let path = PathBuilder::from_rect(rect);
                    let stroke = Stroke {
                        width: width.max(1.0),
                        line_join: LineJoin::Round,
                        ..Stroke::default()
                    };
                    pixmap.stroke_path(&path, &paint, &stroke, transform, None);
                }
            }
            Annotation::Ellipse {
                color,
                width,
                x,
                y,
                w,
                h,
            } => {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(parse_skia_color(color, 1.0));
                if let Some(rect) = tiny_skia::Rect::from_xywh(*x, *y, w.abs().max(1.0), h.abs().max(1.0)) {
                    if let Some(path) = PathBuilder::from_oval(rect) {
                        let stroke = Stroke {
                            width: width.max(1.0),
                            ..Stroke::default()
                        };
                        pixmap.stroke_path(&path, &paint, &stroke, transform, None);
                    }
                }
            }
            Annotation::Number {
                color,
                x,
                y,
                radius,
                ..
            } => {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(parse_skia_color(color, 1.0));
                if let Some(circle) = PathBuilder::from_circle(*x, *y, radius.max(8.0)) {
                    pixmap.fill_path(&circle, &paint, FillRule::Winding, transform, None);
                }
            }
        }
    }
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    let l = (max + min) * 0.5;
    let (h, s) = if d.abs() < 1e-9 {
        (0.0, 0.0)
    } else {
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let mut h = if (max - rf).abs() < 1e-9 {
            (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
        } else if (max - gf).abs() < 1e-9 {
            (bf - rf) / d + 2.0
        } else {
            (rf - gf) / d + 4.0
        };
        h *= 60.0;
        (h, s)
    };
    (
        (h.round() as i32).rem_euclid(360) as u16,
        (s * 100.0).round() as u8,
        (l * 100.0).round() as u8,
    )
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    let s = if max.abs() < 1e-9 { 0.0 } else { d / max };
    let (h, _, _) = rgb_to_hsl(r, g, b);
    (h, (s * 100.0).round() as u8, (max * 100.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composite_sample_and_bake_annotations() {
        let left = vec![255, 0, 0, 255].repeat(4 * 4);
        let right = vec![0, 0, 255, 255].repeat(4 * 4);
        let frame = FrozenFrame::composite(&[
            OutputCaptureInput {
                placement: RectI32 { x: 0, y: 0, width: 4, height: 4 },
                src_width: 4,
                src_height: 4,
                rgba: &left,
            },
            OutputCaptureInput {
                placement: RectI32 { x: 4, y: 0, width: 4, height: 4 },
                src_width: 4,
                src_height: 4,
                rgba: &right,
            },
        ])
        .unwrap();
        assert_eq!(frame.width, 8);
        assert_eq!(frame.sample_pixel_info(1, 1, 1).hex, "#FF0000");
        assert_eq!(frame.sample_pixel_info(6, 1, 1).hex, "#0000FF");

        let (cw, ch, out) = frame
            .crop_and_bake(
                RectI32 { x: 0, y: 0, width: 8, height: 4 },
                &[Annotation::Line {
                    color: "#00FF00".into(),
                    width: 2.0,
                    x1: 0.0,
                    y1: 2.0,
                    x2: 8.0,
                    y2: 2.0,
                }],
            )
            .unwrap();
        assert_eq!((cw, ch), (8, 4));
        // Center pixel on the drawn green line should now have high green channel
        let mid = (2 * 8 + 4) * 4;
        assert!(out[mid + 1] > 180);
    }
}
