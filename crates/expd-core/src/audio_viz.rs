use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use rustfft::{FftPlanner, num_complex::Complex};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::watch;

pub const BAND_COUNT: usize = 24;
const FFT_SIZE: usize = 512;
const RING_CAP: usize = FFT_SIZE * 4;
const SAMPLE_RATE: u32 = 22_050;

pub struct AudioVizHandle {
    pub spectrum_rx: watch::Receiver<[f32; BAND_COUNT]>,
    active: Arc<AtomicBool>,
    pw_tx: pw::channel::Sender<bool>,
}

impl AudioVizHandle {
    pub fn set_active(&self, enabled: bool) {
        let prev = self.active.swap(enabled, Ordering::Relaxed);
        if prev != enabled {
            let _ = self.pw_tx.send(enabled);
        }
    }
}

/// Native PipeWire sink-monitor audio capture + 24-band `rustfft` analyzer.
/// Zero heap allocations in the real-time `RT_PROCESS` callback, and completely corks
/// the PipeWire stream when `active == false` for 0 idle wakeups.
pub fn spawn_audio_visualizer() -> AudioVizHandle {
    let (tx, rx) = watch::channel([0.0f32; BAND_COUNT]);
    let active = Arc::new(AtomicBool::new(false));
    let active_thread = Arc::clone(&active);
    let (pw_tx, pw_rx) = pw::channel::channel::<bool>();

    std::thread::Builder::new()
        .name("pw-audio-viz".into())
        .spawn(move || {
            if let Err(err) = run_pipewire_loop(tx, active_thread, pw_rx) {
                tracing::warn!("PipeWire audio visualizer exited: {err}");
            }
        })
        .ok();

    AudioVizHandle {
        spectrum_rx: rx,
        active,
        pw_tx,
    }
}

struct VizProcessor {
    fft: Arc<dyn rustfft::Fft<f32>>,
    hann: [f32; FFT_SIZE],
    band_ranges: [(usize, usize); BAND_COUNT],
    /// Pre-allocated fixed sample buffer (zero heap allocations in RT_PROCESS).
    ring: [f32; RING_CAP],
    ring_len: usize,
    fft_buf: Vec<Complex<f32>>,
    fft_scratch: Vec<Complex<f32>>,
    prev: [f32; BAND_COUNT],
    tx: watch::Sender<[f32; BAND_COUNT]>,
    active: Arc<AtomicBool>,
}

impl VizProcessor {
    fn new(tx: watch::Sender<[f32; BAND_COUNT]>, active: Arc<AtomicBool>) -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let scratch_len = fft.get_inplace_scratch_len();

        let mut hann = [0.0f32; FFT_SIZE];
        for (i, slot) in hann.iter_mut().enumerate() {
            *slot =
                0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
        }

        // Logarithmic band edges from 60 Hz to 9500 Hz
        let f_min = 60.0f32;
        let f_max = 9500.0f32;
        let bin_hz = SAMPLE_RATE as f32 / FFT_SIZE as f32;
        let mut band_ranges = [(1usize, 2usize); BAND_COUNT];
        for (i, slot) in band_ranges.iter_mut().enumerate() {
            let e0 = f_min * (f_max / f_min).powf(i as f32 / BAND_COUNT as f32);
            let e1 = f_min * (f_max / f_min).powf((i + 1) as f32 / BAND_COUNT as f32);
            let lo = (e0 / bin_hz).floor().max(1.0) as usize;
            let hi = ((e1 / bin_hz).ceil() as usize)
                .max(lo + 1)
                .min(FFT_SIZE / 2);
            *slot = (lo, hi);
        }

        Self {
            fft,
            hann,
            band_ranges,
            ring: [0.0; RING_CAP],
            ring_len: 0,
            fft_buf: vec![Complex::new(0.0, 0.0); FFT_SIZE],
            fft_scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            prev: [0.0; BAND_COUNT],
            tx,
            active,
        }
    }

    fn reset_idle(&mut self) {
        if self.prev.iter().any(|&v| v > 0.001) {
            self.prev = [0.0; BAND_COUNT];
            let _ = self.tx.send(self.prev);
        }
        self.ring_len = 0;
    }

    /// Allocation-free sample ingest & FFT update safe for PipeWire's `RT_PROCESS` thread.
    fn push_raw_le_bytes(&mut self, valid: &[u8]) {
        if !self.active.load(Ordering::Relaxed) {
            self.reset_idle();
            return;
        }

        for chunk in valid.chunks_exact(4) {
            let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            if self.ring_len < RING_CAP {
                self.ring[self.ring_len] = sample;
                self.ring_len += 1;
            }
            if self.ring_len >= FFT_SIZE {
                for i in 0..FFT_SIZE {
                    self.fft_buf[i] = Complex::new(self.ring[i] * self.hann[i], 0.0);
                }
                let rem = self.ring_len - FFT_SIZE;
                if rem > 0 {
                    self.ring.copy_within(FFT_SIZE..self.ring_len, 0);
                }
                self.ring_len = rem;

                self.fft
                    .process_with_scratch(&mut self.fft_buf, &mut self.fft_scratch);

                for (i, &(lo, hi)) in self.band_ranges.iter().enumerate() {
                    let mut sum = 0.0f32;
                    let count = (hi - lo).max(1) as f32;
                    for bin in &self.fft_buf[lo..hi] {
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
}

fn run_pipewire_loop(
    tx: watch::Sender<[f32; BAND_COUNT]>,
    active: Arc<AtomicBool>,
    pw_rx: pw::channel::Receiver<bool>,
) -> anyhow::Result<()> {
    pw::init();

    let mainloop = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&mainloop, None)?;
    let core = context.connect_rc(None)?;

    let props = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CATEGORY => "Capture",
        *pw::keys::MEDIA_ROLE => "Music",
        *pw::keys::STREAM_CAPTURE_SINK => "true",
        *pw::keys::NODE_NAME => "expd-visualizer",
        *pw::keys::NODE_LATENCY => "512/22050",
    };

    let stream = pw::stream::StreamRc::new(core.clone(), "expd-visualizer", props)?;
    let processor = VizProcessor::new(tx.clone(), Arc::clone(&active));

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
                proc.push_raw_le_bytes(valid);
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

    // Connect initially INACTIVE (corked) so idle visualizer triggers zero PipeWire RT callbacks.
    let initial_active = active.load(Ordering::Relaxed);
    let mut flags = pw::stream::StreamFlags::AUTOCONNECT
        | pw::stream::StreamFlags::MAP_BUFFERS
        | pw::stream::StreamFlags::RT_PROCESS;
    if !initial_active {
        flags |= pw::stream::StreamFlags::INACTIVE;
    }

    stream.connect(spa::utils::Direction::Input, None, flags, &mut params)?;

    let stream_ctl = stream.clone();
    let tx_ctl = tx;
    let _chan = pw_rx.attach(mainloop.loop_(), move |enabled| {
        let _ = stream_ctl.set_active(enabled);
        if !enabled {
            let _ = tx_ctl.send([0.0; BAND_COUNT]);
        }
    });

    mainloop.run();
    Ok(())
}
