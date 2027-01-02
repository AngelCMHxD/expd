mod app;
mod cli;
mod instance;
mod platform;
mod views;

use cli::{CliAction, handle_cli};
use instance::{InstanceLock, init_process_hygiene};
use std::time::Duration;

fn main() {
    init_process_hygiene();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let (side_by_side, replace) = match handle_cli(&args) {
        CliAction::Exit(code) => std::process::exit(code),
        CliAction::RunDaemon {
            side_by_side,
            replace,
        } => (side_by_side, replace),
    };

    expd_core::logging::init_logging();

    let _instance_lock = if side_by_side {
        None
    } else if replace {
        match InstanceLock::acquire_replacing(Duration::from_secs(5)) {
            Some(lock) => Some(lock),
            None => {
                eprintln!("expd: timed out waiting for previous instance to exit");
                std::process::exit(1);
            }
        }
    } else {
        match InstanceLock::try_acquire() {
            Some(lock) => Some(lock),
            None => {
                eprintln!("expd: another instance is already running (use `expd --replace` or `--side-by-side`)");
                std::process::exit(1);
            }
        }
    };

    // Wayland `iced_winit` already paces each surface to VBlank via `wl_surface::frame()`.
    // Defaulting wgpu to `no_vsync` (`AutoNoVsync` -> `Mailbox` on Mesa/RADV, graceful fallback
    // otherwise) prevents multi-surface `Fifo` VSync serialization stalls when 4+ layer surfaces
    // (wallpaper, topbar, dock, overlay) redraw during animations.
    if std::env::var_os("ICED_PRESENT_MODE").is_none() {
        // SAFETY: called at process startup on the main thread before spawning worker threads.
        unsafe {
            std::env::set_var("ICED_PRESENT_MODE", "no_vsync");
        }
    }

    if let Err(err) = app::run_daemon(side_by_side) {
        tracing::error!("expd daemon exited with error: {err:#}");
        std::process::exit(1);
    }
}
