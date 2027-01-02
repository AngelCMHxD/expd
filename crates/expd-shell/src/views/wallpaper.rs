//! Native `WallpaperLayer` with off-thread static image + animated GIF decoding and a unified
//! `wgpu` WGSL dual-slot GPU transition shader (all 10 transitions, zero extra render targets,
//! aspect-crop cover fill, nearest-neighbor filtering for `.gif` pixel art, and fullscreen/lock pause).

use iced::wgpu;
use iced::widget::shader::{self, Pipeline, Primitive, Viewport};
use iced::{Element, Length, Rectangle, mouse};
use image::AnimationDecoder;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static FRAME_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct WallpaperFrame {
    pub seq: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub is_gif: bool,
}

#[derive(Debug, Clone)]
pub struct DecodedWallpaper {
    pub path: String,
    pub frames: Vec<(WallpaperFrame, Duration)>,
}

impl DecodedWallpaper {
    pub fn frame_at(&self, index: usize) -> Option<&WallpaperFrame> {
        self.frames.get(index % self.frames.len().max(1)).map(|(f, _)| f)
    }

    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }
}

/// Decode a static image (PNG/JPEG/WebP/BMP) or animated GIF off-thread into RGBA8888 frames.
pub fn decode_wallpaper_blocking(path: &str) -> Option<Arc<DecodedWallpaper>> {
    let p = Path::new(path);
    if !p.is_file() {
        return None;
    }
    let is_gif = p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("gif"));

    if is_gif {
        if let Ok(file) = File::open(p) {
            if let Ok(decoder) = image::codecs::gif::GifDecoder::new(BufReader::new(file)) {
                let mut frames = Vec::new();
                for frame in decoder.into_frames().flatten().take(240) {
                    let (num, den) = frame.delay().numer_denom_ms();
                    let ms = if den == 0 { 100 } else { (num / den).max(20) };
                    let buf = frame.into_buffer();
                    let (w, h) = buf.dimensions();
                    if w == 0 || h == 0 {
                        continue;
                    }
                    frames.push((
                        WallpaperFrame {
                            seq: FRAME_SEQ.fetch_add(1, Ordering::Relaxed),
                            width: w,
                            height: h,
                            rgba: Arc::new(buf.into_raw()),
                            is_gif: true,
                        },
                        Duration::from_millis(ms as u64),
                    ));
                }
                if !frames.is_empty() {
                    return Some(Arc::new(DecodedWallpaper {
                        path: path.to_string(),
                        frames,
                    }));
                }
            }
        }
    }

    let img = image::open(p).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    Some(Arc::new(DecodedWallpaper {
        path: path.to_string(),
        frames: vec![(
            WallpaperFrame {
                seq: FRAME_SEQ.fetch_add(1, Ordering::Relaxed),
                width: w,
                height: h,
                rgba: Arc::new(img.into_raw()),
                is_gif,
            },
            Duration::from_secs(3600),
        )],
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum TransitionMode {
    None = 0,
    Fade = 1,
    Grow = 2,
    Outer = 3,
    Left = 4,
    Right = 5,
    Top = 6,
    Bottom = 7,
    Slide = 8,
    Wipe = 9,
}

impl TransitionMode {
    pub fn from_config(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "none" => Self::None,
            "fade" => Self::Fade,
            "grow" => Self::Grow,
            "outer" => Self::Outer,
            "left" => Self::Left,
            "right" => Self::Right,
            "top" => Self::Top,
            "bottom" => Self::Bottom,
            "slide" => Self::Slide,
            "wipe" => Self::Wipe,
            "random" | "any" => {
                let n = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as usize)
                    .unwrap_or(0);
                const ALL: &[TransitionMode] = &[
                    TransitionMode::Fade,
                    TransitionMode::Grow,
                    TransitionMode::Outer,
                    TransitionMode::Left,
                    TransitionMode::Right,
                    TransitionMode::Top,
                    TransitionMode::Bottom,
                    TransitionMode::Slide,
                    TransitionMode::Wipe,
                ];
                ALL[n % ALL.len()]
            }
            _ => Self::Grow,
        }
    }

    pub fn duration(self) -> Duration {
        match self {
            Self::None => Duration::ZERO,
            Self::Fade => Duration::from_millis(420),
            Self::Grow | Self::Outer => Duration::from_millis(550),
            Self::Left | Self::Right | Self::Top | Self::Bottom | Self::Wipe | Self::Slide => {
                Duration::from_millis(480)
            }
        }
    }
}

/// Shared wallpaper transition & animated GIF controller owned by `ShellApp`.
pub struct WallpaperController {
    pub requested_path: String,
    pub current: Option<Arc<DecodedWallpaper>>,
    pub previous: Option<WallpaperFrame>,
    pub frame_idx: usize,
    pub next_gif_frame_at: Option<Instant>,
    pub transition_mode: TransitionMode,
    pub transition_start: Option<Instant>,
    pub progress: f32,
}

impl Default for WallpaperController {
    fn default() -> Self {
        Self {
            requested_path: String::new(),
            current: None,
            previous: None,
            frame_idx: 0,
            next_gif_frame_at: None,
            transition_mode: TransitionMode::Grow,
            transition_start: None,
            progress: 1.0,
        }
    }
}

impl WallpaperController {
    pub fn apply_decoded(&mut self, decoded: Arc<DecodedWallpaper>, transition_name: &str) {
        if let Some(cur) = &self.current
            && cur.path == decoded.path
        {
            return;
        }
        let prev_frame = self
            .current
            .as_ref()
            .and_then(|d| d.frame_at(self.frame_idx))
            .cloned();
        let mode = if prev_frame.is_some() {
            TransitionMode::from_config(transition_name)
        } else {
            TransitionMode::None
        };

        self.previous = prev_frame;
        self.current = Some(decoded);
        self.frame_idx = 0;
        self.next_gif_frame_at = self.current.as_ref().and_then(|d| {
            d.is_animated()
                .then(|| Instant::now() + d.frames[0].1)
        });
        self.transition_mode = mode;
        if mode == TransitionMode::None {
            self.transition_start = None;
            self.progress = 1.0;
            self.previous = None;
        } else {
            self.transition_start = Some(Instant::now());
            self.progress = 0.0;
        }
    }

    pub fn is_transitioning(&self) -> bool {
        self.transition_start.is_some()
    }

    pub fn has_animated_gif(&self, animate_gifs: bool, paused: bool) -> bool {
        !paused
            && animate_gifs
            && self.current.as_ref().is_some_and(|d| d.is_animated())
    }

    pub fn gif_frame_interval_ms(&self) -> u64 {
        self.current
            .as_ref()
            .and_then(|d| d.frames.get(self.frame_idx % d.frames.len().max(1)))
            .map(|(_, dur)| (dur.as_millis() as u64).clamp(25, 250))
            .unwrap_or(80)
    }

    pub fn tick(&mut self, now: Instant, animate_gifs: bool, paused: bool) {
        if let Some(t0) = self.transition_start {
            let dur = self.transition_mode.duration().as_secs_f32().max(0.001);
            let p = (now.saturating_duration_since(t0).as_secs_f32() / dur).clamp(0.0, 1.0);
            // Smooth InOutCubic easing
            self.progress = if p < 0.5 {
                4.0 * p * p * p
            } else {
                1.0 - (-2.0 * p + 2.0).powi(3) / 2.0
            };
            if p >= 1.0 {
                self.progress = 1.0;
                self.transition_start = None;
                self.previous = None;
            }
        }

        if !paused
            && animate_gifs
            && let Some(cur) = &self.current
            && cur.is_animated()
        {
            let due = self.next_gif_frame_at.unwrap_or(now);
            if now >= due {
                self.frame_idx = (self.frame_idx + 1) % cur.frames.len();
                self.next_gif_frame_at = Some(now + cur.frames[self.frame_idx].1);
            }
        }
    }

    pub fn view<'a, Message: 'a>(&self, fallback_bg: iced::Color) -> Element<'a, Message> {
        let Some(cur) = self
            .current
            .as_ref()
            .and_then(|d| d.frame_at(self.frame_idx))
            .cloned()
        else {
            return iced::widget::container(iced::widget::Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| iced::widget::container::Style {
                    background: Some(iced::Background::Color(fallback_bg)),
                    ..Default::default()
                })
                .into();
        };

        let prog = WallpaperProgram {
            current: cur,
            previous: self.previous.clone(),
            progress: self.progress,
            mode: self.transition_mode as u32,
        };
        shader::Shader::new(prog)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[derive(Debug, Clone)]
struct WallpaperProgram {
    current: WallpaperFrame,
    previous: Option<WallpaperFrame>,
    progress: f32,
    mode: u32,
}

impl<Message> shader::Program<Message> for WallpaperProgram {
    type State = ();
    type Primitive = WallpaperPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        WallpaperPrimitive {
            current: self.current.clone(),
            previous: self.previous.clone(),
            progress: self.progress,
            mode: self.mode,
        }
    }
}

#[derive(Debug)]
struct WallpaperPrimitive {
    current: WallpaperFrame,
    previous: Option<WallpaperFrame>,
    progress: f32,
    mode: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Uniforms {
    viewport_w: f32,
    viewport_h: f32,
    cur_w: f32,
    cur_h: f32,
    prev_w: f32,
    prev_h: f32,
    progress: f32,
    mode: u32,
    has_prev: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

fn uniforms_bytes(u: &Uniforms) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts((u as *const Uniforms).cast::<u8>(), std::mem::size_of::<Uniforms>())
    }
}

struct TextureSlot {
    tex: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
    seq: u64,
    format: wgpu::TextureFormat,
}

impl TextureSlot {
    fn create(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        w: u32,
        h: u32,
        rgba: &[u8],
        seq: u64,
        format: wgpu::TextureFormat,
    ) -> Self {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("expd-wallpaper-slot"),
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * w.max(1)),
                rows_per_image: Some(h.max(1)),
            },
            wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
        );
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            tex,
            view,
            width: w,
            height: h,
            seq,
            format,
        }
    }

    fn update_if_needed(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &WallpaperFrame,
    ) -> bool {
        if self.seq == frame.seq {
            return false;
        }
        if self.width != frame.width || self.height != frame.height {
            *self = Self::create(
                device,
                queue,
                frame.width,
                frame.height,
                &frame.rgba,
                frame.seq,
                self.format,
            );
            return true;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &frame.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * frame.width),
                rows_per_image: Some(frame.height),
            },
            wgpu::Extent3d {
                width: frame.width,
                height: frame.height,
                depth_or_array_layers: 1,
            },
        );
        self.seq = frame.seq;
        false
    }
}

struct WallpaperPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    linear_sampler: wgpu::Sampler,
    nearest_sampler: wgpu::Sampler,
    cur_slot: TextureSlot,
    prev_slot: TextureSlot,
    bind_group: wgpu::BindGroup,
    cur_is_gif: bool,
}

const WALLPAPER_WGSL: &str = r#"
struct Uniforms {
    viewport_w: f32,
    viewport_h: f32,
    cur_w: f32,
    cur_h: f32,
    prev_w: f32,
    prev_h: f32,
    progress: f32,
    mode: u32,
    has_prev: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var tex_cur: texture_2d<f32>;
@group(0) @binding(2) var tex_prev: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let p = positions[idx];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

fn cover_uv(uv: vec2<f32>, vp_w: f32, vp_h: f32, img_w: f32, img_h: f32) -> vec2<f32> {
    let vp_aspect = max(vp_w, 1.0) / max(vp_h, 1.0);
    let img_aspect = max(img_w, 1.0) / max(img_h, 1.0);
    var scale = vec2<f32>(1.0, 1.0);
    if (img_aspect > vp_aspect) {
        scale.x = vp_aspect / img_aspect;
    } else {
        scale.y = img_aspect / vp_aspect;
    }
    return (uv - vec2<f32>(0.5, 0.5)) * scale + vec2<f32>(0.5, 0.5);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let cur_uv = cover_uv(uv, u.viewport_w, u.viewport_h, u.cur_w, u.cur_h);
    let c_cur = textureSample(tex_cur, samp, cur_uv);

    if (u.has_prev == 0u || u.mode == 0u || u.progress >= 0.999) {
        return vec4<f32>(c_cur.rgb, 1.0);
    }

    let p = clamp(u.progress, 0.0, 1.0);
    let prev_uv = cover_uv(uv, u.viewport_w, u.viewport_h, u.prev_w, u.prev_h);
    let c_prev = textureSample(tex_prev, samp, prev_uv);

    if (u.mode == 1u) {
        // fade
        return vec4<f32>(mix(c_prev.rgb, c_cur.rgb, p), 1.0);
    } else if (u.mode == 2u) {
        // grow (expanding radial circle)
        let aspect = max(u.viewport_w, 1.0) / max(u.viewport_h, 1.0);
        let d = length(vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5));
        let max_r = length(vec2<f32>(0.5 * aspect, 0.5)) + 0.04;
        let edge = p * max_r;
        let mask = 1.0 - smoothstep(edge - 0.025, edge + 0.025, d);
        return vec4<f32>(mix(c_prev.rgb, c_cur.rgb, mask), 1.0);
    } else if (u.mode == 3u) {
        // outer (shrinking circle reveals incoming from edges)
        let aspect = max(u.viewport_w, 1.0) / max(u.viewport_h, 1.0);
        let d = length(vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5));
        let max_r = length(vec2<f32>(0.5 * aspect, 0.5)) + 0.04;
        let edge = (1.0 - p) * max_r;
        let mask = smoothstep(edge - 0.025, edge + 0.025, d);
        return vec4<f32>(mix(c_prev.rgb, c_cur.rgb, mask), 1.0);
    } else if (u.mode == 4u) {
        // left wipe
        let mask = 1.0 - smoothstep(p - 0.02, p + 0.02, uv.x);
        return vec4<f32>(mix(c_prev.rgb, c_cur.rgb, mask), 1.0);
    } else if (u.mode == 5u) {
        // right wipe
        let mask = smoothstep((1.0 - p) - 0.02, (1.0 - p) + 0.02, uv.x);
        return vec4<f32>(mix(c_prev.rgb, c_cur.rgb, mask), 1.0);
    } else if (u.mode == 6u) {
        // top wipe
        let mask = 1.0 - smoothstep(p - 0.02, p + 0.02, uv.y);
        return vec4<f32>(mix(c_prev.rgb, c_cur.rgb, mask), 1.0);
    } else if (u.mode == 7u) {
        // bottom wipe
        let mask = smoothstep((1.0 - p) - 0.02, (1.0 - p) + 0.02, uv.y);
        return vec4<f32>(mix(c_prev.rgb, c_cur.rgb, mask), 1.0);
    } else if (u.mode == 8u) {
        // slide parallax: incoming slides from right, outgoing shifts -0.22w
        let split = 1.0 - p;
        if (uv.x >= split) {
            let shifted = vec2<f32>(uv.x - split, uv.y);
            let s_uv = cover_uv(shifted, u.viewport_w, u.viewport_h, u.cur_w, u.cur_h);
            return vec4<f32>(textureSample(tex_cur, samp, s_uv).rgb, 1.0);
        } else {
            let shifted = vec2<f32>(uv.x + p * 0.22, uv.y);
            let s_uv = cover_uv(shifted, u.viewport_w, u.viewport_h, u.prev_w, u.prev_h);
            return vec4<f32>(textureSample(tex_prev, samp, s_uv).rgb, 1.0);
        }
    } else {
        // diagonal wipe
        let diag = (uv.x * 0.7 + uv.y * 0.3);
        let mask = 1.0 - smoothstep(p * 1.08 - 0.04, p * 1.08 + 0.04, diag);
        return vec4<f32>(mix(c_prev.rgb, c_cur.rgb, mask), 1.0);
    }
}
"#;

impl Pipeline for WallpaperPipeline {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("expd-wallpaper-wgsl"),
            source: wgpu::ShaderSource::Wgsl(WALLPAPER_WGSL.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("expd-wallpaper-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("expd-wallpaper-layout"),
            bind_group_layouts: &[&bind_group_layout],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("expd-wallpaper-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("expd-wallpaper-uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("expd-wallpaper-linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("expd-wallpaper-nearest"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let tex_format = if format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let black = [14u8, 21, 19, 255];
        let cur_slot = TextureSlot::create(device, queue, 1, 1, &black, 0, tex_format);
        let prev_slot = TextureSlot::create(device, queue, 1, 1, &black, 0, tex_format);
        let bind_group = Self::make_bind_group(
            device,
            &bind_group_layout,
            &uniform_buf,
            &cur_slot.view,
            &prev_slot.view,
            &linear_sampler,
        );

        Self {
            pipeline,
            bind_group_layout,
            uniform_buf,
            linear_sampler,
            nearest_sampler,
            cur_slot,
            prev_slot,
            bind_group,
            cur_is_gif: false,
        }
    }
}

impl WallpaperPipeline {
    fn make_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform_buf: &wgpu::Buffer,
        cur_view: &wgpu::TextureView,
        prev_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("expd-wallpaper-bg"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(cur_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(prev_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }
}

impl Primitive for WallpaperPrimitive {
    type Pipeline = WallpaperPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        _viewport: &Viewport,
    ) {
        let mut rebuild_bg = pipeline.cur_slot.update_if_needed(device, queue, &self.current);
        let (has_prev, prev_w, prev_h) = if let Some(prev) = &self.previous {
            rebuild_bg |= pipeline.prev_slot.update_if_needed(device, queue, prev);
            (1u32, prev.width as f32, prev.height as f32)
        } else {
            (0u32, 1.0, 1.0)
        };
        if pipeline.cur_is_gif != self.current.is_gif {
            pipeline.cur_is_gif = self.current.is_gif;
            rebuild_bg = true;
        }
        if rebuild_bg {
            let sampler = if pipeline.cur_is_gif {
                &pipeline.nearest_sampler
            } else {
                &pipeline.linear_sampler
            };
            pipeline.bind_group = WallpaperPipeline::make_bind_group(
                device,
                &pipeline.bind_group_layout,
                &pipeline.uniform_buf,
                &pipeline.cur_slot.view,
                &pipeline.prev_slot.view,
                sampler,
            );
        }

        let u = Uniforms {
            viewport_w: bounds.width.max(1.0),
            viewport_h: bounds.height.max(1.0),
            cur_w: self.current.width as f32,
            cur_h: self.current.height as f32,
            prev_w,
            prev_h,
            progress: self.progress,
            mode: self.mode,
            has_prev,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        };
        queue.write_buffer(&pipeline.uniform_buf, 0, uniforms_bytes(&u));
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}
