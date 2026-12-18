use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use rustfft::{FftPlanner, num_complex::Complex};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::watch;

pub const BAND_COUNT: usize = 24;
const FFT_SIZE: usize = 512;
const SAMPLE_RATE: u32 = 22_050;

pub struct AudioVizHandle {
    pub spectrum_rx: watch::Receiver<[f32; BAND_COUNT]>,
    active: Arc<AtomicBool>,
}

impl AudioVizHandle {
    pub fn set_active(&self, enabled: bool) {
        self.active.store(enabled, Ordering::Relaxed);
    }
}

/// Native PipeWire sink-monitor audio capture + 24-band `rustfft` analyzer.
/// Replaces `python3 + numpy + parec + pactl` (~45 MB RSS) with <1 MB in-process Rust.
pub fn spawn_audio_visualizer() -> AudioVizHandle {
    let (tx, rx) = watch::channel([0.0f32; BAND_COUNT]);
    let active = Arc::new(AtomicBool::new(false));
    let active_thread = Arc::clone(&active);

    std::thread::Builder::new()
        .name("pw-audio-viz".into())
        .spawn(move || {
            if let Err(err) = run_pipewire_loop(tx, active_thread) {
                tracing::warn!("PipeWire audio visualizer exited: {err}");
            }
        })
        .ok();

    AudioVizHandle {
        spectrum_rx: rx,
        active,
    }
}

struct VizProcessor {
    fft: Arc<dyn rustfft::Fft<f32>>,
    hann: Vec<f32>,
    band_ranges: Vec<(usize, usize)>,
    ring: Vec<f32>,
    prev: [f32; BAND_COUNT],
    tx: watch::Sender<[f32; BAND_COUNT]>,
    active: Arc<AtomicBool>,
}

impl VizProcessor {
    fn new(tx: watch::Sender<[f32; BAND_COUNT]>, active: Arc<AtomicBool>) -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);

        let hann: Vec<f32> = (0..FFT_SIZE)
            .map(|i| {
                0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos())
            })
            .collect();

        // Logarithmic band edges from 60 Hz to 9500 Hz (matches services/Media.qml)
        let f_min = 60.0f32;
        let f_max = 9500.0f32;
        let bin_hz = SAMPLE_RATE as f32 / FFT_SIZE as f32;
        let mut band_ranges = Vec::with_capacity(BAND_COUNT);
        for i in 0..BAND_COUNT {
            let e0 = f_min * (f_max / f_min).powf(i as f32 / BAND_COUNT as f32);
            let e1 = f_min * (f_max / f_min).powf((i + 1) as f32 / BAND_COUNT as f32);
            let lo = (e0 / bin_hz).floor().max(1.0) as usize;
            let hi = ((e1 / bin_hz).ceil() as usize)
                .max(lo + 1)
                .min(FFT_SIZE / 2);
            band_ranges.push((lo, hi));
        }

        Self {
            fft,
            hann,
            band_ranges,
            ring: Vec::with_capacity(FFT_SIZE * 2),
            prev: [0.0; BAND_COUNT],
            tx,
            active,
        }
    }

    fn push_samples(&mut self, samples: &[f32]) {
        if !self.active.load(Ordering::Relaxed) {
            if self.prev.iter().any(|&v| v > 0.001) {
                self.prev = [0.0; BAND_COUNT];
                let _ = self.tx.send(self.prev);
            }
            self.ring.clear();
            return;
        }

        self.ring.extend_from_slice(samples);
        while self.ring.len() >= FFT_SIZE {
            let mut buf: Vec<Complex<f32>> = self.ring[..FFT_SIZE]
                .iter()
                .zip(self.hann.iter())
                .map(|(&s, &w)| Complex::new(s * w, 0.0))
                .collect();
            self.ring.drain(..FFT_SIZE);

            self.fft.process(&mut buf);

            for (i, &(lo, hi)) in self.band_ranges.iter().enumerate() {
                let mut sum = 0.0f32;
                let count = (hi - lo).max(1) as f32;
                for bin in &buf[lo..hi] {
                    sum += bin.norm();
                }
                let mean = sum / count;
                let db = 20.0 * (mean.max(1e-4) / 8.0).log10();
                let norm = ((db + 42.0) / 38.0).clamp(0.0, 1.0);
                let prev = self.prev[i];
                self.prev[i] = if norm < prev {
                    prev * 0.55 + norm * 0.45
                } else {
                    prev * 0.25 + norm * 0.75
                };
            }
            let _ = self.tx.send(self.prev);
        }
    }
}

fn run_pipewire_loop(
    tx: watch::Sender<[f32; BAND_COUNT]>,
    active: Arc<AtomicBool>,
) -> anyhow::Result<()> {
    pw::init();

    let mainloop = pw::main_loop::MainLoopBox::new(None)?;
    let context = pw::context::ContextBox::new(mainloop.loop_(), None)?;
    let core = context.connect(None)?;

    let props = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CATEGORY => "Capture",
        *pw::keys::MEDIA_ROLE => "Music",
        *pw::keys::STREAM_CAPTURE_SINK => "true",
        *pw::keys::NODE_NAME => "expressive-shell-visualizer",
        *pw::keys::NODE_LATENCY => "512/22050",
    };

    let stream = pw::stream::StreamBox::new(&core, "expressive-visualizer", props)?;
    let processor = VizProcessor::new(tx, active);

    let _listener = stream
        .add_local_listener_with_user_data(processor)
        .process(|stream, proc| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let datas = buffer.datas_mut();
            if datas.is_empty() {
                return;
            }
            let data = &mut datas[0];
            let n_bytes = data.chunk().size() as usize;
            if n_bytes < 4 {
                return;
            }
            if let Some(slice) = data.data() {
                let valid = &slice[..n_bytes.min(slice.len())];
                let samples: Vec<f32> = valid
                    .chunks_exact(4)
                    .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .collect();
                proc.push_samples(&samples);
            }
        })
        .register()?;

    let mut audio_info = spa::param::audio::AudioInfoRaw::new();
    audio_info.set_format(spa::param::audio::AudioFormat::F32LE);
    audio_info.set_rate(SAMPLE_RATE);
    audio_info.set_channels(1);

    let obj = spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamFormat.as_raw(),
        id: spa::param::ParamType::EnumFormat.as_raw(),
        properties: audio_info.into(),
    };
    let values: Vec<u8> = spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(obj),
    )?
    .0
    .into_inner();

    let mut params = [spa::pod::Pod::from_bytes(&values)
        .ok_or_else(|| anyhow::anyhow!("Failed to build PipeWire SPA format pod"))?];

    stream.connect(
        spa::utils::Direction::Input,
        None,
        pw::stream::StreamFlags::AUTOCONNECT
            | pw::stream::StreamFlags::MAP_BUFFERS
            | pw::stream::StreamFlags::RT_PROCESS,
        &mut params,
    )?;

    mainloop.run();
    Ok(())
}
