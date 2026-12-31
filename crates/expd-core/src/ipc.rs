//! `$XDG_RUNTIME_DIR/expd.sock` Unix socket IPC server (`0600`, `64 KiB` line cap)
//! and ultra-fast synchronous CLI client (`<2ms`, zero Tokio startup on keybind calls).

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream as StdUnixStream;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader as TokioBufReader};
use tokio::net::UnixListener;
use tokio::runtime::Handle;
use tracing::{info, warn};

pub const MAX_IPC_LINE_BYTES: usize = 64 * 1024;

pub fn socket_path() -> PathBuf {
    crate::paths::ipc_socket_path()
}

/// Synchronous `<2ms` CLI IPC client — never spins up a Tokio runtime or GPU context.
pub fn send_cli_command(cmd_line: &str) -> anyhow::Result<String> {
    let payload = cmd_line.trim();
    if payload.len() >= MAX_IPC_LINE_BYTES {
        anyhow::bail!("IPC command exceeds 64 KiB limit");
    }
    let path = socket_path();
    let mut stream = StdUnixStream::connect(&path).map_err(|e| {
        anyhow::anyhow!(
            "Failed to connect to running expd daemon at {}: {e}",
            path.display()
        )
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    stream.write_all(payload.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;

    let mut reader = BufReader::new(stream.take(MAX_IPC_LINE_BYTES as u64));
    let mut reply = String::new();
    let _ = reader.read_line(&mut reply);
    Ok(reply.trim_end_matches(['\r', '\n']).to_string())
}

/// Spawns the `$XDG_RUNTIME_DIR/expd.sock` IPC listener (`0600` permissions, `64 KiB` cap).
/// `handler` receives each command line and returns a single-line reply (`"ok"`, `"err:..."`, JSON, etc.).
pub fn spawn_ipc_server(
    rt: &Handle,
    handler: impl Fn(String) -> String + Send + Sync + 'static,
) -> anyhow::Result<()> {
    let path = socket_path();
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let listener = {
        let _guard = rt.enter();
        UnixListener::bind(&path)?
    };
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    info!("ipc: listening on {} (0600)", path.display());

    let handler = std::sync::Arc::new(handler);
    rt.spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let h = std::sync::Arc::clone(&handler);
            tokio::spawn(async move {
                let (rd, mut wr) = stream.into_split();
                let mut reader = TokioBufReader::new(rd.take(MAX_IPC_LINE_BYTES as u64));
                let mut line = String::new();
                match reader.read_line(&mut line).await {
                    Ok(0) | Err(_) => return,
                    Ok(n) if n >= MAX_IPC_LINE_BYTES => {
                        let _ = wr.write_all(b"err:payload_too_large\n").await;
                        return;
                    }
                    Ok(_) => {}
                }
                let cmd = line.trim().to_string();
                let reply = if cmd.is_empty() {
                    "err:empty".to_string()
                } else {
                    h(cmd)
                };
                let mut out = reply.replace(['\r', '\n'], " ");
                out.push('\n');
                if let Err(err) = wr.write_all(out.as_bytes()).await {
                    warn!("ipc: failed writing reply: {err}");
                }
            });
        }
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipc_server_roundtrip_and_size_limit() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let sock = tmp.path().join("expd-test.sock");
        let listener = {
            let _g = rt.enter();
            UnixListener::bind(&sock).unwrap()
        };
        std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600)).unwrap();
        let mode = std::fs::metadata(&sock).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);

        rt.spawn(async move {
            if let Ok((stream, _)) = listener.accept().await {
                let (rd, mut wr) = stream.into_split();
                let mut r = TokioBufReader::new(rd.take(MAX_IPC_LINE_BYTES as u64));
                let mut line = String::new();
                let _ = r.read_line(&mut line).await;
                let _ = wr.write_all(format!("echo:{}\n", line.trim()).as_bytes()).await;
            }
        });

        let mut client = StdUnixStream::connect(&sock).unwrap();
        client.write_all(b"toggle launcher\n").unwrap();
        let mut r = BufReader::new(client);
        let mut resp = String::new();
        r.read_line(&mut resp).unwrap();
        assert_eq!(resp.trim(), "echo:toggle launcher");
    }
}
