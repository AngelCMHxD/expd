//! Rotating runtime log file (`$XDG_STATE_HOME/expd/expd.log`, 2 MiB cap, 2 runs)
//! and panic crash-log hook (`$XDG_STATE_HOME/expd/last-crash.log`).

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024; // 2 MiB cap

struct RotatingFileInner {
    path: PathBuf,
    file: Option<File>,
    written: u64,
}

impl RotatingFileInner {
    fn open_fresh(path: PathBuf) -> Self {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // Keep last 2 runs: rotate existing `expd.log` -> `expd.log.1` on boot.
        if path.is_file() {
            let prev = path.with_extension("log.1");
            let _ = std::fs::rename(&path, &prev);
        }
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)
            .ok();
        Self {
            path,
            file,
            written: 0,
        }
    }

    fn rotate_if_needed(&mut self, incoming: usize) {
        if self.written.saturating_add(incoming as u64) <= MAX_LOG_BYTES {
            return;
        }
        self.file = None;
        let prev = self.path.with_extension("log.1");
        let _ = std::fs::rename(&self.path, &prev);
        self.file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.path)
            .ok();
        self.written = 0;
    }
}

#[derive(Clone)]
struct TeeLogWriter {
    file: Arc<Mutex<RotatingFileInner>>,
}

struct TeeGuard {
    file: Arc<Mutex<RotatingFileInner>>,
}

impl Write for TeeGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // SIGPIPE-safe stderr write (silently ignore BrokenPipe when launched headless).
        let _ = io::stderr().write_all(buf);
        if let Ok(mut g) = self.file.lock() {
            g.rotate_if_needed(buf.len());
            if let Some(f) = g.file.as_mut() {
                if f.write_all(buf).is_ok() {
                    g.written = g.written.saturating_add(buf.len() as u64);
                }
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stderr().flush();
        if let Ok(mut g) = self.file.lock()
            && let Some(f) = g.file.as_mut()
        {
            let _ = f.flush();
        }
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for TeeLogWriter {
    type Writer = TeeGuard;

    fn make_writer(&'a self) -> Self::Writer {
        TeeGuard {
            file: Arc::clone(&self.file),
        }
    }
}

/// Initialize tracing (stderr + rotating `$XDG_STATE_HOME/expd/expd.log`) and install
/// a panic hook writing `$XDG_STATE_HOME/expd/last-crash.log`.
pub fn init_logging() {
    let log_path = crate::paths::log_file_path();
    let writer = TeeLogWriter {
        file: Arc::new(Mutex::new(RotatingFileInner::open_fresh(log_path))),
    };

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            "info,wgpu=warn,wgpu_core=warn,wgpu_hal=error,naga=warn,iced_wgpu=warn,iced_winit=warn,usvg=error,zbus=warn",
        )
    });

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_target(true)
        .with_writer(writer)
        .try_init();

    install_crash_hook();
}

fn install_crash_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("<unnamed>");
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown>".to_string());
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("<non-string panic payload>");
        let bt = std::backtrace::Backtrace::force_capture();
        let report = format!(
            "expd v{} crash report\ntime: {ts}\nthread: {thread_name}\nlocation: {loc}\nmessage: {msg}\n\nbacktrace:\n{bt}\n",
            env!("CARGO_PKG_VERSION")
        );
        let crash_path = crate::paths::crash_log_path();
        if let Some(parent) = crash_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&crash_path, &report);
        prev(info);
    }));
}

/// Read the tail of the current runtime log (for `Settings -> System -> View/Copy Logs`).
pub fn read_recent_log(max_bytes: usize) -> String {
    read_tail(&crate::paths::log_file_path(), max_bytes)
}

/// Read the last recorded crash report, if any.
pub fn read_crash_log() -> Option<String> {
    std::fs::read_to_string(crate::paths::crash_log_path())
        .ok()
        .filter(|s| !s.trim().is_empty())
}

fn read_tail(path: &std::path::Path, max_bytes: usize) -> String {
    let Ok(bytes) = std::fs::read(path) else {
        return String::new();
    };
    if bytes.len() <= max_bytes {
        String::from_utf8_lossy(&bytes).into_owned()
    } else {
        let slice = &bytes[bytes.len() - max_bytes..];
        String::from_utf8_lossy(slice).into_owned()
    }
}
