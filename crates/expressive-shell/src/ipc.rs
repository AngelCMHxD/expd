use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub enum IpcCommand {
    ToggleCalendar,
    ToggleMedia,
    ToggleKeyboard,
    ToggleNotifications,
    ToggleQs,
    ToggleLauncher,
    ToggleWallpapers,
    ToggleSession,
    ToggleDock,
    SetDockMode(String),
    TestNotification,
    CloseShade,
    Quit,
}

pub fn ipc_socket_path() -> PathBuf {
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(runtime).join("expressive-shell-v2.sock")
}

/// Send a one-shot CLI IPC command to a running `expressive-shell` instance.
pub fn send_cli_command(cmd: &str) -> anyhow::Result<String> {
    let path = ipc_socket_path();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let mut stream = UnixStream::connect(&path).await?;
        stream.write_all(format!("{cmd}\n").as_bytes()).await?;
        let mut line = String::new();
        let mut reader = BufReader::new(stream);
        reader.read_line(&mut line).await?;
        Ok(line.trim().to_string())
    })
}

/// Start the daemon-side Unix socket listener for low-latency IPC (`<1 ms`).
pub fn spawn_ipc_server(rt: &tokio::runtime::Handle) -> mpsc::UnboundedReceiver<IpcCommand> {
    let (tx, rx) = mpsc::unbounded_channel();
    let path = ipc_socket_path();

    rt.spawn(async move {
        let _ = std::fs::remove_file(&path);
        let Ok(listener) = UnixListener::bind(&path) else {
            tracing::warn!("Failed to bind IPC socket at {}", path.display());
            return;
        };

        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let tx = tx.clone();
            tokio::spawn(async move {
                let (read_half, mut write_half) = stream.into_split();
                let mut reader = BufReader::new(read_half);
                let mut line = String::new();
                if reader.read_line(&mut line).await.is_ok() {
                    let cmd = line.trim().to_lowercase();
                    let reply = match cmd.as_str() {
                        "toggle calendar" => {
                            let _ = tx.send(IpcCommand::ToggleCalendar);
                            "ok:calendar\n".to_string()
                        }
                        "toggle media" => {
                            let _ = tx.send(IpcCommand::ToggleMedia);
                            "ok:media\n".to_string()
                        }
                        "toggle keyboard" => {
                            let _ = tx.send(IpcCommand::ToggleKeyboard);
                            "ok:keyboard\n".to_string()
                        }
                        "toggle notifications" | "toggle notifs" => {
                            let _ = tx.send(IpcCommand::ToggleNotifications);
                            "ok:notifications\n".to_string()
                        }
                        "toggle qs" | "toggle quicksettings" => {
                            let _ = tx.send(IpcCommand::ToggleQs);
                            "ok:qs\n".to_string()
                        }
                        "toggle launcher" | "launcher" => {
                            let _ = tx.send(IpcCommand::ToggleLauncher);
                            "ok:launcher\n".to_string()
                        }
                        "toggle wallpapers" | "toggle wallpaper" | "wallpapers" => {
                            let _ = tx.send(IpcCommand::ToggleWallpapers);
                            "ok:wallpapers\n".to_string()
                        }
                        "toggle session" | "toggle power" | "session" => {
                            let _ = tx.send(IpcCommand::ToggleSession);
                            "ok:session\n".to_string()
                        }
                        "toggle dock" | "dock" => {
                            let _ = tx.send(IpcCommand::ToggleDock);
                            "ok:dock\n".to_string()
                        }
                        s if s.starts_with("dock-mode ") => {
                            let mode = s.trim_start_matches("dock-mode ").trim().to_string();
                            let _ = tx.send(IpcCommand::SetDockMode(mode.clone()));
                            format!("ok:dock-mode={mode}\n")
                        }
                        "test-notification" | "testnotification" => {
                            let _ = tx.send(IpcCommand::TestNotification);
                            "ok:sent\n".to_string()
                        }
                        "close" => {
                            let _ = tx.send(IpcCommand::CloseShade);
                            "ok:closed\n".to_string()
                        }
                        "stats" => {
                            let (pss, rss) = expressive_core::read_self_memory_mib();
                            format!("pss={pss:.1}MiB rss={rss:.1}MiB\n")
                        }
                        "quit" => {
                            let _ = tx.send(IpcCommand::Quit);
                            "ok:quitting\n".to_string()
                        }
                        _ => "err:unknown command (try: toggle calendar|media|keyboard|notifications|qs|launcher|wallpapers|session|dock | dock-mode popup|always|off | test-notification | stats | quit)\n".to_string(),
                    };
                    let _ = write_half.write_all(reply.as_bytes()).await;
                }
            });
        }
    });

    rx
}
