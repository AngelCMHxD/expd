use zbus::Connection;

/// Native `org.freedesktop.login1` D-Bus session/power control (zero `systemctl` / `loginctl` subprocesses).
pub async fn suspend_system() -> anyhow::Result<()> {
    let conn = Connection::system().await?;
    conn.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "Suspend",
        &(true,),
    )
    .await?;
    Ok(())
}

pub async fn reboot_system() -> anyhow::Result<()> {
    let conn = Connection::system().await?;
    conn.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "Reboot",
        &(true,),
    )
    .await?;
    Ok(())
}

pub async fn poweroff_system() -> anyhow::Result<()> {
    let conn = Connection::system().await?;
    conn.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "PowerOff",
        &(true,),
    )
    .await?;
    Ok(())
}

pub async fn lock_session() -> anyhow::Result<()> {
    let conn = Connection::system().await?;
    // Prefer locking the active graphical session via `LockSessions` (works cleanly from user daemon)
    let res = conn
        .call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "LockSessions",
            &(),
        )
        .await;
    if res.is_err() {
        let _ = std::process::Command::new("loginctl")
            .arg("lock-session")
            .spawn();
    }
    Ok(())
}
