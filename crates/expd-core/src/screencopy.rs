use anyhow::{Context, Result, anyhow, bail};
use std::ffi::CString;
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::path::Path;
use wayland_client::protocol::{
    wl_buffer::WlBuffer,
    wl_output::WlOutput,
    wl_registry,
    wl_shm::{self, WlShm},
    wl_shm_pool::WlShmPool,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self, Flags as FrameFlags, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

struct BufferInfo {
    format: wl_shm::Format,
    width: u32,
    height: u32,
    stride: u32,
}

enum CaptureStatus {
    Pending,
    Ready,
    Failed,
}

struct ScreencopyState {
    manager: Option<ZwlrScreencopyManagerV1>,
    shm: Option<WlShm>,
    outputs: Vec<(WlOutput, Option<String>)>,
    buffer_info: Option<BufferInfo>,
    flags: FrameFlags,
    status: CaptureStatus,
}

impl Dispatch<wl_registry::WlRegistry, ()> for ScreencopyState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            if interface == "zwlr_screencopy_manager_v1" {
                state.manager = Some(registry.bind::<ZwlrScreencopyManagerV1, _, _>(
                    name,
                    version.min(3),
                    qh,
                    (),
                ));
            } else if interface == "wl_shm" {
                state.shm = Some(registry.bind::<WlShm, _, _>(name, version.min(1), qh, ()));
            } else if interface == "wl_output" {
                let idx = state.outputs.len();
                let out = registry.bind::<WlOutput, usize, _>(name, version.min(4), qh, idx);
                state.outputs.push((out, None));
            }
        }
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for ScreencopyState {
    fn event(
        _: &mut Self,
        _: &ZwlrScreencopyManagerV1,
        _: <ZwlrScreencopyManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlShm, ()> for ScreencopyState {
    fn event(
        _: &mut Self,
        _: &WlShm,
        _: <WlShm as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlOutput, usize> for ScreencopyState {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: <WlOutput as wayland_client::Proxy>::Event,
        idx: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wayland_client::protocol::wl_output::Event::Name { name } = event
            && let Some(entry) = state.outputs.get_mut(*idx)
        {
            entry.1 = Some(name);
        }
    }
}

impl Dispatch<WlShmPool, ()> for ScreencopyState {
    fn event(
        _: &mut Self,
        _: &WlShmPool,
        _: <WlShmPool as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlBuffer, ()> for ScreencopyState {
    fn event(
        _: &mut Self,
        _: &WlBuffer,
        _: <WlBuffer as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for ScreencopyState {
    fn event(
        state: &mut Self,
        _: &ZwlrScreencopyFrameV1,
        event: zwlr_screencopy_frame_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_screencopy_frame_v1::Event::Buffer {
                format,
                width,
                height,
                stride,
            } => {
                if let WEnum::Value(fmt) = format {
                    state.buffer_info = Some(BufferInfo {
                        format: fmt,
                        width,
                        height,
                        stride,
                    });
                }
            }
            zwlr_screencopy_frame_v1::Event::Flags { flags } => {
                if let WEnum::Value(f) = flags {
                    state.flags = f;
                }
            }
            zwlr_screencopy_frame_v1::Event::Ready { .. } => {
                state.status = CaptureStatus::Ready;
            }
            zwlr_screencopy_frame_v1::Event::Failed => {
                state.status = CaptureStatus::Failed;
            }
            _ => {}
        }
    }
}

fn create_shm_memfd(size: usize) -> Result<OwnedFd> {
    let name = CString::new("expd-screencopy").unwrap();
    let fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        bail!("memfd_create failed");
    }
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    file.set_len(size as u64)
        .context("failed to size screencopy memfd")?;
    Ok(file.into())
}

/// Capture the primary Wayland output via `wlr-screencopy-unstable-v1` and return `(width, height, bgra)`.
pub fn capture_screen_bgra() -> Result<(u32, u32, Vec<u8>)> {
    capture_output_raw(None, true, false)
}

/// Capture the primary Wayland output via `wlr-screencopy-unstable-v1` and return `(width, height, rgba)`.
pub fn capture_screen_rgba() -> Result<(u32, u32, Vec<u8>)> {
    capture_output_raw(None, false, true)
}

/// Capture a specific Wayland output by name (or first output if `None`) and return `(width, height, rgba)`.
pub fn capture_output_rgba(output_name: Option<&str>) -> Result<(u32, u32, Vec<u8>)> {
    capture_output_raw(output_name, false, true)
}

/// Capture a specific Wayland output by name with explicit cursor overlay control.
pub fn capture_output_rgba_ex(
    output_name: Option<&str>,
    overlay_cursor: bool,
) -> Result<(u32, u32, Vec<u8>)> {
    capture_output_raw(output_name, false, overlay_cursor)
}

fn capture_output_raw(output_name: Option<&str>, want_bgra: bool, overlay_cursor: bool) -> Result<(u32, u32, Vec<u8>)> {
    let conn = Connection::connect_to_env().context("failed to connect to Wayland")?;
    let mut eq = conn.new_event_queue::<ScreencopyState>();
    let qh = eq.handle();
    let _registry = conn.display().get_registry(&qh, ());

    let mut state = ScreencopyState {
        manager: None,
        shm: None,
        outputs: Vec::new(),
        buffer_info: None,
        flags: FrameFlags::empty(),
        status: CaptureStatus::Pending,
    };

    eq.roundtrip(&mut state)
        .context("Wayland registry roundtrip failed")?;
    // Second roundtrip delivers wl_output::Event::Name for every bound output
    eq.roundtrip(&mut state)
        .context("Wayland output info roundtrip failed")?;

    let manager = state
        .manager
        .clone()
        .ok_or_else(|| anyhow!("compositor does not expose zwlr_screencopy_manager_v1"))?;
    let shm = state
        .shm
        .clone()
        .ok_or_else(|| anyhow!("compositor does not expose wl_shm"))?;
    let target = output_name.filter(|s| !s.is_empty());
    let output = if let Some(want) = target {
        state
            .outputs
            .iter()
            .find(|(_, name)| name.as_deref() == Some(want))
            .or_else(|| state.outputs.first())
            .map(|(o, _)| o.clone())
    } else {
        state.outputs.first().map(|(o, _)| o.clone())
    }
    .ok_or_else(|| anyhow!("no wl_output available"))?;

    let frame = manager.capture_output(i32::from(overlay_cursor), &output, &qh, ());
    eq.roundtrip(&mut state)
        .context("screencopy buffer negotiation failed")?;

    let info = state
        .buffer_info
        .take()
        .ok_or_else(|| anyhow!("compositor did not advertise a shm buffer format"))?;

    let byte_len = (info.stride as usize) * (info.height as usize);
    let shm_fd = create_shm_memfd(byte_len)?;
    let pool = shm.create_pool(shm_fd.as_fd(), byte_len as i32, &qh, ());
    let buffer = pool.create_buffer(
        0,
        info.width as i32,
        info.height as i32,
        info.stride as i32,
        info.format,
        &qh,
        (),
    );

    frame.copy(&buffer);
    while matches!(state.status, CaptureStatus::Pending) {
        eq.blocking_dispatch(&mut state)
            .context("screencopy dispatch failed")?;
    }

    if !matches!(state.status, CaptureStatus::Ready) {
        frame.destroy();
        buffer.destroy();
        pool.destroy();
        bail!("screencopy frame failed");
    }

    // mmap and copy out into RGBA8
    let raw_ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            byte_len,
            libc::PROT_READ,
            libc::MAP_SHARED,
            std::os::fd::AsRawFd::as_raw_fd(&shm_fd),
            0,
        )
    };
    if raw_ptr == libc::MAP_FAILED {
        frame.destroy();
        buffer.destroy();
        pool.destroy();
        bail!("mmap screencopy buffer failed");
    }

    let y_invert = state.flags.contains(FrameFlags::YInvert);
    let src = unsafe { std::slice::from_raw_parts(raw_ptr as *const u8, byte_len) };
    let w = info.width as usize;
    let h = info.height as usize;
    let stride = info.stride as usize;
    let mut rgba = vec![0u8; w * h * 4];

    for y in 0..h {
        let src_y = if y_invert { h - 1 - y } else { y };
        let row = &src[src_y * stride..src_y * stride + w * 4];
        let dst = &mut rgba[y * w * 4..(y + 1) * w * 4];
        match (info.format, want_bgra) {
            (wl_shm::Format::Argb8888 | wl_shm::Format::Xrgb8888, true)
            | (wl_shm::Format::Abgr8888 | wl_shm::Format::Xbgr8888, false) => {
                // Direct copy — already in desired channel order!
                dst.copy_from_slice(row);
            }
            (wl_shm::Format::Argb8888 | wl_shm::Format::Xrgb8888, false)
            | (wl_shm::Format::Abgr8888 | wl_shm::Format::Xbgr8888, true) => {
                for i in 0..w {
                    dst[i * 4] = row[i * 4 + 2];
                    dst[i * 4 + 1] = row[i * 4 + 1];
                    dst[i * 4 + 2] = row[i * 4];
                    dst[i * 4 + 3] = 255;
                }
            }
            _ => {
                unsafe { libc::munmap(raw_ptr, byte_len) };
                frame.destroy();
                buffer.destroy();
                pool.destroy();
                bail!("unsupported shm pixel format: {:?}", info.format);
            }
        }
    }

    unsafe { libc::munmap(raw_ptr, byte_len) };
    frame.destroy();
    buffer.destroy();
    pool.destroy();

    Ok((info.width, info.height, rgba))
}

/// Capture a specific Wayland output by name (or first output if `None`) and write a PNG file.
pub fn capture_output_to_png(output_name: Option<&str>, output_path: &Path) -> Result<()> {
    let (width, height, rgba) = capture_output_rgba(output_name)?;
    if let Some(parent) = output_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    image::save_buffer(output_path, &rgba, width, height, image::ColorType::Rgba8)
        .with_context(|| format!("failed to save PNG {}", output_path.display()))?;
    Ok(())
}

/// Capture the primary Wayland output via `wlr-screencopy-unstable-v1` and write a PNG file.
pub fn capture_screen_to_png(output_path: &Path) -> Result<()> {
    capture_output_to_png(None, output_path)
}
