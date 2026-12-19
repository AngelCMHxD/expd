use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

const MAGIC: &[u8; 4] = b"EWTH";

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn malloc_trim(pad: usize) -> i32;
    fn mallopt(param: i32, value: i32) -> i32;
}

/// Cap glibc per-thread malloc arenas and tighten trim threshold before Tokio/GTK spawn threads.
pub fn configure_allocator() {
    #[cfg(target_os = "linux")]
    unsafe {
        const M_TRIM_THRESHOLD: i32 = -1;
        const M_ARENA_MAX: i32 = -8;
        let _ = mallopt(M_ARENA_MAX, 2);
        let _ = mallopt(M_TRIM_THRESHOLD, 128 * 1024);
    }
}

/// Ask glibc to return freed heap pages back to the kernel immediately.
pub fn trim_heap() {
    #[cfg(target_os = "linux")]
    unsafe {
        let _ = malloc_trim(0);
    }
}

fn cache_dir() -> PathBuf {
    let base = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
            PathBuf::from(home).join(".cache")
        });
    base.join("expressive-shell").join("thumbs")
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

pub fn cache_path_for(src: &str, max_w: i32, max_h: i32) -> PathBuf {
    let (len, mtime) = fs::metadata(src)
        .map(|m| {
            let mt = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (m.len(), mt)
        })
        .unwrap_or((0, 0));
    let key = format!("{src}|{len}|{mtime}|{max_w}x{max_h}");
    let hash = fnv1a_64(key.as_bytes());
    cache_dir().join(format!("{hash:016x}.ewth"))
}

fn read_ewth(path: &Path) -> Option<(i32, i32, Vec<u8>)> {
    let data = fs::read(path).ok()?;
    if data.len() < 12 || &data[0..4] != MAGIC {
        return None;
    }
    let w = u32::from_le_bytes(data[4..8].try_into().ok()?) as i32;
    let h = u32::from_le_bytes(data[8..12].try_into().ok()?) as i32;
    if w <= 0 || h <= 0 || w > 4096 || h > 4096 {
        return None;
    }
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    if data.len() != 12 + expected {
        return None;
    }
    Some((w, h, data[12..].to_vec()))
}

/// Non-blocking disk cache hit check — never spawns a child process.
pub fn read_cached_rgba(src: &str, max_w: i32, max_h: i32) -> Option<(i32, i32, Vec<u8>)> {
    let dst = cache_path_for(src, max_w, max_h);
    read_ewth(&dst)
}

/// Populate a `gtk4::Image` from the disk thumbnail cache immediately if warm,
/// or generate it off the GTK main thread via Tokio `spawn_blocking` without ever freezing UI.
pub fn populate_image_async(
    img: &gtk4::Image,
    src: String,
    max_w: i32,
    max_h: i32,
    rt: &tokio::runtime::Handle,
) {
    if let Some((w, h, rgba)) = read_cached_rgba(&src, max_w, max_h) {
        let bytes = glib::Bytes::from_owned(rgba);
        let tex = gdk::MemoryTexture::new(
            w,
            h,
            gdk::MemoryFormat::R8g8b8a8,
            &bytes,
            (w as usize) * 4,
        );
        img.set_paintable(Some(&tex));
        return;
    }

    let weak_img = img.downgrade();
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<(i32, i32, Vec<u8>)>>();
    rt.spawn_blocking(move || {
        let res = load_or_generate_rgba(&src, max_w, max_h);
        let _ = tx.send(res);
    });
    glib::spawn_future_local(async move {
        if let Ok(Some((w, h, rgba))) = rx.await
            && let Some(img) = weak_img.upgrade()
        {
            let bytes = glib::Bytes::from_owned(rgba);
            let tex = gdk::MemoryTexture::new(
                w,
                h,
                gdk::MemoryFormat::R8g8b8a8,
                &bytes,
                (w as usize) * 4,
            );
            img.set_paintable(Some(&tex));
        }
    });
}

/// Fast-path disk read if already cached; otherwise spawns a short-lived self child
/// (`expressive-shell --make-thumb`) so heavy image decoders (`libglycin`/`libwebp`/`libpng`)
/// and 4K/8K decode buffers NEVER pollute the long-running shell daemon's RAM.
pub fn load_or_generate_rgba(src: &str, max_w: i32, max_h: i32) -> Option<(i32, i32, Vec<u8>)> {
    let dst = cache_path_for(src, max_w, max_h);
    if let Some(hit) = read_ewth(&dst) {
        return Some(hit);
    }

    if let Some(parent) = dst.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let exe = std::env::current_exe().ok()?;
    let status = Command::new(exe)
        .args([
            "--make-thumb",
            src,
            &dst.to_string_lossy(),
            &max_w.to_string(),
            &max_h.to_string(),
        ])
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    read_ewth(&dst)
}

/// Child-process entrypoint (`--make-thumb <src> <dst> <max_w> <max_h>`).
/// Decodes any gdk-pixbuf-supported format (PNG, JPEG, GIF, animated WebP, SVG, AVIF),
/// scales to fit within `max_w × max_h`, writes a compact `.ewth` RGBA cache file atomically,
/// and exits so the OS immediately reclaims 100% of decoder memory.
pub fn run_cli_make_thumb(src: &str, dst: &str, max_w: i32, max_h: i32) -> anyhow::Result<()> {
    let pb = gtk4::gdk_pixbuf::Pixbuf::from_file_at_scale(src, max_w, max_h, true)?;
    let pb_alpha = if pb.has_alpha() {
        pb
    } else {
        pb.add_alpha(false, 0, 0, 0)?
    };
    let w = pb_alpha.width();
    let h = pb_alpha.height();
    let stride = pb_alpha.rowstride() as usize;
    let pixels = unsafe { pb_alpha.pixels() };
    let row_bytes = (w as usize) * 4;

    let mut out = Vec::with_capacity(12 + row_bytes * (h as usize));
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(w as u32).to_le_bytes());
    out.extend_from_slice(&(h as u32).to_le_bytes());
    for y in 0..(h as usize) {
        let off = y * stride;
        if off + row_bytes <= pixels.len() {
            out.extend_from_slice(&pixels[off..off + row_bytes]);
        } else {
            out.resize(out.len() + row_bytes, 0);
        }
    }

    let dst_path = Path::new(dst);
    if let Some(parent) = dst_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = dst_path.with_extension(format!("tmp.{}", std::process::id()));
    fs::write(&tmp, &out)?;
    fs::rename(&tmp, dst_path)?;
    Ok(())
}
