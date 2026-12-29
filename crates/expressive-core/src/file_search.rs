use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local};
use notify::{EventKind, RecursiveMode, Watcher};
use notify::event::ModifyKind;
use serde::Serialize;
use tracing::{info, warn};

const KIND_FILE: u8 = 0;
const KIND_DIR: u8 = 1;
const KIND_IMAGE: u8 = 2;
const KIND_VIDEO: u8 = 3;
const KIND_AUDIO: u8 = 4;
const KIND_PDF: u8 = 5;
const KIND_ARCHIVE: u8 = 6;
const KIND_TEXT: u8 = 7;

/// Compact in-memory index entry (~24 bytes header + exact path bytes, no duplicate strings).
#[derive(Clone, Debug)]
struct FileEntry {
    path: Box<str>,
    name_start: u32,
    is_dir: bool,
    kind: u8,
}

impl FileEntry {
    #[inline]
    fn name(&self) -> &str {
        let s = self.name_start as usize;
        if s <= self.path.len() {
            &self.path[s..]
        } else {
            &self.path
        }
    }

    #[inline]
    fn ext(&self) -> String {
        if self.is_dir {
            return String::new();
        }
        Path::new(self.name())
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSearchHit {
    pub path: String,
    pub name: String,
    pub parent: String,
    pub is_dir: bool,
    pub ext: String,
    pub kind: String,
    pub icon: String,
    pub size_text: String,
    pub modified: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSearchResponse {
    pub query: String,
    pub items: Vec<FileSearchHit>,
    pub total_matches: usize,
    pub indexed_count: usize,
    pub indexing: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePreviewResponse {
    pub path: String,
    pub name: String,
    pub parent: String,
    pub is_dir: bool,
    pub kind: String,
    pub ext: String,
    pub size: u64,
    pub size_text: String,
    pub modified: String,
    pub file_url: String,
    pub text_preview: String,
    pub children: Vec<String>,
}

#[derive(Clone, Debug)]
struct IndexConfig {
    roots: Vec<PathBuf>,
    ignores: HashSet<String>,
    signature: String,
}

impl IndexConfig {
    fn from_raw(raw_roots: &[String], raw_ignores: &[String], home: &Path) -> Self {
        let mut roots = Vec::new();
        let mut seen = HashSet::new();
        for r in raw_roots {
            let trimmed = r.trim();
            if trimmed.is_empty() {
                continue;
            }
            let expanded = expand_tilde(trimmed, home);
            let key = expanded.to_string_lossy().to_string();
            if seen.insert(key) {
                roots.push(expanded);
            }
        }
        if roots.is_empty() {
            roots.push(home.to_path_buf());
        }

        let mut ignores: HashSet<String> = HashSet::new();
        let mut sorted_ignores: Vec<String> = Vec::new();
        for ig in raw_ignores {
            let t = ig.trim();
            if !t.is_empty() && ignores.insert(t.to_string()) {
                sorted_ignores.push(t.to_string());
            }
        }
        sorted_ignores.sort_unstable();

        let roots_sig = roots
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join(";");
        let ignores_sig = sorted_ignores.join(";");
        let signature = format!("v2|roots={roots_sig}|ignores={ignores_sig}");

        Self {
            roots,
            ignores,
            signature,
        }
    }
}

pub struct FileSearchHandle {
    entries: Arc<RwLock<Vec<FileEntry>>>,
    indexing: Arc<AtomicBool>,
    indexed_live: Arc<std::sync::atomic::AtomicUsize>,
    home_dir: PathBuf,
    home_prefix: String,
    config: Arc<RwLock<IndexConfig>>,
    reindex_tx: Mutex<mpsc::Sender<()>>,
}

pub fn spawn_file_search(initial_roots: Vec<String>, initial_ignores: Vec<String>) -> Arc<FileSearchHandle> {
    let entries = Arc::new(RwLock::new(Vec::<FileEntry>::new()));
    let indexing = Arc::new(AtomicBool::new(true));
    let indexed_live = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let home_prefix = home_dir.to_string_lossy().to_string();
    let cfg = Arc::new(RwLock::new(IndexConfig::from_raw(
        &initial_roots,
        &initial_ignores,
        &home_dir,
    )));
    let (reindex_tx, reindex_rx) = mpsc::channel::<()>();

    let handle = Arc::new(FileSearchHandle {
        entries: entries.clone(),
        indexing: indexing.clone(),
        indexed_live: indexed_live.clone(),
        home_dir,
        home_prefix,
        config: cfg.clone(),
        reindex_tx: Mutex::new(reindex_tx),
    });

    // Background indexer + cache loader + inotify live watcher
    let entries_bg = entries.clone();
    let indexing_bg = indexing.clone();
    let indexed_live_bg = indexed_live.clone();
    let cfg_bg = cfg.clone();

    std::thread::Builder::new()
        .name("file-indexer".into())
        .spawn(move || {
            set_background_io_priority();

            // 1. Load disk cache immediately for instant search on startup.
            // When a valid cache matching the current roots/ignores signature exists,
            // skip the expensive startup full-disk crawl (especially painful on large
            // rotational HDDs) and go straight to the live inotify watcher. Full scans
            // still run on first launch, config changes, or manual Reindex.
            let mut skip_initial_scan = false;
            if let Ok(cur_cfg) = cfg_bg.read() {
                if let Some(cached) = load_index_cache(&cur_cfg.signature) {
                    let count = cached.len();
                    if count > 0 {
                        indexed_live_bg.store(count, Ordering::Relaxed);
                        if let Ok(mut guard) = entries_bg.write() {
                            *guard = cached;
                        }
                        indexing_bg.store(false, Ordering::Relaxed);
                        skip_initial_scan = true;
                        info!("file_search: loaded {count} cached entries from disk (skipping startup rescan)");
                    }
                }
            }

            loop {
                let active_cfg = match cfg_bg.read() {
                    Ok(c) => c.clone(),
                    Err(_) => break,
                };

                if skip_initial_scan {
                    skip_initial_scan = false;
                } else {
                    // 2. Full scan across all configured roots (no artificial entry cap)
                    indexing_bg.store(true, Ordering::Relaxed);
                    let had_entries = entries_bg.read().map(|g| !g.is_empty()).unwrap_or(false);
                    if !had_entries {
                        indexed_live_bg.store(0, Ordering::Relaxed);
                    }
                    let start = std::time::Instant::now();
                    let mut scanned = Vec::with_capacity(65_536);
                    let mut last_publish = std::time::Instant::now();
                    let mut cancelled = false;
                    for root in &active_cfg.roots {
                        if !root.exists() {
                            warn!("file_search: configured root does not exist: {}", root.display());
                            continue;
                        }
                        if walk_dir_iterative(
                            root,
                            &active_cfg.ignores,
                            &mut scanned,
                            &indexed_live_bg,
                            &entries_bg,
                            had_entries,
                            &mut last_publish,
                            &reindex_rx,
                        ) {
                            cancelled = true;
                            break;
                        }
                    }
                    if cancelled {
                        while reindex_rx.try_recv().is_ok() {}
                        info!("file_search: scan cancelled for updated config/reindex");
                        continue;
                    }
                    scanned.shrink_to_fit();
                    let count = scanned.len();
                    indexed_live_bg.store(count, Ordering::Relaxed);
                    let roots_desc = active_cfg
                        .roots
                        .iter()
                        .map(|p| p.display().to_string())
                        .collect::<Vec<_>>()
                        .join(", ");
                    save_index_cache(&active_cfg.signature, &scanned);
                    let old_entries = if let Ok(mut guard) = entries_bg.write() {
                        Some(std::mem::replace(&mut *guard, scanned))
                    } else {
                        None
                    };
                    drop(old_entries);
                    indexing_bg.store(false, Ordering::Relaxed);
                    info!(
                        "file_search: indexed {} entries across [{}] in {:?}",
                        count,
                        roots_desc,
                        start.elapsed()
                    );
                }

                // 3. Live incremental updates via notify (restarts if config/reindex signaled)
                let (ev_tx, ev_rx) = mpsc::channel();
                let mut watcher_opt = match notify::recommended_watcher(move |res| {
                    let _ = ev_tx.send(res);
                }) {
                    Ok(w) => Some(w),
                    Err(e) => {
                        warn!("file_search: notify watcher unavailable: {e}");
                        None
                    }
                };

                if let Some(ref mut watcher) = watcher_opt {
                    let mut watched_dirs = 0usize;
                    let mut failed_dirs = 0usize;
                    for root in &active_cfg.roots {
                        if !root.exists() {
                            continue;
                        }
                        // Only attach recursive inotify watches under $HOME; large external
                        // drives (/mnt/*, /run/media/*) can exhaust fs.inotify.max_user_watches.
                        let is_external = root.starts_with("/mnt") || root.starts_with("/run/media");
                        if watcher.watch(root, RecursiveMode::NonRecursive).is_ok() {
                            watched_dirs += 1;
                        }
                        if is_external {
                            continue;
                        }
                        if let Ok(rd) = fs::read_dir(root) {
                            for entry in rd.flatten() {
                                let Ok(ft) = entry.file_type() else {
                                    continue;
                                };
                                if !ft.is_dir() || ft.is_symlink() {
                                    continue;
                                }
                                let name = entry.file_name().to_string_lossy().to_string();
                                if active_cfg.ignores.contains(&name) {
                                    continue;
                                }
                                if watcher.watch(&entry.path(), RecursiveMode::Recursive).is_ok() {
                                    watched_dirs += 1;
                                } else {
                                    failed_dirs += 1;
                                }
                            }
                        }
                    }
                    info!(
                        "file_search: live watcher active on {watched_dirs} dir(s) ({failed_dirs} skipped)"
                    );
                }

                let mut pending_add: HashSet<PathBuf> = HashSet::new();
                let mut pending_remove: HashSet<String> = HashSet::new();
                let mut should_rebuild = false;

                loop {
                    if reindex_rx.try_recv().is_ok() {
                        while reindex_rx.try_recv().is_ok() {}
                        should_rebuild = true;
                        break;
                    }

                    match ev_rx.recv_timeout(Duration::from_millis(600)) {
                        Ok(Ok(ev)) => {
                            for p in ev.paths {
                                if should_skip_path(&p, &active_cfg.ignores) {
                                    continue;
                                }
                                match ev.kind {
                                    EventKind::Create(_) | EventKind::Modify(ModifyKind::Name(_)) => {
                                        if p.exists() {
                                            pending_add.insert(p);
                                        } else {
                                            pending_remove.insert(p.to_string_lossy().to_string());
                                        }
                                    }
                                    EventKind::Remove(_) => {
                                        pending_remove.insert(p.to_string_lossy().to_string());
                                    }
                                    _ => {}
                                }
                            }
                        }
                        Ok(Err(_)) => {}
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            if pending_add.is_empty() && pending_remove.is_empty() {
                                continue;
                            }
                            if let Ok(mut guard) = entries_bg.write() {
                                if !pending_remove.is_empty() {
                                    let removed: Vec<String> = pending_remove.drain().collect();
                                    guard.retain(|e| {
                                        let ep = e.path.as_ref();
                                        !removed.iter().any(|rem| {
                                            ep == rem.as_str()
                                                || (ep.starts_with(rem.as_str())
                                                    && ep.as_bytes().get(rem.len()) == Some(&b'/'))
                                        })
                                    });
                                }
                                if !pending_add.is_empty() {
                                    let mut to_add: std::collections::HashMap<String, PathBuf> =
                                        pending_add
                                            .drain()
                                            .map(|p| (p.to_string_lossy().to_string(), p))
                                            .collect();
                                    for e in guard.iter() {
                                        if to_add.remove(e.path.as_ref()).is_some()
                                            && to_add.is_empty()
                                        {
                                            break;
                                        }
                                    }
                                    for (_, p) in to_add {
                                        if let Some(ent) = make_entry(&p) {
                                            guard.push(ent);
                                        }
                                    }
                                }
                                indexed_live_bg.store(guard.len(), Ordering::Relaxed);
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            if reindex_rx.recv().is_ok() {
                                while reindex_rx.try_recv().is_ok() {}
                                should_rebuild = true;
                            }
                            break;
                        }
                    }
                }

                drop(watcher_opt);
                if !should_rebuild {
                    break;
                }
            }
        })
        .ok();

    handle
}

impl FileSearchHandle {
    pub fn update_config(&self, roots: Vec<String>, ignores: Vec<String>) {
        let next = IndexConfig::from_raw(&roots, &ignores, &self.home_dir);
        if let Ok(mut guard) = self.config.write() {
            *guard = next;
        }
        self.reindex();
    }

    pub fn reindex(&self) {
        if let Ok(tx) = self.reindex_tx.lock() {
            let _ = tx.send(());
        }
    }

    pub fn search(
        &self,
        query: &str,
        limit: usize,
        sort_by: &str,
        sort_desc: bool,
    ) -> FileSearchResponse {
        let trimmed = query.trim();
        let indexing = self.indexing.load(Ordering::Relaxed);
        let guard = match self.entries.read() {
            Ok(g) => g,
            Err(_) => {
                return FileSearchResponse {
                    query: trimmed.to_string(),
                    items: Vec::new(),
                    total_matches: 0,
                    indexed_count: 0,
                    indexing,
                };
            }
        };

        let indexed_count = guard
            .len()
            .max(self.indexed_live.load(Ordering::Relaxed));
        if trimmed.is_empty() {
            return FileSearchResponse {
                query: String::new(),
                items: Vec::new(),
                total_matches: 0,
                indexed_count,
                indexing,
            };
        }

        let terms: Vec<ParsedTerm> = trimmed
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(ParsedTerm::new)
            .collect();

        if terms.is_empty() {
            return FileSearchResponse {
                query: trimmed.to_string(),
                items: Vec::new(),
                total_matches: 0,
                indexed_count,
                indexing,
            };
        }

        let first_raw = terms[0].raw_lower.as_bytes();
        let mut scored: Vec<(i32, usize)> = Vec::new();
        let mut total_matches = 0usize;

        for (idx, entry) in guard.iter().enumerate() {
            if !terms.iter().all(|t| t.matches(entry)) {
                continue;
            }
            total_matches += 1;

            let name_bytes = entry.name().as_bytes();
            let mut score: i32 = 0;
            if eq_ignore_ascii_case(name_bytes, first_raw) {
                score += 1000;
            } else if starts_with_ignore_ascii_case(name_bytes, first_raw) {
                score += 500;
            } else if contains_ignore_ascii_case(name_bytes, first_raw) {
                score += 200;
            }
            if !entry.is_dir {
                score += 20;
            }
            score -= (entry.path.len() as i32).min(400) / 4;
            scored.push((score, idx));
        }

        let sort_mode = match sort_by {
            "name" | "size" | "modified" => sort_by,
            _ => "relevance",
        };

        // Select candidate entries under the read lock, then release the lock BEFORE
        // running any filesystem `stat()` calls so slow drives never block index updates.
        let candidates_entries: Vec<FileEntry> = if sort_mode == "name" {
            scored.sort_unstable_by(|a, b| {
                let cmp = cmp_ignore_ascii_case(
                    guard[a.1].name().as_bytes(),
                    guard[b.1].name().as_bytes(),
                );
                if sort_desc { cmp.reverse() } else { cmp }
            });
            scored
                .iter()
                .take(limit)
                .map(|&(_, idx)| guard[idx].clone())
                .collect()
        } else if sort_mode == "size" || sort_mode == "modified" {
            // Pre-rank by relevance and stat up to 1500 candidates so huge wildcards stay snappy
            scored.sort_unstable_by(|a, b| b.0.cmp(&a.0));
            let stat_cap = scored.len().min(1500);
            scored
                .iter()
                .take(stat_cap)
                .map(|&(_, idx)| guard[idx].clone())
                .collect()
        } else {
            scored.sort_unstable_by(|a, b| {
                let cmp = b.0.cmp(&a.0);
                if sort_desc { cmp } else { cmp.reverse() }
            });
            scored
                .iter()
                .take(limit)
                .map(|&(_, idx)| guard[idx].clone())
                .collect()
        };

        drop(guard);

        let mut selected_meta: Vec<(FileEntry, u64, SystemTime)> = candidates_entries
            .into_iter()
            .map(|e| {
                let meta = fs::metadata(e.path.as_ref()).ok();
                let sz = if e.is_dir {
                    0
                } else {
                    meta.as_ref().map(|m| m.len()).unwrap_or(0)
                };
                let mt = meta
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                (e, sz, mt)
            })
            .collect();

        if sort_mode == "size" {
            selected_meta.sort_unstable_by(|a, b| {
                let cmp = a.1.cmp(&b.1);
                if sort_desc { cmp.reverse() } else { cmp }
            });
            selected_meta.truncate(limit);
        } else if sort_mode == "modified" {
            selected_meta.sort_unstable_by(|a, b| {
                let cmp = a.2.cmp(&b.2);
                if sort_desc { cmp.reverse() } else { cmp }
            });
            selected_meta.truncate(limit);
        }

        let mut items = Vec::with_capacity(selected_meta.len());
        for (e, sz, mt) in selected_meta {
            let parent_raw = Path::new(e.path.as_ref())
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let parent = if !self.home_prefix.is_empty() && parent_raw.starts_with(&self.home_prefix)
            {
                let rest = &parent_raw[self.home_prefix.len()..];
                if rest.is_empty() {
                    "~".to_string()
                } else {
                    format!("~{rest}")
                }
            } else {
                parent_raw
            };
            let kind_str = kind_name(e.kind);
            let size_text = if e.is_dir {
                "DIR".to_string()
            } else {
                format_size(sz)
            };
            let modified = if mt > SystemTime::UNIX_EPOCH {
                format_time(mt)
            } else {
                String::new()
            };
            items.push(FileSearchHit {
                path: e.path.to_string(),
                name: e.name().to_string(),
                parent,
                is_dir: e.is_dir,
                ext: e.ext(),
                kind: kind_str.to_string(),
                icon: icon_for_kind(kind_str).to_string(),
                size_text,
                modified,
            });
        }

        FileSearchResponse {
            query: trimmed.to_string(),
            items,
            total_matches,
            indexed_count,
            indexing,
        }
    }

    pub fn preview(&self, path_str: &str) -> FilePreviewResponse {
        let p = Path::new(path_str);
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path_str.to_string());
        let parent_raw = p
            .parent()
            .map(|d| d.to_string_lossy().to_string())
            .unwrap_or_default();
        let parent = if !self.home_prefix.is_empty() && parent_raw.starts_with(&self.home_prefix) {
            let rest = &parent_raw[self.home_prefix.len()..];
            if rest.is_empty() {
                "~".to_string()
            } else {
                format!("~{rest}")
            }
        } else {
            parent_raw
        };

        let meta = fs::metadata(p).ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let is_regular_file = meta.as_ref().map(|m| m.is_file()).unwrap_or(false);
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .map(format_time)
            .unwrap_or_default();

        let ext = if is_dir {
            String::new()
        } else {
            p.extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default()
        };

        let mut kind = kind_name(classify_kind_u8(is_dir, &ext));
        let mut text_preview = String::new();
        let mut children = Vec::new();

        if is_dir {
            if let Ok(rd) = fs::read_dir(p) {
                let mut dirs_vec = Vec::new();
                let mut files_vec = Vec::new();
                for entry in rd.flatten().take(80) {
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        dirs_vec.push(format!("󰉋  {fname}/"));
                    } else {
                        files_vec.push(format!("󰈙  {fname}"));
                    }
                }
                dirs_vec.sort_unstable();
                files_vec.sort_unstable();
                children.extend(dirs_vec.into_iter().take(20));
                children.extend(files_vec.into_iter().take(30usize.saturating_sub(children.len())));
            }
        } else if is_regular_file
            && (kind == "text" || (kind == "file" && size > 0 && size <= 65_536))
        {
            if let Ok(mut f) = File::open(p) {
                let mut buf = vec![0u8; 8192];
                if let Ok(n) = f.read(&mut buf) {
                    buf.truncate(n);
                    if !buf.contains(&0) {
                        let valid_text = match std::str::from_utf8(&buf) {
                            Ok(s) => Some(s),
                            Err(e) if e.error_len().is_none() && e.valid_up_to() > 0 => {
                                std::str::from_utf8(&buf[..e.valid_up_to()]).ok()
                            }
                            Err(_) => None,
                        };
                        if let Some(s) = valid_text {
                            kind = "text";
                            text_preview = s.lines().take(120).collect::<Vec<_>>().join("\n");
                        }
                    }
                }
            }
        }

        let file_url = format!("file://{}", percent_encode_path(path_str));

        FilePreviewResponse {
            path: path_str.to_string(),
            name,
            parent,
            is_dir,
            kind: kind.to_string(),
            ext,
            size,
            size_text: if is_dir {
                format!("{} items", children.len())
            } else {
                format_size(size)
            },
            modified,
            file_url,
            text_preview,
            children,
        }
    }
}

fn cache_file_path() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("expd").join("file_index.tsv"))
}

fn load_index_cache(expected_sig: &str) -> Option<Vec<FileEntry>> {
    let path = cache_file_path()?;
    let file = File::open(path).ok()?;
    let mut reader = BufReader::with_capacity(256 * 1024, file);
    let mut first_line = String::new();
    reader.read_line(&mut first_line).ok()?;
    if first_line.trim_end_matches(['\r', '\n']) != expected_sig {
        return None;
    }

    let mut entries = Vec::with_capacity(65_536);
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).ok()?;
        if n == 0 {
            break;
        }
        let s = line.trim_end_matches(['\r', '\n']);
        let Some((flag, full_path)) = s.split_once('\t') else {
            continue;
        };
        let is_dir = flag == "D";
        if let Some(ent) = make_entry_from_str(full_path, is_dir) {
            entries.push(ent);
        }
    }
    entries.shrink_to_fit();
    Some(entries)
}

fn save_index_cache(sig: &str, entries: &[FileEntry]) {
    let Some(path) = cache_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("tsv.tmp");
    let Ok(file) = File::create(&tmp) else {
        return;
    };
    let mut writer = BufWriter::with_capacity(256 * 1024, file);
    if writeln!(writer, "{sig}").is_err() {
        return;
    }
    for e in entries {
        if e.path.contains('\n') || e.path.contains('\t') {
            continue;
        }
        let flag = if e.is_dir { 'D' } else { 'F' };
        if writeln!(writer, "{flag}\t{}", e.path).is_err() {
            return;
        }
    }
    if writer.flush().is_ok() {
        let _ = fs::rename(&tmp, &path);
    }
}

fn expand_tilde(raw: &str, home: &Path) -> PathBuf {
    if raw == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        return home.join(rest);
    }
    PathBuf::from(raw)
}

struct ParsedTerm {
    raw_lower: String,
    has_wildcard: bool,
    match_path: bool,
    wildcard_pattern: String,
}

impl ParsedTerm {
    fn new(term: &str) -> Self {
        let lower = term.to_ascii_lowercase();
        let has_wildcard = lower.contains('*') || lower.contains('?');
        let match_path = lower.contains('/');
        let wildcard_pattern = if has_wildcard {
            if !lower.starts_with('*')
                && !lower.ends_with('*')
                && !lower.starts_with('?')
                && !lower.ends_with('?')
            {
                format!("*{lower}*")
            } else {
                lower.clone()
            }
        } else {
            String::new()
        };
        Self {
            raw_lower: lower,
            has_wildcard,
            match_path,
            wildcard_pattern,
        }
    }

    fn matches(&self, entry: &FileEntry) -> bool {
        let hay = if self.match_path {
            entry.path.as_bytes()
        } else {
            entry.name().as_bytes()
        };
        if self.has_wildcard {
            glob_match_ignore_ascii_case(self.wildcard_pattern.as_bytes(), hay)
        } else {
            contains_ignore_ascii_case(hay, self.raw_lower.as_bytes())
        }
    }
}

#[inline]
fn cmp_ignore_ascii_case(a: &[u8], b: &[u8]) -> std::cmp::Ordering {
    for (&x, &y) in a.iter().zip(b.iter()) {
        let ord = x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase());
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

#[inline]
fn eq_ignore_ascii_case(hay: &[u8], needle_lower: &[u8]) -> bool {
    hay.len() == needle_lower.len()
        && hay
            .iter()
            .zip(needle_lower.iter())
            .all(|(&a, &b)| a.to_ascii_lowercase() == b)
}

#[inline]
fn starts_with_ignore_ascii_case(hay: &[u8], needle_lower: &[u8]) -> bool {
    hay.len() >= needle_lower.len()
        && hay[..needle_lower.len()]
            .iter()
            .zip(needle_lower.iter())
            .all(|(&a, &b)| a.to_ascii_lowercase() == b)
}

#[inline]
fn contains_ignore_ascii_case(hay: &[u8], needle_lower: &[u8]) -> bool {
    let nlen = needle_lower.len();
    if nlen == 0 {
        return true;
    }
    if nlen > hay.len() {
        return false;
    }
    let first = needle_lower[0];
    let limit = hay.len() - nlen;
    let mut i = 0;
    while i <= limit {
        if hay[i].to_ascii_lowercase() == first {
            let mut matched = true;
            for j in 1..nlen {
                if hay[i + j].to_ascii_lowercase() != needle_lower[j] {
                    matched = false;
                    break;
                }
            }
            if matched {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Fast non-backtracking wildcard matcher (`*` = any sequence, `?` = single byte/char),
/// matching lowercase pattern against arbitrary-case ASCII text with zero allocations.
fn glob_match_ignore_ascii_case(pat_lower: &[u8], text: &[u8]) -> bool {
    let (mut p, mut t) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx: usize = 0;

    while t < text.len() {
        if p < pat_lower.len()
            && (pat_lower[p] == b'?' || pat_lower[p] == text[t].to_ascii_lowercase())
        {
            p += 1;
            t += 1;
        } else if p < pat_lower.len() && pat_lower[p] == b'*' {
            star_idx = Some(p);
            match_idx = t;
            p += 1;
        } else if let Some(si) = star_idx {
            p = si + 1;
            match_idx += 1;
            t = match_idx;
        } else {
            return false;
        }
    }

    while p < pat_lower.len() && pat_lower[p] == b'*' {
        p += 1;
    }
    p == pat_lower.len()
}

fn should_skip_path(p: &Path, ignores: &HashSet<String>) -> bool {
    for comp in p.components() {
        if let std::path::Component::Normal(os) = comp {
            if let Some(s) = os.to_str() {
                if ignores.contains(s) {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn set_background_io_priority() {
    // IOPRIO_WHO_PROCESS = 1, pid = 0 (current thread),
    // IOPRIO_PRIO_VALUE(IOPRIO_CLASS_IDLE = 3, data = 0) = 3 << 13.
    const IOPRIO_WHO_PROCESS: libc::c_int = 1;
    const IOPRIO_PRIO_IDLE: libc::c_int = 3 << 13;
    unsafe {
        libc::syscall(libc::SYS_ioprio_set, IOPRIO_WHO_PROCESS, 0, IOPRIO_PRIO_IDLE);
        libc::setpriority(libc::PRIO_PROCESS, 0, 15);
    }
}

#[cfg(not(target_os = "linux"))]
fn set_background_io_priority() {}

fn walk_dir_iterative(
    root: &Path,
    ignores: &HashSet<String>,
    out: &mut Vec<FileEntry>,
    live_count: &std::sync::atomic::AtomicUsize,
    entries_arc: &Arc<RwLock<Vec<FileEntry>>>,
    had_entries: bool,
    last_publish: &mut std::time::Instant,
    cancel_rx: &mpsc::Receiver<()>,
) -> bool {
    let mut stack = vec![root.to_path_buf()];
    let mut dirs_visited: usize = 0;
    while let Some(dir) = stack.pop() {
        dirs_visited += 1;
        if dirs_visited & 255 == 0 && cancel_rx.try_recv().is_ok() {
            return true;
        }
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if !ft.is_dir() && !ft.is_file() {
                continue;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let is_dir = ft.is_dir();
            if is_dir && ignores.contains(&name) {
                continue;
            }
            let path_str = path.to_string_lossy();
            if let Some(fe) = make_entry_from_str(&path_str, is_dir) {
                out.push(fe);
            }
            if is_dir {
                stack.push(path);
            }
        }
        if !had_entries {
            live_count.store(out.len(), Ordering::Relaxed);
            // Publish partial index during initial scan while index is still small;
            // cloning millions of entries every 2s would spike RAM and stall I/O.
            if out.len() <= 200_000
                && last_publish.elapsed() >= Duration::from_secs(3)
                && !out.is_empty()
            {
                let snapshot = out.clone();
                let old = if let Ok(mut guard) = entries_arc.write() {
                    Some(std::mem::replace(&mut *guard, snapshot))
                } else {
                    None
                };
                drop(old);
                *last_publish = std::time::Instant::now();
            }
        }
    }
    false
}

fn make_entry(path: &Path) -> Option<FileEntry> {
    let meta = fs::symlink_metadata(path).ok()?;
    let ft = meta.file_type();
    if !ft.is_dir() && !ft.is_file() {
        return None;
    }
    let path_str = path.to_string_lossy();
    make_entry_from_str(&path_str, ft.is_dir())
}

fn make_entry_from_str(path_str: &str, is_dir: bool) -> Option<FileEntry> {
    if path_str.is_empty() {
        return None;
    }
    let name_start = path_str.rfind('/').map(|i| i + 1).unwrap_or(0);
    let name = &path_str[name_start..];
    if name.is_empty() {
        return None;
    }
    let kind = if is_dir {
        KIND_DIR
    } else {
        let ext = name
            .rfind('.')
            .map(|dot| name[dot + 1..].to_ascii_lowercase())
            .unwrap_or_default();
        classify_kind_u8(false, &ext)
    };
    Some(FileEntry {
        path: path_str.into(),
        name_start: name_start as u32,
        is_dir,
        kind,
    })
}

fn classify_kind_u8(is_dir: bool, ext: &str) -> u8 {
    if is_dir {
        return KIND_DIR;
    }
    match ext {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "ico" | "avif" | "tif"
        | "tiff" => KIND_IMAGE,
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "flv" | "wmv" | "ogv" => KIND_VIDEO,
        "mp3" | "wav" | "flac" | "ogg" | "opus" | "m4a" | "aac" | "wma" | "aiff" => KIND_AUDIO,
        "pdf" => KIND_PDF,
        "zip" | "tar" | "gz" | "xz" | "bz2" | "zst" | "7z" | "rar" => KIND_ARCHIVE,
        "txt" | "md" | "markdown" | "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "qml" | "cpp"
        | "cc" | "cxx" | "c" | "h" | "hpp" | "json" | "toml" | "yaml" | "yml" | "xml" | "html"
        | "htm" | "css" | "scss" | "sh" | "bash" | "zsh" | "fish" | "conf" | "ini" | "cfg"
        | "log" | "csv" | "sql" | "lua" | "go" | "java" | "kt" | "rb" | "php" | "nix"
        | "env" | "gitignore" | "cmake" | "desktop" | "service" => KIND_TEXT,
        _ => KIND_FILE,
    }
}

fn kind_name(kind: u8) -> &'static str {
    match kind {
        KIND_DIR => "dir",
        KIND_IMAGE => "image",
        KIND_VIDEO => "video",
        KIND_AUDIO => "audio",
        KIND_PDF => "pdf",
        KIND_ARCHIVE => "archive",
        KIND_TEXT => "text",
        _ => "file",
    }
}

fn icon_for_kind(kind: &str) -> &'static str {
    match kind {
        "dir" => "󰉋",
        "image" => "󰋩",
        "video" => "󰕧",
        "audio" => "󰝚",
        "pdf" => "󰈦",
        "archive" => "󰀼",
        "text" => "󰈙",
        _ => "󰈔",
    }
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn format_time(t: SystemTime) -> String {
    let dt: DateTime<Local> = t.into();
    dt.format("%Y-%m-%d %H:%M").to_string()
}

fn percent_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 16);
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}
