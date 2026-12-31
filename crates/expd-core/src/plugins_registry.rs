//! Plugin registry client: fetches `catalog.toml` from pinned & custom registries,
//! caches catalogs + SVG icons + previews on disk, and installs/updates/removes plugins.

use crate::plugins::{self, PLUGIN_API_VERSION};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const OFFICIAL_CATALOG_URL: &str = "https://github.com/AngelCMHxD/expd-plugins";
const CACHE_TTL_SECS: u64 = 30 * 60; // 30 minutes

/// Resolves a user-supplied registry URL (GitHub/GitLab/Codeberg repo URL or direct catalog.toml)
/// to a raw HTTP `catalog.toml` URL when a known forge fast-path applies.
pub fn resolve_raw_catalog_url(input: &str) -> Option<String> {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.ends_with(".toml") {
        return Some(trimmed.to_string());
    }
    let clean = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    if let Some(rest) = clean.strip_prefix("https://github.com/") {
        let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() == 2 {
            return Some(format!(
                "https://raw.githubusercontent.com/{}/{}/HEAD/catalog.toml",
                parts[0], parts[1]
            ));
        }
    }
    if let Some(rest) = clean.strip_prefix("https://gitlab.com/") {
        let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() >= 2 {
            return Some(format!("{clean}/-/raw/HEAD/catalog.toml"));
        }
    }
    if let Some(rest) = clean.strip_prefix("https://codeberg.org/") {
        let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() == 2 {
            return Some(format!("{clean}/raw/branch/main/catalog.toml"));
        }
    }
    None
}

/// Derives a cloneable Git URL from either a repo URL or a raw GitHub catalog.toml URL.
fn git_clone_url(registry_url: &str) -> (String, Option<String>) {
    let trimmed = registry_url.trim().trim_end_matches('/');
    if let Some((repo, branch)) = github_repo_from_raw_url(trimmed) {
        return (repo, Some(branch));
    }
    let clean = trimmed
        .strip_suffix("/catalog.toml")
        .unwrap_or(trimmed);
    (clean.to_string(), None)
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CatalogFile {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub plugins: Vec<CatalogEntry>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default = "default_true")]
    pub icon_tint: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub slots: Vec<String>,
    #[serde(default)]
    pub requires_bins: Vec<String>,
    #[serde(default = "default_minver")]
    pub plugin_api_minver: u32,
    pub path: String,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub added_at: String,
    #[serde(default)]
    pub updated_at: String,
}

fn default_true() -> bool {
    true
}

fn default_minver() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntryView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub homepage: String,
    pub icon_url: String,
    pub icon_tint: bool,
    pub preview_url: String,
    pub readme_url: String,
    pub tags: Vec<String>,
    pub slots: Vec<String>,
    pub requires_bins: Vec<String>,
    pub plugin_api_minver: u32,
    pub compatible: bool,
    pub path: String,
    pub registry_url: String,
    pub added_at: String,
    pub updated_at: String,
    pub installed: bool,
    pub installed_version: String,
    pub update_available: bool,
}

/// First 16 hex chars (64 bits) of SHA-256 for cache directory isolation.
pub fn registry_hash(url: &str) -> String {
    crate::util::sha256_hex(url.as_bytes())[..16].to_string()
}

pub fn catalog_cache_dir(url: &str) -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expd")
        .join("plugin-catalogs")
        .join(registry_hash(url))
}

pub fn registry_base_url(catalog_url: &str) -> String {
    let raw = resolve_raw_catalog_url(catalog_url).unwrap_or_else(|| catalog_url.to_string());
    raw.trim_end_matches('/')
        .strip_suffix("/catalog.toml")
        .unwrap_or(raw.trim_end_matches('/'))
        .to_string()
}

pub fn effective_registries(extra: &[String]) -> Vec<String> {
    let mut out = vec![OFFICIAL_CATALOG_URL.to_string()];
    for u in extra {
        let trimmed = u.trim();
        if !trimmed.is_empty() && !out.iter().any(|x| x == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn is_cache_fresh(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    SystemTime::now()
        .duration_since(modified)
        .map(|d| d < Duration::from_secs(CACHE_TTL_SECS))
        .unwrap_or(false)
}

async fn fetch_catalog_via_git_sparse(url: &str, dir: &Path) -> Result<CatalogFile, String> {
    let repo_dir = dir.join("repo");
    let (clone_url, branch) = git_clone_url(url);
    if repo_dir.join(".git").is_dir() {
        let _ = tokio::process::Command::new("git")
            .current_dir(&repo_dir)
            .args(["pull", "--ff-only"])
            .output()
            .await;
    } else {
        let _ = std::fs::remove_dir_all(&repo_dir);
        let mut cmd = tokio::process::Command::new("git");
        cmd.args(["clone", "--depth=1", "--filter=blob:none", "--sparse"]);
        if let Some(br) = branch {
            cmd.args(["--branch", &br]);
        }
        cmd.arg(&clone_url).arg(&repo_dir);
        let out = cmd.output().await.map_err(|e| format!("git clone failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git clone failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let sp = tokio::process::Command::new("git")
            .current_dir(&repo_dir)
            .args(["sparse-checkout", "set", "--no-cone", "catalog.toml"])
            .output()
            .await
            .map_err(|e| format!("git sparse-checkout failed: {e}"))?;
        if !sp.status.success() {
            return Err(format!(
                "git sparse-checkout failed: {}",
                String::from_utf8_lossy(&sp.stderr).trim()
            ));
        }
    }
    let body = std::fs::read_to_string(repo_dir.join("catalog.toml"))
        .map_err(|e| format!("catalog.toml not found in {url}: {e}"))?;
    let parsed = toml::from_str::<CatalogFile>(&body)
        .map_err(|e| format!("invalid catalog.toml from {url}: {e}"))?;
    let _ = std::fs::write(dir.join("catalog.toml"), &body);
    Ok(parsed)
}

pub async fn fetch_catalog(url: &str, force_refresh: bool) -> Result<CatalogFile, String> {
    let dir = catalog_cache_dir(url);
    let _ = std::fs::create_dir_all(&dir);
    let cached_toml = dir.join("catalog.toml");
    let etag_path = dir.join("etag.txt");

    if !force_refresh
        && is_cache_fresh(&cached_toml)
        && let Ok(text) = std::fs::read_to_string(&cached_toml)
        && let Ok(parsed) = toml::from_str::<CatalogFile>(&text)
    {
        return Ok(parsed);
    }

    let Some(raw_url) = resolve_raw_catalog_url(url) else {
        return fetch_catalog_via_git_sparse(url, &dir).await;
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("expd-plugin-client")
        .build()
        .map_err(|e| format!("http client error: {e}"))?;

    let mut req = client.get(&raw_url);
    if !force_refresh
        && cached_toml.is_file()
        && let Ok(etag) = std::fs::read_to_string(&etag_path)
    {
        let etag = etag.trim();
        if !etag.is_empty() {
            req = req.header("If-None-Match", etag);
        }
    }

    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            // Fall back to stale cache if offline
            if let Ok(text) = std::fs::read_to_string(&cached_toml)
                && let Ok(parsed) = toml::from_str::<CatalogFile>(&text)
            {
                return Ok(parsed);
            }
            return Err(format!("failed to fetch {url}: {e}"));
        }
    };

    if resp.status() == reqwest::StatusCode::NOT_MODIFIED
        && let Ok(text) = std::fs::read_to_string(&cached_toml)
    {
        // Touch cache timestamp
        let _ = std::fs::write(&cached_toml, &text);
        return toml::from_str::<CatalogFile>(&text)
            .map_err(|e| format!("invalid cached catalog.toml: {e}"));
    }

    if !resp.status().is_success() {
        return Err(format!("HTTP {} fetching {url}", resp.status()));
    }

    if let Some(etag) = resp.headers().get("etag").and_then(|v| v.to_str().ok()) {
        let _ = std::fs::write(&etag_path, etag);
    }

    let body = resp
        .text()
        .await
        .map_err(|e| format!("failed reading response body: {e}"))?;
    let parsed = toml::from_str::<CatalogFile>(&body)
        .map_err(|e| format!("invalid catalog.toml from {url}: {e}"))?;
    let _ = std::fs::write(&cached_toml, &body);
    Ok(parsed)
}

async fn ensure_cached_asset(
    client: &reqwest::Client,
    remote_url: &str,
    local_path: &Path,
    version_tag: &str,
) -> Option<String> {
    let stamp_path = local_path.with_extension("stamp");
    let up_to_date = local_path.is_file()
        && std::fs::read_to_string(&stamp_path)
            .map(|s| s.trim() == version_tag)
            .unwrap_or(false);
    if up_to_date {
        return Some(format!("file://{}", local_path.to_string_lossy()));
    }
    if let Some(parent) = local_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(resp) = client.get(remote_url).send().await
        && resp.status().is_success()
        && let Ok(bytes) = resp.bytes().await
        && std::fs::write(local_path, &bytes).is_ok()
    {
        let _ = std::fs::write(&stamp_path, version_tag);
        return Some(format!("file://{}", local_path.to_string_lossy()));
    }
    if local_path.is_file() {
        return Some(format!("file://{}", local_path.to_string_lossy()));
    }
    None
}

pub async fn fetch_all_catalogs(
    extra_registries: &[String],
    installed_versions: &HashMap<String, String>,
    force_refresh: bool,
) -> (Vec<CatalogEntryView>, Vec<String>) {
    let urls = effective_registries(extra_registries);
    let mut views = Vec::new();
    let mut errors = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("expd-plugin-client")
        .build()
        .ok();

    for url in urls {
        match fetch_catalog(&url, force_refresh).await {
            Ok(cat) => {
                let base = registry_base_url(&url);
                let cache_root = catalog_cache_dir(&url);
                for entry in cat.plugins {
                    if !seen_ids.insert(entry.id.clone()) {
                        continue;
                    }
                    let stamp = format!("{}:{}", entry.version, entry.updated_at);
                    let safe_sub = entry.id.replace('/', "_");
                    let icon_url = if entry.icon.to_lowercase().ends_with(".svg") {
                        let remote = format!("{base}/{}/{}", entry.path, entry.icon);
                        let local = cache_root.join(&safe_sub).join("icon.svg");
                        if let Some(c) = &client {
                            ensure_cached_asset(c, &remote, &local, &stamp)
                                .await
                                .unwrap_or_default()
                        } else {
                            String::new()
                        }
                    } else {
                        entry.icon.clone()
                    };

                    let preview_url = if !entry.preview.is_empty() {
                        let remote = format!("{base}/{}/{}", entry.path, entry.preview);
                        let ext = Path::new(&entry.preview)
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("png");
                        let local = cache_root.join(&safe_sub).join(format!("preview.{ext}"));
                        if let Some(c) = &client {
                            ensure_cached_asset(c, &remote, &local, &stamp)
                                .await
                                .unwrap_or_default()
                        } else {
                            String::new()
                        }
                    } else {
                        String::new()
                    };

                    let readme_url = format!("{base}/{}/README.md", entry.path);
                    let inst_ver = installed_versions
                        .get(&entry.id)
                        .cloned()
                        .unwrap_or_default();
                    let installed = !inst_ver.is_empty();
                    let update_available = installed && inst_ver != entry.version;
                    let compatible = entry.plugin_api_minver >= 1
                        && entry.plugin_api_minver <= PLUGIN_API_VERSION;

                    views.push(CatalogEntryView {
                        id: entry.id,
                        name: entry.name,
                        version: entry.version,
                        description: entry.description,
                        author: entry.author,
                        license: entry.license,
                        homepage: entry.homepage,
                        icon_url,
                        icon_tint: entry.icon_tint,
                        preview_url,
                        readme_url,
                        tags: entry.tags,
                        slots: entry.slots,
                        requires_bins: entry.requires_bins,
                        plugin_api_minver: entry.plugin_api_minver,
                        compatible,
                        path: entry.path,
                        registry_url: url.clone(),
                        added_at: entry.added_at,
                        updated_at: entry.updated_at,
                        installed,
                        installed_version: inst_ver,
                        update_available,
                    });
                }
            }
            Err(e) => errors.push(e),
        }
    }

    (views, errors)
}

/// Derives `(git_repo_url, branch)` from a `raw.githubusercontent.com/<owner>/<repo>/<branch>/catalog.toml` URL.
fn github_repo_from_raw_url(catalog_url: &str) -> Option<(String, String)> {
    let rest = catalog_url.strip_prefix("https://raw.githubusercontent.com/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.len() < 4 {
        return None;
    }
    let owner = parts[0];
    let repo = parts[1];
    let branch = parts[2];
    Some((
        format!("https://github.com/{owner}/{repo}.git"),
        branch.to_string(),
    ))
}

/// Installs a plugin folder from its catalog repo into `~/.config/expd/plugins/<folder>/`
/// using `git clone --depth=1 --filter=blob:none --sparse`.
pub async fn install_from_catalog(entry: &CatalogEntryView) -> Result<PathBuf, String> {
    if !entry.compatible {
        return Err(format!(
            "plugin '{}' requires plugin_api_minver {} (this expd supports up to {})",
            entry.id, entry.plugin_api_minver, PLUGIN_API_VERSION
        ));
    }
    let (repo_url, branch) = git_clone_url(&entry.registry_url);

    let stage = std::env::temp_dir().join(format!(
        "expd-plugin-install-{}-{}",
        entry.id.replace('/', "_"),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&stage);

    let mut clone_cmd = tokio::process::Command::new("git");
    clone_cmd.args(["clone", "--depth=1", "--filter=blob:none", "--sparse"]);
    if let Some(br) = &branch {
        clone_cmd.args(["--branch", br]);
    }
    let clone_out = clone_cmd
        .arg(&repo_url)
        .arg(&stage)
        .output()
        .await
        .map_err(|e| format!("failed to run git: {e}"))?;

    if !clone_out.status.success() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(format!(
            "git clone failed: {}",
            String::from_utf8_lossy(&clone_out.stderr).trim()
        ));
    }

    let sparse_out = tokio::process::Command::new("git")
        .current_dir(&stage)
        .args(["sparse-checkout", "set", "--no-cone", &entry.path])
        .output()
        .await
        .map_err(|e| format!("failed to run git sparse-checkout: {e}"))?;

    if !sparse_out.status.success() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(format!(
            "git sparse-checkout failed: {}",
            String::from_utf8_lossy(&sparse_out.stderr).trim()
        ));
    }

    let src_dir = stage.join(&entry.path);
    if !src_dir.is_dir() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(format!("plugin folder '{}' not found in repo", entry.path));
    }

    let dest_root = plugins::plugins_dir();
    let _ = std::fs::create_dir_all(&dest_root);
    let dest_dir = dest_root.join(&entry.path);
    if dest_dir.exists() {
        let _ = std::fs::remove_dir_all(&dest_dir);
    }

    // Copy recursively (avoids cross-device rename errors between /tmp and $HOME)
    copy_dir_recursive(&src_dir, &dest_dir)?;
    let _ = std::fs::remove_dir_all(&stage);
    Ok(dest_dir)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    for entry in std::fs::read_dir(src).map_err(|e| format!("readdir {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)
                .map_err(|e| format!("copy {}: {e}", target.display()))?;
        }
    }
    Ok(())
}

/// Scaffolds a minimal plugin folder under `~/.config/expd/plugins/<codename>/`.
pub fn init_plugin_scaffold(plugin_id: &str) -> Result<PathBuf, String> {
    if !plugins::is_valid_id(plugin_id) {
        return Err(format!(
            "invalid plugin id '{plugin_id}' (expected '<author>/<codename>', lowercase a-z0-9_-)"
        ));
    }
    let (author, codename) = plugin_id
        .split_once('/')
        .unwrap_or(("local", plugin_id));
    let dir = plugins::plugins_dir().join(codename);
    if dir.exists() {
        return Err(format!("plugin directory already exists: {}", dir.display()));
    }
    std::fs::create_dir_all(dir.join("bar")).map_err(|e| e.to_string())?;

    let manifest = format!(
        r#"id = "{plugin_id}"
name = "{codename}"
version = "0.1.0"
description = "My expd plugin"
author = "{author}"
icon = "icon.svg"
icon_tint = true
plugin_api_minver = {PLUGIN_API_VERSION}

[[slots.bar]]
id = "pill"
name = "{codename}"
template = "pill"
defaultSection = "right"
"#
    );
    std::fs::write(dir.join("plugin.toml"), manifest).map_err(|e| e.to_string())?;

    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 8v4l3 2"/></svg>
"#;
    std::fs::write(dir.join("icon.svg"), svg).map_err(|e| e.to_string())?;

    Ok(dir)
}

pub fn catalog_snapshot_json(views: &[CatalogEntryView], errors: &[String], registries: &[String]) -> Value {
    json!({
        "officialUrl": OFFICIAL_CATALOG_URL,
        "registries": registries,
        "items": views,
        "errors": errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_hash_is_deterministic_and_unique() {
        let a = registry_hash("https://github.com/AngelCMHxD/expd-plugins");
        let b = registry_hash("https://github.com/OtherUser/expd-plugins");
        assert_eq!(a.len(), 16);
        assert_eq!(b.len(), 16);
        assert_ne!(a, b);
        assert_eq!(a, registry_hash(OFFICIAL_CATALOG_URL));
    }

    #[test]
    fn github_raw_url_parses_repo_and_branch() {
        let raw = resolve_raw_catalog_url(OFFICIAL_CATALOG_URL).unwrap();
        assert_eq!(
            raw,
            "https://raw.githubusercontent.com/AngelCMHxD/expd-plugins/HEAD/catalog.toml"
        );
        let (repo, branch) = github_repo_from_raw_url(&raw).unwrap();
        assert_eq!(repo, "https://github.com/AngelCMHxD/expd-plugins.git");
        assert_eq!(branch, "HEAD");
    }
}
