//! Curated downloadable Xcursor catalog with pinned SHA-256 verification and safe
//! pure-Rust extraction into `~/.local/share/icons/`.

use bzip2::read::BzDecoder;
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Seek};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::info;
use xz2::read::XzDecoder;

const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB compressed cap
const MAX_UNCOMPRESSED_BYTES: u64 = 128 * 1024 * 1024; // 128 MiB uncompressed cap
const MAX_ARCHIVE_ENTRIES: usize = 2_000;
const MANAGED_MARKER: &str = ".expd-managed";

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
    pub sha256: &'static str,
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
        sha256: "7d3495864e5bbef02f5e77de760b2905903b63c71495a78ef6306d19a3b556d8",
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
        sha256: "a68cae60c4dc706350e194ebc91c5fe48bc7bc9d59e119555834a2a7ee5078ef",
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
        sha256: "46d4cfc30a38c19cada3339027b5a78f7b0bf74f3220eba7001c4fdd9d5a6e56",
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
        sha256: "46d4cfc30a38c19cada3339027b5a78f7b0bf74f3220eba7001c4fdd9d5a6e56",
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
        sha256: "a4d976491bdb1b1311b2de88327cad3f1c66c2d9da896e0c56362a660c802585",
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
        sha256: "9c6e5e13b068ce51a9e90a9abd6ce232ec7d25d4ceb05aa8ac76efbb99c76762",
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
    if trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.chars().any(|c| c.is_control())
    {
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

fn to_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn verify_sha256_hex(actual_hex: &str, expected_hex: &str) -> Result<(), String> {
    if !actual_hex.eq_ignore_ascii_case(expected_hex) {
        return Err(format!(
            "SHA-256 checksum mismatch (expected {expected_hex}, got {actual_hex})"
        ));
    }
    Ok(())
}

pub fn validate_archive_entry_path(raw: &str) -> Result<PathBuf, String> {
    if raw.contains('\0') {
        return Err("NUL byte in archive entry path".into());
    }
    let entry = raw.trim();
    if entry.is_empty() {
        return Ok(PathBuf::new());
    }
    if entry.starts_with('/') || entry.starts_with('\\') || entry.contains('\\') {
        return Err(format!("Unsafe absolute or backslash path in archive: {entry}"));
    }
    let mut clean = PathBuf::new();
    for comp in Path::new(entry).components() {
        match comp {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Path traversal detected in archive entry: {entry}"));
            }
            Component::CurDir => {}
            Component::Normal(part) => clean.push(part),
        }
    }
    Ok(clean)
}

fn validate_symlink_target_lexical(entry_rel: &Path, target: &Path) -> Result<(), String> {
    let raw = target.to_string_lossy();
    if raw.contains('\0') || raw.contains('\\') {
        return Err(format!("Unsafe symlink target in archive: {raw}"));
    }
    if target.is_absolute() {
        return Err(format!("Refusing archive with absolute symlink: {raw}"));
    }
    let mut depth: Vec<std::ffi::OsString> = Vec::new();
    if let Some(parent) = entry_rel.parent() {
        for c in parent.components() {
            if let Component::Normal(s) = c {
                depth.push(s.to_os_string());
            }
        }
    }
    for c in target.components() {
        match c {
            Component::CurDir => {}
            Component::Normal(s) => depth.push(s.to_os_string()),
            Component::ParentDir => {
                if depth.pop().is_none() {
                    return Err(format!(
                        "Refusing archive with escaping/dangling symlink '{}' -> '{raw}'",
                        entry_rel.display()
                    ));
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Refusing archive with absolute symlink: {raw}"));
            }
        }
    }
    Ok(())
}

fn check_no_symlink_ancestors(root: &Path, rel: &Path) -> Result<(), String> {
    let mut cur = root.to_path_buf();
    let mut comps = rel.components().peekable();
    while let Some(c) = comps.next() {
        if comps.peek().is_none() {
            break;
        }
        if let Component::Normal(part) = c {
            cur.push(part);
            if let Ok(meta) = std::fs::symlink_metadata(&cur)
                && meta.file_type().is_symlink()
            {
                return Err(format!(
                    "Refusing archive write through symlink ancestor: {}",
                    cur.display()
                ));
            }
        }
    }
    Ok(())
}

fn ensure_parent_dir_safe(root: &Path, rel: &Path) -> Result<PathBuf, String> {
    check_no_symlink_ancestors(root, rel)?;
    let full = root.join(rel);
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
    }
    Ok(full)
}

fn copy_capped<R: Read>(
    reader: R,
    dest_path: &Path,
    total_written: &mut u64,
    max_total: u64,
) -> Result<(), String> {
    let remaining = max_total.saturating_sub(*total_written);
    if remaining == 0 {
        return Err("Archive exceeds uncompressed size limit".into());
    }
    let mut limited = reader.take(remaining.saturating_add(1));
    let mut out = std::fs::File::create(dest_path)
        .map_err(|e| format!("Failed to create file {}: {e}", dest_path.display()))?;
    let copied = io::copy(&mut limited, &mut out)
        .map_err(|e| format!("Failed to extract file {}: {e}", dest_path.display()))?;
    if copied > remaining {
        let _ = std::fs::remove_file(dest_path);
        return Err("Archive exceeds uncompressed size limit".into());
    }
    *total_written = total_written.saturating_add(copied);
    Ok(())
}

fn extract_tar_reader_with_limits<R: Read>(
    reader: R,
    staging_dir: &Path,
    max_uncompressed: u64,
    max_entries: usize,
) -> Result<(), String> {
    let mut archive = tar::Archive::new(reader);
    let entries = archive
        .entries()
        .map_err(|e| format!("Failed to read tar archive: {e}"))?;

    let mut count = 0usize;
    let mut total_written = 0u64;

    for entry_res in entries {
        count += 1;
        if count > max_entries {
            return Err("Archive exceeds maximum entry count".into());
        }
        let mut entry = entry_res.map_err(|e| format!("Corrupt tar entry: {e}"))?;
        let raw_path = entry
            .path()
            .map_err(|e| format!("Invalid tar entry path: {e}"))?
            .to_string_lossy()
            .into_owned();
        let rel = validate_archive_entry_path(&raw_path)?;
        if rel.as_os_str().is_empty() {
            continue;
        }

        let etype = entry.header().entry_type();
        match etype {
            tar::EntryType::Directory => {
                check_no_symlink_ancestors(staging_dir, &rel)?;
                let full = staging_dir.join(&rel);
                if let Ok(meta) = std::fs::symlink_metadata(&full)
                    && meta.file_type().is_symlink()
                {
                    return Err("Archive tried to replace symlink with directory".into());
                }
                std::fs::create_dir_all(&full)
                    .map_err(|e| format!("Failed to create dir {}: {e}", full.display()))?;
            }
            tar::EntryType::Regular | tar::EntryType::Continuous => {
                let declared = entry.header().size().unwrap_or(0);
                if total_written.saturating_add(declared) > max_uncompressed {
                    return Err("Archive exceeds uncompressed size limit".into());
                }
                let full = ensure_parent_dir_safe(staging_dir, &rel)?;
                if let Ok(meta) = std::fs::symlink_metadata(&full)
                    && meta.file_type().is_symlink()
                {
                    return Err("Archive tried to write through existing symlink".into());
                }
                copy_capped(&mut entry, &full, &mut total_written, max_uncompressed)?;
            }
            tar::EntryType::Symlink => {
                let target = entry
                    .link_name()
                    .map_err(|e| format!("Invalid symlink target: {e}"))?
                    .ok_or_else(|| "Missing symlink target in archive".to_string())?;
                validate_symlink_target_lexical(&rel, &target)?;
                let full = ensure_parent_dir_safe(staging_dir, &rel)?;
                if std::fs::symlink_metadata(&full).is_ok() {
                    let _ = std::fs::remove_file(&full);
                }
                std::os::unix::fs::symlink(&target, &full)
                    .map_err(|e| format!("Failed to create symlink {}: {e}", full.display()))?;
            }
            tar::EntryType::Link => {
                return Err("Refusing archive containing hardlink entry".into());
            }
            tar::EntryType::Char | tar::EntryType::Block | tar::EntryType::Fifo => {
                return Err("Refusing archive containing device or FIFO entry".into());
            }
            _ => {
                // Ignore PAX/GNU metadata headers handled internally by tar crate
            }
        }
    }
    Ok(())
}

fn extract_zip_reader_with_limits<R: Read + Seek>(
    reader: R,
    staging_dir: &Path,
    max_uncompressed: u64,
    max_entries: usize,
) -> Result<(), String> {
    let mut zip =
        zip::ZipArchive::new(reader).map_err(|e| format!("Failed to open zip archive: {e}"))?;
    if zip.len() > max_entries {
        return Err("Archive exceeds maximum entry count".into());
    }

    let mut total_written = 0u64;
    for i in 0..zip.len() {
        let mut file = zip
            .by_index(i)
            .map_err(|e| format!("Corrupt zip entry: {e}"))?;
        let raw_name = file.name().to_string();
        let rel = validate_archive_entry_path(&raw_name)?;
        if rel.as_os_str().is_empty() {
            continue;
        }

        let is_symlink = file
            .unix_mode()
            .is_some_and(|m| (m & 0o170000) == 0o120000);
        if is_symlink {
            let mut target_buf = String::new();
            file.read_to_string(&mut target_buf)
                .map_err(|e| format!("Failed to read zip symlink target: {e}"))?;
            let target = Path::new(target_buf.trim());
            validate_symlink_target_lexical(&rel, target)?;
            let full = ensure_parent_dir_safe(staging_dir, &rel)?;
            if std::fs::symlink_metadata(&full).is_ok() {
                let _ = std::fs::remove_file(&full);
            }
            std::os::unix::fs::symlink(target, &full)
                .map_err(|e| format!("Failed to create symlink {}: {e}", full.display()))?;
            continue;
        }

        if file.is_dir() {
            check_no_symlink_ancestors(staging_dir, &rel)?;
            let full = staging_dir.join(&rel);
            std::fs::create_dir_all(&full)
                .map_err(|e| format!("Failed to create dir {}: {e}", full.display()))?;
        } else {
            if total_written.saturating_add(file.size()) > max_uncompressed {
                return Err("Archive exceeds uncompressed size limit".into());
            }
            let full = ensure_parent_dir_safe(staging_dir, &rel)?;
            if let Ok(meta) = std::fs::symlink_metadata(&full)
                && meta.file_type().is_symlink()
            {
                return Err("Archive tried to write through existing symlink".into());
            }
            copy_capped(&mut file, &full, &mut total_written, max_uncompressed)?;
        }
    }
    Ok(())
}

fn verify_no_escaping_symlinks(root: &Path) -> Result<(), String> {
    let mut stack = vec![(root.to_path_buf(), PathBuf::new())];
    while let Some((dir, rel_dir)) = stack.pop() {
        let entries = std::fs::read_dir(&dir)
            .map_err(|e| format!("Failed to inspect extracted directory: {e}"))?;
        for entry in entries.flatten() {
            let p = entry.path();
            let rel = rel_dir.join(entry.file_name());
            let meta = std::fs::symlink_metadata(&p)
                .map_err(|e| format!("Failed to stat extracted file: {e}"))?;
            if meta.file_type().is_symlink() {
                let target =
                    std::fs::read_link(&p).map_err(|e| format!("Failed to read symlink: {e}"))?;
                validate_symlink_target_lexical(&rel, &target)?;
            } else if meta.file_type().is_dir() {
                stack.push((p, rel));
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
    url: &str,
    staging_dir: &Path,
) -> Result<(), String> {
    std::fs::create_dir_all(staging_dir)
        .map_err(|e| format!("Failed to create staging directory: {e}"))?;

    let file = std::fs::File::open(archive_path)
        .map_err(|e| format!("Failed to open downloaded archive: {e}"))?;

    match kind {
        ArchiveKind::Tar => {
            if url.ends_with(".tar.xz") {
                let dec = XzDecoder::new(file);
                extract_tar_reader_with_limits(
                    dec,
                    staging_dir,
                    MAX_UNCOMPRESSED_BYTES,
                    MAX_ARCHIVE_ENTRIES,
                )?;
            } else if url.ends_with(".tar.bz2") {
                let dec = BzDecoder::new(file);
                extract_tar_reader_with_limits(
                    dec,
                    staging_dir,
                    MAX_UNCOMPRESSED_BYTES,
                    MAX_ARCHIVE_ENTRIES,
                )?;
            } else if url.ends_with(".tar.gz") || url.ends_with(".tgz") {
                let dec = GzDecoder::new(file);
                extract_tar_reader_with_limits(
                    dec,
                    staging_dir,
                    MAX_UNCOMPRESSED_BYTES,
                    MAX_ARCHIVE_ENTRIES,
                )?;
            } else {
                extract_tar_reader_with_limits(
                    file,
                    staging_dir,
                    MAX_UNCOMPRESSED_BYTES,
                    MAX_ARCHIVE_ENTRIES,
                )?;
            }
        }
        ArchiveKind::Zip => {
            extract_zip_reader_with_limits(
                file,
                staging_dir,
                MAX_UNCOMPRESSED_BYTES,
                MAX_ARCHIVE_ENTRIES,
            )?;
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
    let _ = std::fs::write(tmp_dest.join(MANAGED_MARKER), format!("{safe_id}\n"));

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
    let meta = std::fs::symlink_metadata(&target).map_err(|_| {
        format!(
            "Cursor theme '{safe_id}' is not installed in {}",
            icons_dir.display()
        )
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return Err("Refusing to remove non-directory or symlink path".into());
    }
    let is_catalog_entry = CURATED_CURSORS.iter().any(|e| e.id == safe_id);
    let has_marker = target.join(MANAGED_MARKER).is_file();
    if !is_catalog_entry && !has_marker {
        return Err(format!(
            "Refusing to remove unmanaged directory '{safe_id}'"
        ));
    }
    if !has_valid_cursors_dir(&target) {
        return Err(format!(
            "Refusing to remove '{safe_id}': missing valid cursors/ directory"
        ));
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

    let work_dir = tempfile::Builder::new()
        .prefix("expd-cursor-")
        .tempdir()
        .map_err(|e| format!("Failed to create private temp directory: {e}"))?;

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
    let archive_path = work_dir.path().join(format!("archive.{ext}"));
    let staging_dir = work_dir.path().join("staging");

    let actual_hash: String = {
        use tokio::io::AsyncWriteExt;
        let mut file = tokio::fs::File::create(&archive_path)
            .await
            .map_err(|e| format!("Failed to create temp archive: {e}"))?;
        let mut hasher = Sha256::new();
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
            hasher.update(&chunk);
            file.write_all(&chunk)
                .await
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
        file.flush()
            .await
            .map_err(|e| format!("Failed to flush archive: {e}"))?;
        to_hex_lower(&hasher.finalize())
    };

    verify_sha256_hex(&actual_hash, entry.sha256)?;
    on_progress("extracting", 1.0);

    let archive_clone = archive_path.clone();
    let staging_clone = staging_dir.clone();
    let extract_res = tokio::task::spawn_blocking(move || {
        extract_archive_safely(&archive_clone, entry.archive_kind, entry.url, &staging_clone)?;
        let found = find_extracted_theme_dir(&staging_clone, entry.expected_dir)?;
        install_extracted_theme(&found, &local_icons_dir(), entry.id)?;
        Ok::<(), String>(())
    })
    .await
    .unwrap_or_else(|e| Err(format!("Extract task error: {e}")));

    drop(work_dir);
    extract_res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_verification_rejects_mismatch() {
        let ok_hash = "7d3495864e5bbef02f5e77de760b2905903b63c71495a78ef6306d19a3b556d8";
        assert!(verify_sha256_hex(ok_hash, ok_hash).is_ok());
        assert!(verify_sha256_hex("deadbeef", ok_hash).is_err());
    }

    #[test]
    fn archive_path_validation_blocks_traversal_and_absolute_paths() {
        assert!(validate_archive_entry_path("Bibata-Modern-Classic/cursors/left_ptr").is_ok());
        assert!(validate_archive_entry_path("./phinger-cursors-dark/index.theme").is_ok());
        assert!(validate_archive_entry_path("/etc/passwd").is_err());
        assert!(validate_archive_entry_path("../outside/file").is_err());
        assert!(validate_archive_entry_path("theme/../../escape").is_err());
        assert!(validate_archive_entry_path("foo\\bar").is_err());
        assert!(validate_archive_entry_path("a\0b").is_err());
    }

    #[test]
    fn symlink_validation_blocks_dangling_and_escaping_links() {
        assert!(
            validate_symlink_target_lexical(
                Path::new("theme/cursors/arrow"),
                Path::new("left_ptr")
            )
            .is_ok()
        );
        assert!(
            validate_symlink_target_lexical(
                Path::new("theme/cursors/arrow"),
                Path::new("../cursors/left_ptr")
            )
            .is_ok()
        );
        // Dangling escape via ../../../../
        assert!(
            validate_symlink_target_lexical(
                Path::new("theme/cursors/evil"),
                Path::new("../../../../etc/passwd")
            )
            .is_err()
        );
        assert!(
            validate_symlink_target_lexical(Path::new("theme/cursors/evil"), Path::new("/etc/hosts"))
                .is_err()
        );
    }

    #[test]
    fn tar_extraction_rejects_hardlinks_escaping_symlinks_and_size_cap() {
        let dir = tempfile::Builder::new()
            .prefix("expd-tar-test-")
            .tempdir()
            .unwrap();

        // 1. Hardlink rejected
        let mut hardlink_buf = Vec::new();
        {
            let mut b = tar::Builder::new(&mut hardlink_buf);
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Link);
            h.set_size(0);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_link(&mut h, "theme/hardlink", "theme/other")
                .unwrap();
            b.finish().unwrap();
        }
        assert!(
            extract_tar_reader_with_limits(
                io::Cursor::new(hardlink_buf),
                &dir.path().join("s1"),
                1024 * 1024,
                100
            )
            .is_err()
        );

        // 2. Dangling escaping symlink rejected
        let mut sym_buf = Vec::new();
        {
            let mut b = tar::Builder::new(&mut sym_buf);
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_size(0);
            h.set_mode(0o777);
            h.set_cksum();
            b.append_link(&mut h, "theme/cursors/bad", "../../../../nonexistent")
                .unwrap();
            b.finish().unwrap();
        }
        assert!(
            extract_tar_reader_with_limits(
                io::Cursor::new(sym_buf),
                &dir.path().join("s2"),
                1024 * 1024,
                100
            )
            .is_err()
        );

        // 3. Uncompressed size cap enforced
        let mut big_buf = Vec::new();
        {
            let mut b = tar::Builder::new(&mut big_buf);
            let payload = vec![b'A'; 4096];
            let mut h = tar::Header::new_gnu();
            h.set_size(payload.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, "theme/cursors/big", payload.as_slice())
                .unwrap();
            b.finish().unwrap();
        }
        assert!(
            extract_tar_reader_with_limits(
                io::Cursor::new(big_buf),
                &dir.path().join("s3"),
                1024,
                100
            )
            .is_err()
        );
    }

    #[test]
    fn install_and_uninstall_restrict_to_managed_or_catalog_dirs() {
        let base = tempfile::Builder::new()
            .prefix("expd-cursor-cat-test-")
            .tempdir()
            .unwrap();
        let src = base.path().join("staging/MyCursor");
        let icons = base.path().join("icons");
        std::fs::create_dir_all(src.join("cursors")).unwrap();
        std::fs::write(src.join("cursors/left_ptr"), b"xcur").unwrap();
        std::fs::write(src.join("index.theme"), "[Icon Theme]\nName=My Cursor\n").unwrap();

        install_extracted_theme(&src, &icons, "MyCursor").expect("install ok");
        assert!(has_valid_cursors_dir(&icons.join("MyCursor")));
        assert!(icons.join("MyCursor").join(MANAGED_MARKER).is_file());

        uninstall_local_in_dir(&icons, "MyCursor").expect("uninstall ok");
        assert!(!icons.join("MyCursor").exists());

        // Arbitrary unmanaged user icon theme directory must NOT be deleted
        let user_theme = icons.join("UserIconTheme");
        std::fs::create_dir_all(user_theme.join("cursors")).unwrap();
        std::fs::write(user_theme.join("cursors/left_ptr"), b"xcur").unwrap();
        assert!(uninstall_local_in_dir(&icons, "UserIconTheme").is_err());
        assert!(user_theme.exists());
    }
}
