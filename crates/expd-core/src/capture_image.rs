//! Pure-Rust in-memory multi-monitor freeze-frame compositor, pixel loupe sampler,
//! and lossless `tiny-skia` annotation baker (ported from `host/ShellBridge.cpp`).

use cosmic_text::{Attrs, Buffer as TextBuffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};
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
    Text {
        color: String,
        size: f32,
        x: f32,
        y: f32,
        text: String,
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

    /// Sample center pixel + loupe grid mapping from logical virtual space `(view_w, view_h)`
    /// into the native-resolution `FrozenFrame`.
    pub fn sample_pixel_info_scaled(
        &self,
        vx: f32,
        vy: f32,
        view_w: f32,
        view_h: f32,
        radius: i32,
    ) -> PixelSample {
        let sx = if view_w > 0.5 {
            self.width as f32 / view_w
        } else {
            1.0
        };
        let sy = if view_h > 0.5 {
            self.height as f32 / view_h
        } else {
            1.0
        };
        let px = self.bounds.x + (vx * sx).round() as i32;
        let py = self.bounds.y + (vy * sy).round() as i32;
        self.sample_pixel_info(px, py, radius)
    }

    /// Crop to `crop` (in virtual coordinates) and bake all vector annotations losslessly
    /// with `tiny-skia`, returning straight-alpha RGBA8888 pixels of the cropped region.
    pub fn crop_and_bake(
        &self,
        crop: RectI32,
        annotations: &[Annotation],
    ) -> Option<(u32, u32, Vec<u8>)> {
        let rel = RectI32 {
            x: crop.x - self.bounds.x,
            y: crop.y - self.bounds.y,
            width: crop.width,
            height: crop.height,
        };
        self.crop_and_bake_scaled(rel, self.width as f32, self.height as f32, annotations)
    }

    /// HiDPI-aware crop & bake matching `v2.1.0` `ShellBridge::saveCapturedRegion`:
    /// maps logical virtual coordinates `(0..view_w, 0..view_h)` to native composite pixels.
    pub fn crop_and_bake_scaled(
        &self,
        crop: RectI32,
        view_w: f32,
        view_h: f32,
        annotations: &[Annotation],
    ) -> Option<(u32, u32, Vec<u8>)> {
        let sx = if view_w > 0.5 {
            self.width as f32 / view_w
        } else {
            1.0
        };
        let sy = if view_h > 0.5 {
            self.height as f32 / view_h
        } else {
            1.0
        };
        let x0 = (crop.x as f32 * sx)
            .round()
            .clamp(0.0, self.width as f32) as u32;
        let y0 = (crop.y as f32 * sy)
            .round()
            .clamp(0.0, self.height as f32) as u32;
        let x1 = ((crop.x + crop.width) as f32 * sx)
            .round()
            .clamp(0.0, self.width as f32) as u32;
        let y1 = ((crop.y + crop.height) as f32 * sy)
            .round()
            .clamp(0.0, self.height as f32) as u32;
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

        if !annotations.is_empty()
            && let Some(mut pixmap) = PixmapMut::from_bytes(&mut premul, cw, ch)
        {
            let tx = -(x0 as f32);
            let ty = -(y0 as f32);
            paint_annotations(&mut pixmap, annotations, tx, ty, sx, sy);
        }

        // Convert premultiplied back to straight RGBA8888 for PNG/JPG/WebP encoding.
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

    pub fn encode_png_cropped_scaled(
        &self,
        crop: RectI32,
        view_w: f32,
        view_h: f32,
        annotations: &[Annotation],
    ) -> anyhow::Result<Vec<u8>> {
        let (w, h, rgba) = self
            .crop_and_bake_scaled(crop, view_w, view_h, annotations)
            .ok_or_else(|| anyhow::anyhow!("empty crop region"))?;
        encode_rgba_as_png(w, h, &rgba)
    }

    pub fn save_png_cropped(
        &self,
        crop: RectI32,
        annotations: &[Annotation],
        out_path: &std::path::Path,
    ) -> anyhow::Result<()> {
        let png_bytes =
            self.encode_png_cropped_scaled(crop, self.width as f32, self.height as f32, annotations)?;
        crate::util::write_atomic(out_path, &png_bytes)?;
        Ok(())
    }

    /// Crop, bake annotations at native resolution, and encode as `png`, `jpg`, or `webp`.
    /// Returns the encoded PNG bytes alongside saving so clipboard copy needs no second pass.
    pub fn save_cropped_format(
        &self,
        crop: RectI32,
        view_w: f32,
        view_h: f32,
        annotations: &[Annotation],
        out_path: Option<&std::path::Path>,
        format: &str,
        want_clipboard_png: bool,
    ) -> anyhow::Result<Option<Vec<u8>>> {
        let (w, h, rgba) = self
            .crop_and_bake_scaled(crop, view_w, view_h, annotations)
            .ok_or_else(|| anyhow::anyhow!("empty crop region"))?;

        let fmt = format.trim().to_ascii_lowercase();
        let mut png_cache: Option<Vec<u8>> = None;

        if let Some(path) = out_path {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match fmt.as_str() {
                "jpg" | "jpeg" => {
                    let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
                    for px in rgba.chunks_exact(4) {
                        rgb.extend_from_slice(&px[..3]);
                    }
                    let mut buf = std::io::Cursor::new(Vec::new());
                    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 94);
                    image::ImageEncoder::write_image(enc, &rgb, w, h, image::ExtendedColorType::Rgb8)?;
                    crate::util::write_atomic(path, buf.get_ref())?;
                }
                "webp" => {
                    let mut buf = std::io::Cursor::new(Vec::new());
                    let enc = image::codecs::webp::WebPEncoder::new_lossless(&mut buf);
                    image::ImageEncoder::write_image(enc, &rgba, w, h, image::ExtendedColorType::Rgba8)?;
                    crate::util::write_atomic(path, buf.get_ref())?;
                }
                _ => {
                    let png_bytes = encode_rgba_as_png(w, h, &rgba)?;
                    crate::util::write_atomic(path, &png_bytes)?;
                    png_cache = Some(png_bytes);
                }
            }
        }

        if want_clipboard_png {
            let bytes = match png_cache {
                Some(b) => b,
                None => encode_rgba_as_png(w, h, &rgba)?,
            };
            Ok(Some(bytes))
        } else {
            Ok(None)
        }
    }
}

fn encode_rgba_as_png(w: u32, h: u32, rgba: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut pixmap = Pixmap::new(w, h).ok_or_else(|| anyhow::anyhow!("pixmap alloc failed"))?;
    for (src, dst) in rgba
        .chunks_exact(4)
        .zip(pixmap.data_mut().chunks_exact_mut(4))
    {
        let a = src[3] as u16;
        dst[0] = ((src[0] as u16 * a + 127) / 255) as u8;
        dst[1] = ((src[1] as u16 * a + 127) / 255) as u8;
        dst[2] = ((src[2] as u16 * a + 127) / 255) as u8;
        dst[3] = src[3];
    }
    Ok(pixmap.encode_png()?)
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

fn text_rasterizer() -> &'static Mutex<(FontSystem, SwashCache)> {
    static CELL: OnceLock<Mutex<(FontSystem, SwashCache)>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new((FontSystem::new(), SwashCache::new())))
}

/// Blit bold sans-serif text onto premultiplied `tiny-skia::PixmapMut`.
/// When `centered == true`, `(ox, oy)` is the center of the rendered ink box;
/// otherwise `(ox, oy)` is the top-left origin.
fn paint_text_on_pixmap(
    pixmap: &mut PixmapMut<'_>,
    text_str: &str,
    ox: f32,
    oy: f32,
    font_size: f32,
    rgb: (u8, u8, u8),
    centered: bool,
) {
    if text_str.is_empty() {
        return;
    }
    let Ok(mut guard) = text_rasterizer().lock() else {
        return;
    };
    let (font_system, swash_cache) = &mut *guard;
    let sz = font_size.max(10.0);
    let metrics = Metrics::new(sz, sz * 1.2);
    let mut buf = TextBuffer::new(font_system, metrics);
    let attrs = Attrs::new().family(Family::SansSerif).weight(Weight::BOLD);
    buf.set_text(text_str, &attrs, Shaping::Advanced, None);
    buf.shape_until_scroll(font_system, false);

    let (dx, dy) = if centered {
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for run in buf.layout_runs() {
            for g in run.glyphs {
                let phys = g.physical((0.0, 0.0), 1.0);
                if let Some(img) = swash_cache.get_image_uncached(font_system, phys.cache_key) {
                    let gx0 = phys.x as f32 + img.placement.left as f32;
                    let gy0 = run.line_y + phys.y as f32 - img.placement.top as f32;
                    let gx1 = gx0 + img.placement.width as f32;
                    let gy1 = gy0 + img.placement.height as f32;
                    if img.placement.width > 0 && img.placement.height > 0 {
                        min_x = min_x.min(gx0);
                        max_x = max_x.max(gx1);
                        min_y = min_y.min(gy0);
                        max_y = max_y.max(gy1);
                    }
                }
            }
        }
        if min_x < max_x && min_y < max_y {
            (ox - (min_x + max_x) * 0.5, oy - (min_y + max_y) * 0.5)
        } else {
            (ox - sz * 0.3, oy - sz * 0.5)
        }
    } else {
        (ox, oy)
    };

    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let data = pixmap.data_mut();

    for run in buf.layout_runs() {
        for g in run.glyphs {
            let phys = g.physical((dx, dy + run.line_y), 1.0);
            let Some(img) = swash_cache.get_image_uncached(font_system, phys.cache_key) else {
                continue;
            };
            let gw = img.placement.width as i32;
            let gh = img.placement.height as i32;
            if gw <= 0 || gh <= 0 {
                continue;
            }
            let base_x = phys.x + img.placement.left;
            let base_y = phys.y - img.placement.top;

            for gy in 0..gh {
                let py = base_y + gy;
                if py < 0 || py >= ph {
                    continue;
                }
                for gx in 0..gw {
                    let px = base_x + gx;
                    if px < 0 || px >= pw {
                        continue;
                    }
                    let idx = (gy * gw + gx) as usize;
                    let (sr, sg, sb, sa) = match img.content {
                        cosmic_text::SwashContent::Mask => {
                            let a = *img.data.get(idx).unwrap_or(&0);
                            (rgb.0, rgb.1, rgb.2, a)
                        }
                        cosmic_text::SwashContent::Color => {
                            let off = idx * 4;
                            if off + 4 <= img.data.len() {
                                (
                                    img.data[off],
                                    img.data[off + 1],
                                    img.data[off + 2],
                                    img.data[off + 3],
                                )
                            } else {
                                continue;
                            }
                        }
                        cosmic_text::SwashContent::SubpixelMask => {
                            let off = idx * 3;
                            if off + 3 <= img.data.len() {
                                let a = ((img.data[off] as u16
                                    + img.data[off + 1] as u16
                                    + img.data[off + 2] as u16)
                                    / 3) as u8;
                                (rgb.0, rgb.1, rgb.2, a)
                            } else {
                                continue;
                            }
                        }
                    };
                    if sa == 0 {
                        continue;
                    }
                    let d = ((py * pw + px) as usize) * 4;
                    let af = sa as f32 / 255.0;
                    let inv = 1.0 - af;
                    // Source-over into premultiplied RGBA8888
                    let pr = sr as f32 * af;
                    let pg = sg as f32 * af;
                    let pb = sb as f32 * af;
                    data[d] = (pr + data[d] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                    data[d + 1] = (pg + data[d + 1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                    data[d + 2] = (pb + data[d + 2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                    data[d + 3] =
                        (sa as f32 + data[d + 3] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

fn paint_annotations(
    pixmap: &mut PixmapMut<'_>,
    annotations: &[Annotation],
    tx: f32,
    ty: f32,
    sx: f32,
    sy: f32,
) {
    let s_avg = (sx + sy) * 0.5;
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
                let w = (*width * s_avg).max(1.0);
                if points.len() == 1 {
                    if let Some(p) =
                        PathBuilder::from_circle(points[0].0 * sx, points[0].1 * sy, w * 0.5)
                    {
                        pixmap.fill_path(&p, &paint, FillRule::Winding, transform, None);
                    }
                } else if points.len() >= 2 {
                    let mut pb = PathBuilder::new();
                    pb.move_to(points[0].0 * sx, points[0].1 * sy);
                    for &(x, y) in &points[1..] {
                        pb.line_to(x * sx, y * sy);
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
                pb.move_to(*x1 * sx, *y1 * sy);
                pb.line_to(*x2 * sx, *y2 * sy);
                if let Some(path) = pb.finish() {
                    let stroke = Stroke {
                        width: (*width * s_avg).max(1.0),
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
                let w = (*width * s_avg).max(1.0);
                let ax1 = *x1 * sx;
                let ay1 = *y1 * sy;
                let ax2 = *x2 * sx;
                let ay2 = *y2 * sy;
                let angle = (ay2 - ay1).atan2(ax2 - ax1);
                let head_len = (14.0 * s_avg).max(w * 3.0);
                let spread = std::f32::consts::PI / 5.2;
                let mut pb = PathBuilder::new();
                pb.move_to(ax1, ay1);
                pb.line_to(ax2, ay2);
                pb.move_to(ax2, ay2);
                pb.line_to(
                    ax2 - head_len * (angle - spread).cos(),
                    ay2 - head_len * (angle - spread).sin(),
                );
                pb.move_to(ax2, ay2);
                pb.line_to(
                    ax2 - head_len * (angle + spread).cos(),
                    ay2 - head_len * (angle + spread).sin(),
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
                let rx = if *w >= 0.0 { *x } else { *x + *w } * sx;
                let ry = if *h >= 0.0 { *y } else { *y + *h } * sy;
                let rw = (w.abs() * sx).max(1.0);
                let rh = (h.abs() * sy).max(1.0);
                if let Some(rect) = tiny_skia::Rect::from_xywh(rx, ry, rw, rh) {
                    let path = PathBuilder::from_rect(rect);
                    let stroke = Stroke {
                        width: (*width * s_avg).max(1.0),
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
                let rx = if *w >= 0.0 { *x } else { *x + *w } * sx;
                let ry = if *h >= 0.0 { *y } else { *y + *h } * sy;
                let rw = (w.abs() * sx).max(1.0);
                let rh = (h.abs() * sy).max(1.0);
                if let Some(rect) = tiny_skia::Rect::from_xywh(rx, ry, rw, rh)
                    && let Some(path) = PathBuilder::from_oval(rect)
                {
                    let stroke = Stroke {
                        width: (*width * s_avg).max(1.0),
                        ..Stroke::default()
                    };
                    pixmap.stroke_path(&path, &paint, &stroke, transform, None);
                }
            }
            Annotation::Text {
                color,
                size,
                x,
                y,
                text,
            } => {
                let rgb = crate::util::parse_hex_rgb(color).unwrap_or((255, 77, 79));
                paint_text_on_pixmap(
                    pixmap,
                    text,
                    *x * sx + tx,
                    *y * sy + ty,
                    (*size * s_avg).max(10.0),
                    rgb,
                    false,
                );
            }
            Annotation::Number {
                color,
                x,
                y,
                radius,
                value,
            } => {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(parse_skia_color(color, 1.0));
                let rad = (*radius * s_avg).max(8.0);
                let cx = *x * sx;
                let cy = *y * sy;
                if let Some(circle) = PathBuilder::from_circle(cx, cy, rad) {
                    pixmap.fill_path(&circle, &paint, FillRule::Winding, transform, None);
                }
                let (r, g, b) = crate::util::parse_hex_rgb(color).unwrap_or((255, 77, 79));
                let luma = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
                let fg = if luma > 0.58 {
                    (17, 24, 39)
                } else {
                    (255, 255, 255)
                };
                paint_text_on_pixmap(
                    pixmap,
                    &value.to_string(),
                    cx + tx,
                    cy + ty,
                    (rad * 1.15).max(10.0),
                    fg,
                    true,
                );
            }
        }
    }
}

pub fn format_rgb_color(r: u8, g: u8, b: u8, format: &str) -> String {
    match format.trim().to_ascii_lowercase().as_str() {
        "rgb" => format!("rgb({r}, {g}, {b})"),
        "hsl" => {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            format!("hsl({h}, {s}%, {l}%)")
        }
        _ => format!("#{r:02X}{g:02X}{b:02X}"),
    }
}

pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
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

    #[test]
    fn hidpi_scaled_crop_and_formats() {
        let img = vec![20, 40, 80, 255].repeat(40 * 40);
        let frame = FrozenFrame::composite(&[OutputCaptureInput {
            placement: RectI32 {
                x: -40,
                y: 0,
                width: 40,
                height: 40,
            },
            src_width: 40,
            src_height: 40,
            rgba: &img,
        }])
        .unwrap();

        // Logical view is 20x20 (2x HiDPI), crop [5..15, 5..15] -> 20x20 native pixels
        let (cw, ch, rgba) = frame
            .crop_and_bake_scaled(
                RectI32 {
                    x: 5,
                    y: 5,
                    width: 10,
                    height: 10,
                },
                20.0,
                20.0,
                &[
                    Annotation::Number {
                        color: "#FF4D4F".into(),
                        x: 10.0,
                        y: 10.0,
                        radius: 4.0,
                        value: 1,
                    },
                    Annotation::Text {
                        color: "#FFFFFF".into(),
                        size: 12.0,
                        x: 6.0,
                        y: 6.0,
                        text: "Hi".into(),
                    },
                ],
            )
            .unwrap();
        assert_eq!((cw, ch), (20, 20));
        assert_eq!(rgba.len(), 20 * 20 * 4);

        let tmp = tempfile::tempdir().unwrap();
        for ext in ["png", "jpg", "webp"] {
            let p = tmp.path().join(format!("shot.{ext}"));
            let png = frame
                .save_cropped_format(
                    RectI32 {
                        x: 0,
                        y: 0,
                        width: 20,
                        height: 20,
                    },
                    20.0,
                    20.0,
                    &[],
                    Some(&p),
                    ext,
                    true,
                )
                .unwrap();
            assert!(p.is_file());
            assert!(png.is_some_and(|b| b.starts_with(&[0x89, b'P', b'N', b'G'])));
        }
    }
}
