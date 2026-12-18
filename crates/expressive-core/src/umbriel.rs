use serde::Deserialize;
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::watch;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Workspace {
    pub id: String,
    pub index: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub occupied: bool,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default)]
    pub window_count: i32,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct WindowInfo {
    pub id: String,
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub workspace: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub scratchpad: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UmbrielState {
    pub workspaces: Vec<Workspace>,
    pub windows: Vec<WindowInfo>,
}

#[derive(Deserialize)]
struct SubscribeEnvelope {
    event: String,
    data: serde_json::Value,
}

pub fn socket_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("UMBRIEL_SOCKET")
        && !path.is_empty()
    {
        return Some(PathBuf::from(path));
    }
    let runtime = std::env::var("XDG_RUNTIME_DIR").ok()?;
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    Some(PathBuf::from(runtime).join(format!("umbriel-{display}.sock")))
}

/// Spawn a native async subscriber directly on `$UMBRIEL_SOCKET` (zero `umbriel` CLI forks).
pub fn spawn_umbriel_watcher(rt: &tokio::runtime::Handle) -> watch::Receiver<UmbrielState> {
    let (tx, rx) = watch::channel(UmbrielState::default());

    rt.spawn(async move {
        loop {
            let Some(path) = socket_path() else {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                continue;
            };

            match UnixStream::connect(&path).await {
                Ok(mut stream) => {
                    let sub_req = "{\"cmd\":\"subscribe\",\"events\":[\"workspaces\",\"windows\"]}\n";
                    if let Err(err) = stream.write_all(sub_req.as_bytes()).await {
                        tracing::warn!("Umbriel subscribe write failed: {err}");
                        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                        continue;
                    }
                    let mut lines = BufReader::new(stream).lines();
                    let mut state = UmbrielState::default();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        if let Ok(env) = serde_json::from_str::<SubscribeEnvelope>(trimmed) {
                            match env.event.as_str() {
                                "workspaces" => {
                                    if let Ok(ws) = serde_json::from_value::<Vec<Workspace>>(env.data)
                                    {
                                        state.workspaces = ws;
                                        let _ = tx.send(state.clone());
                                    }
                                }
                                "windows" => {
                                    if let Ok(wins) =
                                        serde_json::from_value::<Vec<WindowInfo>>(env.data)
                                    {
                                        state.windows = wins;
                                        let _ = tx.send(state.clone());
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                Err(err) => {
                    tracing::debug!("Umbriel socket connect failed ({}): {err}", path.display());
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        }
    });

    rx
}

/// Send an Umbriel compositor action directly over `$UMBRIEL_SOCKET`.
pub async fn send_action(action: &str) -> anyhow::Result<()> {
    let path = socket_path().ok_or_else(|| anyhow::anyhow!("UMBRIEL_SOCKET not set"))?;
    let mut stream = UnixStream::connect(&path).await?;
    let payload = serde_json::json!({
        "cmd": "action",
        "action": action,
    });
    let mut line = payload.to_string();
    line.push('\n');
    stream.write_all(line.as_bytes()).await?;
    let mut resp = String::new();
    let mut reader = BufReader::new(stream);
    let _ = reader.read_line(&mut resp).await;
    Ok(())
}
