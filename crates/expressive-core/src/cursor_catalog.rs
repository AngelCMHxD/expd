//! Curated downloadable Xcursor catalog with safe local installation into `~/.local/share/icons/`.

use serde_json::{Value, json};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::info;

const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB safety cap

#[derive(Debug, Clone, Copy)]
pub enum ArchiveKind {
    Tar,
    Zip,
}

#[derive(Debug, Clone, Copy)]
pub struct CursorCatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub tone: &'static str,
    pub repo: &'static str,
    pub url: &'static str,
    pub archive_kind: ArchiveKind,
    pub expected_dir: &'static str,
}

pub const CURATED_CURSORS: &[CursorCatalogEntry] = &[
    CursorCatalogEntry {
        id: "Bibata-Modern-Classic",
        name: "Bibata Modern Classic",
        description: "Sharp rounded dark Material cursor",
        tone: "dark",
        repo: "ful1e5/Bibata_Cursor",
        url: "https://github.com/ful1e5/Bibata_Cursor/releases/download/v2.0.7/Bibata-Modern-Classic.tar.xz",
        archive_kind: ArchiveKind::Tar,
        expected_dir: "Bibata-Modern-Classic",
    },
    CursorCatalogEntry {
        id: "Bibata-Modern-Ice",
        name: "Bibata Modern Ice",
        description: "Crisp white Material cursor with dark outline",
        tone: "light",
        repo: "ful1e5/Bibata_Cursor",
        url: "https://github.com/ful1e5/Bibata_Cursor/releases/download/v2.0.7/Bibata-Modern-Ice.tar.xz",
        archive_kind: ArchiveKind::Tar,
        expected_dir: "Bibata-Modern-Ice",
    },
    CursorCatalogEntry {
        id: "phinger-cursors-dark",
        name: "Phinger Cursors Dark",
        description: "Minimal geometric dark cursor set",
        tone: "dark",
        repo: "phisch/phinger-cursors",
        url: "https://github.com/phisch/phinger-cursors/releases/download/v2.2/phinger-cursors-variants.tar.bz2",
        archive_kind: ArchiveKind::Tar,
        expected_dir: "phinger-cursors-dark",
    },
    CursorCatalogEntry {
        id: "phinger-cursors-light",
        name: "Phinger Cursors Light",
        description: "Minimal geometric light cursor set",
        tone: "light",
        repo: "phisch/phinger-cursors",
        url: "https://github.com/phisch/phinger-cursors/releases/download/v2.2/phinger-cursors-variants.tar.bz2",
        archive_kind: ArchiveKind::Tar,
        expected_dir: "phinger-cursors-light",
    },
    CursorCatalogEntry {
        id: "catppuccin-mocha-dark-cursors",
        name: "Catppuccin Mocha Dark",
        description: "Pastel-accented dark cursor matching Mocha palette",
        tone: "dark",
        repo: "catppuccin/cursors",
        url: "https://github.com/catppuccin/cursors/releases/download/v2.0.0/catppuccin-mocha-dark-cursors.zip",
        archive_kind: ArchiveKind::Zip,
        expected_dir: "catppuccin-mocha-dark-cursors",
    },
    CursorCatalogEntry {
        id: "macOS",
        name: "macOS Cursor",
        description: "Clean macOS-style Xcursor theme",
        tone: "dark",
        repo: "ful1e5/apple_cursor",
        url: "https://github.com/ful1e5/apple_cursor/releases/download/v2.0.1/macOS.tar.xz",
        archive_kind: ArchiveKind::Tar,
        expected_dir: "macOS",
    },
];

pub fn local_icons_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("/"))
        .join(".local/share/icons")
}

fn system_icon_dirs() -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    vec![
        home.join(".icons"),
        PathBuf::from("/usr/local/share/icons"),
        PathBuf::from("/usr/share/icons"),
    ]
}

pub fn validate_safe_id(id: &str) -> Result<&str, String> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." || trimmed == "default" {
        return Err("Invalid cursor theme identifier".into());
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.chars().any(|c| c.is_control()) {
        return Err("Invalid characters in cursor theme identifier".into());
    }
    Ok(trimmed)
}

pub fn has_valid_cursors_dir(theme_dir: &Path) -> bool {
    let cdir = theme_dir.join("cursors");
    let Ok(mut entries) = std::fs::read_dir(&cdir) else {
        return false;
    };
    entries.next().is_some()
}

pub fn is_installed_anywhere(id: &str) -> bool {
    if validate_safe_id(id).is_err() {
        return false;
    }
    if has_valid_cursors_dir(&local_icons_dir().join(id)) {
        return true;
    }
    system_icon_dirs()
        .iter()
        .any(|d| has_valid_cursors_dir(&d.join(id)))
}

fn has_bin(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|p| p.join(name).is_file()))
        .unwrap_or(false)
}

pub fn validate_archive_entry_path(raw: &str) -> Result<(), String> {
    let entry = raw.trim();
    if entry.is_empty() {
        return Ok(());
    }
    if entry.starts_with('/') || entry.starts_with('\\') || entry.contains('\\') {
        return Err(format!("Unsafe absolute or backslash path in archive: {entry}"));
    }
    for comp in Path::new(entry).components() {
        match comp {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Path traversal detected in archive entry: {entry}"));
            }
            Component::Normal(_) | Component::CurDir => {}
        }
    }
    Ok(())
}

fn verify_no_escaping_symlinks(root: &Path) -> Result<(), String> {
    let canon_root = std::fs::canonicalize(root)
        .map_err(|e| format!("Failed to canonicalize staging dir: {e}"))?;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir)
            .map_err(|e| format!("Failed to inspect extracted directory: {e}"))?;
        for entry in entries.flatten() {
            let p = entry.path();
            let meta = std::fs::symlink_metadata(&p)
                .map_err(|e| format!("Failed to stat extracted file: {e}"))?;
            if meta.file_type().is_symlink() {
                let target = std::fs::read_link(&p)
                    .map_err(|e| format!("Failed to read symlink: {e}"))?;
                if target.is_absolute() {
                    return Err(format!(
                        "Refusing archive with absolute symlink: {}",
                        p.display()
                    ));
                }
                if let Ok(resolved) = std::fs::canonicalize(&p)
                    && !resolved.starts_with(&canon_root)
                {
                    return Err(format!(
                        "Refusing archive with escaping symlink: {}",
                        p.display()
                    ));
                }
            } else if meta.file_type().is_dir() {
                stack.push(p);
            }
        }
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        let meta = std::fs::symlink_metadata(&src_path)?;
        if meta.file_type().is_symlink() {
            let target = std::fs::read_link(&src_path)?;
            std::os::unix::fs::symlink(target, &dst_path)?;
        } else if meta.file_type().is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else if meta.file_type().is_file() {
            std::fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

fn find_extracted_theme_dir(staging: &Path, expected_dir: &str) -> Result<PathBuf, String> {
    let direct = staging.join(expected_dir);
    if has_valid_cursors_dir(&direct) {
        return Ok(direct);
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut exact_ci: Option<PathBuf> = None;

    if let Ok(lvl1) = std::fs::read_dir(staging) {
        for e1 in lvl1.flatten() {
            let p1 = e1.path();
            if !p1.is_dir() {
                continue;
            }
            if has_valid_cursors_dir(&p1) {
                if p1
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(expected_dir))
                {
                    exact_ci = Some(p1.clone());
                }
                candidates.push(p1);
                continue;
            }
            if let Ok(lvl2) = std::fs::read_dir(&p1) {
                for e2 in lvl2.flatten() {
                    let p2 = e2.path();
                    if p2.is_dir() && has_valid_cursors_dir(&p2) {
                        if p2
                            .file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.eq_ignore_ascii_case(expected_dir))
                        {
                            exact_ci = Some(p2.clone());
                        }
                        candidates.push(p2);
                    }
                }
            }
        }
    }

    if let Some(found) = exact_ci {
        return Ok(found);
    }
    if candidates.len() == 1 {
        return Ok(candidates.remove(0));
    }
    if candidates.is_empty() {
        Err("Archive did not contain a valid cursor theme (missing cursors/ directory)".into())
    } else {
        Err(format!(
            "Archive did not contain expected theme directory '{expected_dir}'"
        ))
    }
}

fn extract_archive_safely(
    archive_path: &Path,
    kind: ArchiveKind,
    staging_dir: &Path,
) -> Result<(), String> {
    std::fs::create_dir_all(staging_dir)
        .map_err(|e| format!("Failed to create staging directory: {e}"))?;

    match kind {
        ArchiveKind::Tar => {
            if !has_bin("tar") && !has_bin("bsdtar") {
                return Err("Neither 'tar' nor 'bsdtar' is installed".into());
            }
            let tool = if has_bin("tar") { "tar" } else { "bsdtar" };
            let list = Command::new(tool)
                .arg("-tf")
                .arg(archive_path)
                .output()
                .map_err(|e| format!("Failed to inspect tar archive: {e}"))?;
            if !list.status.success() {
                let err = String::from_utf8_lossy(&list.stderr).trim().to_string();
                return Err(format!("Invalid tar archive: {err}"));
            }
            for line in String::from_utf8_lossy(&list.stdout).lines() {
                validate_archive_entry_path(line)?;
            }

            let out = Command::new(tool)
                .arg("-xf")
                .arg(archive_path)
                .arg("-C")
                .arg(staging_dir)
                .output()
                .map_err(|e| format!("Failed to extract tar archive: {e}"))?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(format!("Extraction failed: {err}"));
            }
        }
        ArchiveKind::Zip => {
            if has_bin("unzip") {
                let list = Command::new("unzip")
                    .arg("-Z1")
                    .arg(archive_path)
                    .output()
                    .map_err(|e| format!("Failed to inspect zip archive: {e}"))?;
                if !list.status.success() {
                    let err = String::from_utf8_lossy(&list.stderr).trim().to_string();
                    return Err(format!("Invalid zip archive: {err}"));
                }
                for line in String::from_utf8_lossy(&list.stdout).lines() {
                    validate_archive_entry_path(line)?;
                }

                let out = Command::new("unzip")
                    .arg("-q")
                    .arg(archive_path)
                    .arg("-d")
                    .arg(staging_dir)
                    .output()
                    .map_err(|e| format!("Failed to extract zip archive: {e}"))?;
                if !out.status.success() {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    return Err(format!("Zip extraction failed: {err}"));
                }
            } else if has_bin("bsdtar") {
                let list = Command::new("bsdtar")
                    .arg("-tf")
                    .arg(archive_path)
                    .output()
                    .map_err(|e| format!("Failed to inspect zip archive: {e}"))?;
                if !list.status.success() {
                    let err = String::from_utf8_lossy(&list.stderr).trim().to_string();
                    return Err(format!("Invalid zip archive: {err}"));
                }
                for line in String::from_utf8_lossy(&list.stdout).lines() {
                    validate_archive_entry_path(line)?;
                }

                let out = Command::new("bsdtar")
                    .arg("-xf")
                    .arg(archive_path)
                    .arg("-C")
                    .arg(staging_dir)
                    .output()
                    .map_err(|e| format!("Failed to extract zip archive: {e}"))?;
                if !out.status.success() {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    return Err(format!("Zip extraction failed: {err}"));
                }
            } else {
                return Err("Neither 'unzip' nor 'bsdtar' is installed to extract .zip cursors".into());
            }
        }
    }

    Ok(())
}

fn install_extracted_theme(
    src_theme_dir: &Path,
    dest_icons_dir: &Path,
    theme_id: &str,
) -> Result<(), String> {
    let safe_id = validate_safe_id(theme_id)?;
    if !has_valid_cursors_dir(src_theme_dir) {
        return Err("Extracted theme does not contain a valid cursors/ folder".into());
    }
    verify_no_escaping_symlinks(src_theme_dir)?;

    std::fs::create_dir_all(dest_icons_dir)
        .map_err(|e| format!("Failed to create {}: {e}", dest_icons_dir.display()))?;

    let uniq = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp_dest = dest_icons_dir.join(format!(".{safe_id}.tmp-{uniq}"));
    let final_dest = dest_icons_dir.join(safe_id);

    copy_dir_recursive(src_theme_dir, &tmp_dest)
        .map_err(|e| format!("Failed to stage cursor theme: {e}"))?;

    if final_dest.exists() || std::fs::symlink_metadata(&final_dest).is_ok() {
        let backup = dest_icons_dir.join(format!(".{safe_id}.bak-{uniq}"));
        if let Err(e) = std::fs::rename(&final_dest, &backup) {
            let _ = std::fs::remove_dir_all(&tmp_dest);
            return Err(format!("Failed to replace existing local theme: {e}"));
        }
        if let Err(e) = std::fs::rename(&tmp_dest, &final_dest) {
            let _ = std::fs::rename(&backup, &final_dest);
            let _ = std::fs::remove_dir_all(&tmp_dest);
            return Err(format!("Failed to finalize cursor install: {e}"));
        }
        let _ = std::fs::remove_dir_all(&backup);
    } else if let Err(e) = std::fs::rename(&tmp_dest, &final_dest) {
        let _ = std::fs::remove_dir_all(&tmp_dest);
        return Err(format!("Failed to move cursor theme into place: {e}"));
    }

    Ok(())
}

fn uninstall_local_in_dir(icons_dir: &Path, id: &str) -> Result<(), String> {
    let safe_id = validate_safe_id(id)?;
    let target = icons_dir.join(safe_id);
    let meta = std::fs::symlink_metadata(&target)
        .map_err(|_| format!("Cursor theme '{safe_id}' is not installed in {}", icons_dir.display()))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return Err("Refusing to remove non-directory or symlink path".into());
    }
    let canon_parent = std::fs::canonicalize(icons_dir)
        .map_err(|e| format!("Failed to verify local icons directory: {e}"))?;
    let canon_target = std::fs::canonicalize(&target)
        .map_err(|e| format!("Failed to verify cursor directory: {e}"))?;
    if !canon_target.starts_with(&canon_parent) || canon_target == canon_parent {
        return Err("Refusing to remove directory outside local icons folder".into());
    }
    std::fs::remove_dir_all(&canon_target)
        .map_err(|e| format!("Failed to remove cursor theme '{safe_id}': {e}"))?;
    Ok(())
}

pub fn build_catalog_snapshot(
    busy: bool,
    busy_id: &str,
    phase: &str,
    progress: f64,
    error: &str,
    revision: u64,
) -> Value {
    let local_dir = local_icons_dir();
    let sys_dirs = system_icon_dirs();

    let items: Vec<Value> = CURATED_CURSORS
        .iter()
        .map(|entry| {
            let installed_local = has_valid_cursors_dir(&local_dir.join(entry.id));
            let installed_system = sys_dirs
                .iter()
                .any(|d| has_valid_cursors_dir(&d.join(entry.id)));
            json!({
                "id": entry.id,
                "name": entry.name,
                "description": entry.description,
                "tone": entry.tone,
                "repo": entry.repo,
                "installed": installed_local || installed_system,
                "installedLocal": installed_local,
                "installedSystem": installed_system,
            })
        })
        .collect();

    json!({
        "busy": busy,
        "busyId": busy_id,
        "phase": phase,
        "progress": progress.clamp(0.0, 1.0),
        "error": error,
        "revision": revision,
        "localDir": local_dir.to_string_lossy().to_string(),
        "items": items,
    })
}

type Emit = Arc<dyn Fn(Value) + Send + Sync + 'static>;

pub struct CursorCatalogHandle {
    busy: AtomicBool,
    revision: AtomicU64,
    emit: Emit,
}

impl CursorCatalogHandle {
    pub fn new(emit: impl Fn(Value) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            busy: AtomicBool::new(false),
            revision: AtomicU64::new(1),
            emit: Arc::new(emit),
        })
    }

    pub fn snapshot(&self) -> Value {
        build_catalog_snapshot(
            self.busy.load(Ordering::Relaxed),
            "",
            "",
            0.0,
            "",
            self.revision.load(Ordering::Relaxed),
        )
    }

    pub fn emit_refresh(&self) {
        (self.emit)(self.snapshot());
    }

    pub fn install(self: &Arc<Self>, rt: &tokio::runtime::Handle, id: String) {
        let Some(entry) = CURATED_CURSORS.iter().copied().find(|e| e.id == id) else {
            let rev = self.revision.load(Ordering::Relaxed);
            (self.emit)(build_catalog_snapshot(
                false,
                "",
                "",
                0.0,
                &format!("Unknown cursor theme '{id}'"),
                rev,
            ));
            return;
        };

        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        let this = Arc::clone(self);
        rt.spawn(async move {
            let rev = this.revision.load(Ordering::Relaxed);
            (this.emit)(build_catalog_snapshot(
                true,
                entry.id,
                "downloading",
                0.0,
                "",
                rev,
            ));

            let res = download_and_install_entry(entry, |phase, progress| {
                let r = this.revision.load(Ordering::Relaxed);
                (this.emit)(build_catalog_snapshot(
                    true,
                    entry.id,
                    phase,
                    progress,
                    "",
                    r,
                ));
            })
            .await;

            this.busy.store(false, Ordering::SeqCst);
            match res {
                Ok(()) => {
                    let next_rev = this.revision.fetch_add(1, Ordering::SeqCst) + 1;
                    info!("cursor_catalog: installed '{}'", entry.id);
                    (this.emit)(build_catalog_snapshot(false, "", "", 0.0, "", next_rev));
                }
                Err(err) => {
                    let r = this.revision.load(Ordering::Relaxed);
                    (this.emit)(build_catalog_snapshot(false, "", "", 0.0, &err, r));
                }
            }
        });
    }

    pub fn uninstall(
        self: &Arc<Self>,
        rt: &tokio::runtime::Handle,
        id: String,
        on_done: impl FnOnce(String, bool) + Send + 'static,
    ) {
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        let this = Arc::clone(self);
        rt.spawn(async move {
            let rev = this.revision.load(Ordering::Relaxed);
            (this.emit)(build_catalog_snapshot(true, &id, "removing", 0.0, "", rev));

            let id_for_task = id.clone();
            let res = tokio::task::spawn_blocking(move || {
                uninstall_local_in_dir(&local_icons_dir(), &id_for_task)?;
                Ok::<bool, String>(is_installed_anywhere(&id_for_task))
            })
            .await
            .unwrap_or_else(|e| Err(format!("Task error: {e}")));

            this.busy.store(false, Ordering::SeqCst);
            match res {
                Ok(still_installed_elsewhere) => {
                    let next_rev = this.revision.fetch_add(1, Ordering::SeqCst) + 1;
                    info!("cursor_catalog: removed local theme '{id}'");
                    (this.emit)(build_catalog_snapshot(false, "", "", 0.0, "", next_rev));
                    on_done(id, still_installed_elsewhere);
                }
                Err(err) => {
                    let r = this.revision.load(Ordering::Relaxed);
                    (this.emit)(build_catalog_snapshot(false, "", "", 0.0, &err, r));
                }
            }
        });
    }
}

async fn download_and_install_entry(
    entry: CursorCatalogEntry,
    mut on_progress: impl FnMut(&str, f64),
) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent("expd-cursor-installer/1.0")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut resp = client
        .get(entry.url)
        .send()
        .await
        .map_err(|e| format!("Network download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download returned HTTP {}", resp.status().as_u16()));
    }

    let total_len = resp.content_length();
    if let Some(len) = total_len
        && len > MAX_ARCHIVE_BYTES
    {
        return Err("Archive exceeds 64 MiB safety limit".into());
    }

    let uniq = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let work_dir = std::env::temp_dir().join(format!("expd-cursor-dl-{}-{uniq}", entry.id));
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| format!("Failed to create temp directory: {e}"))?;

    let ext = match entry.archive_kind {
        ArchiveKind::Zip => "zip",
        ArchiveKind::Tar => {
            if entry.url.ends_with(".tar.bz2") {
                "tar.bz2"
            } else if entry.url.ends_with(".tar.gz") {
                "tar.gz"
            } else {
                "tar.xz"
            }
        }
    };
    let archive_path = work_dir.join(format!("archive.{ext}"));
    let staging_dir = work_dir.join("staging");

    let write_res: Result<(), String> = async {
        use std::io::Write;
        let mut file = std::fs::File::create(&archive_path)
            .map_err(|e| format!("Failed to create temp archive: {e}"))?;
        let mut downloaded: u64 = 0;
        let mut last_reported: f64 = -1.0;

        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("Download interrupted: {e}"))?
        {
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > MAX_ARCHIVE_BYTES {
                return Err("Archive exceeds 64 MiB safety limit".into());
            }
            file.write_all(&chunk)
                .map_err(|e| format!("Failed to write archive: {e}"))?;
            if let Some(tot) = total_len
                && tot > 0
            {
                let frac = (downloaded as f64 / tot as f64).clamp(0.0, 1.0);
                if frac - last_reported >= 0.04 || frac >= 0.99 {
                    last_reported = frac;
                    on_progress("downloading", frac);
                }
            }
        }
        Ok(())
    }
    .await;

    if let Err(err) = write_res {
        let _ = std::fs::remove_dir_all(&work_dir);
        return Err(err);
    }

    on_progress("extracting", 1.0);

    let archive_clone = archive_path.clone();
    let staging_clone = staging_dir.clone();
    let work_clone = work_dir.clone();
    let extract_res = tokio::task::spawn_blocking(move || {
        let res = (|| -> Result<(), String> {
            extract_archive_safely(&archive_clone, entry.archive_kind, &staging_clone)?;
            let found = find_extracted_theme_dir(&staging_clone, entry.expected_dir)?;
            install_extracted_theme(&found, &local_icons_dir(), entry.id)?;
            Ok(())
        })();
        let _ = std::fs::remove_dir_all(&work_clone);
        res
    })
    .await
    .unwrap_or_else(|e| Err(format!("Extract task error: {e}")));

    extract_res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_path_validation_blocks_traversal_and_absolute_paths() {
        assert!(validate_archive_entry_path("Bibata-Modern-Classic/cursors/left_ptr").is_ok());
        assert!(validate_archive_entry_path("./phinger-cursors-dark/index.theme").is_ok());
        assert!(validate_archive_entry_path("/etc/passwd").is_err());
        assert!(validate_archive_entry_path("../outside/file").is_err());
        assert!(validate_archive_entry_path("theme/../../escape").is_err());
        assert!(validate_archive_entry_path("foo\\bar").is_err());
    }

    #[test]
    fn safe_id_validation_rejects_bad_ids() {
        assert!(validate_safe_id("Bibata-Modern-Classic").is_ok());
        assert!(validate_safe_id("macOS").is_ok());
        assert!(validate_safe_id("").is_err());
        assert!(validate_safe_id("default").is_err());
        assert!(validate_safe_id("..").is_err());
        assert!(validate_safe_id("a/b").is_err());
    }

    #[test]
    fn install_and_uninstall_local_theme_roundtrip() {
        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("expd-cursor-cat-test-{uniq}"));
        let src = base.join("staging/MyCursor");
        let icons = base.join("icons");
        std::fs::create_dir_all(src.join("cursors")).unwrap();
        std::fs::write(src.join("cursors/left_ptr"), b"xcur").unwrap();
        std::fs::write(src.join("index.theme"), "[Icon Theme]\nName=My Cursor\n").unwrap();

        install_extracted_theme(&src, &icons, "MyCursor").expect("install ok");
        assert!(has_valid_cursors_dir(&icons.join("MyCursor")));

        uninstall_local_in_dir(&icons, "MyCursor").expect("uninstall ok");
        assert!(!icons.join("MyCursor").exists());
        assert!(uninstall_local_in_dir(&icons, "MyCursor").is_err());

        let _ = std::fs::remove_dir_all(&base);
    }
}
