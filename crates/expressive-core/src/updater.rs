use serde::Serialize;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;
use tracing::{info, warn};

use crate::config::ShellConfig;

pub const UPSTREAM_REPO: &str = "AngelCMHxD/expd";

pub type ToastFn = Arc<dyn Fn(&str, &str) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ForkEntry {
    #[serde(rename = "fullName")]
    pub full_name: String,
    pub owner: String,
    pub url: String,
    #[serde(rename = "defaultBranch")]
    pub default_branch: String,
    #[serde(rename = "pushedAt")]
    pub pushed_at: String,
    #[serde(rename = "isUpstream")]
    pub is_upstream: bool,
    #[serde(rename = "isLocalRemote")]
    pub is_local_remote: bool,
    pub stars: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UpdatesState {
    #[serde(rename = "repoDetected")]
    pub repo_detected: bool,
    #[serde(rename = "repoPath")]
    pub repo_path: String,
    #[serde(rename = "runningFromLocalRepo")]
    pub running_from_local_repo: bool,
    pub branch: String,
    #[serde(rename = "localCommit")]
    pub local_commit: String,
    #[serde(rename = "localCommitSubject")]
    pub local_commit_subject: String,
    #[serde(rename = "localDirty")]
    pub local_dirty: bool,
    #[serde(rename = "activeSource")]
    pub active_source: String,
    #[serde(rename = "selectedSource")]
    pub selected_source: String,
    #[serde(rename = "forkSwitchRequired")]
    pub fork_switch_required: bool,
    #[serde(rename = "updateAvailable")]
    pub update_available: bool,
    #[serde(rename = "commitsBehind")]
    pub commits_behind: usize,
    #[serde(rename = "commitsAhead")]
    pub commits_ahead: usize,
    #[serde(rename = "remoteCommit")]
    pub remote_commit: String,
    #[serde(rename = "releaseTag")]
    pub release_tag: String,
    #[serde(rename = "hasPrebuiltRelease")]
    pub has_prebuilt_release: bool,
    pub forks: Vec<ForkEntry>,
    #[serde(rename = "forksLoading")]
    pub forks_loading: bool,
    pub checking: bool,
    pub busy: bool,
    pub stage: String,
    pub progress: f64,
    #[serde(rename = "statusText")]
    pub status_text: String,
    #[serde(rename = "detailText")]
    pub detail_text: String,
    pub error: String,
}

impl Default for UpdatesState {
    fn default() -> Self {
        Self {
            repo_detected: false,
            repo_path: String::new(),
            running_from_local_repo: false,
            branch: String::new(),
            local_commit: String::new(),
            local_commit_subject: String::new(),
            local_dirty: false,
            active_source: UPSTREAM_REPO.into(),
            selected_source: UPSTREAM_REPO.into(),
            fork_switch_required: false,
            update_available: false,
            commits_behind: 0,
            commits_ahead: 0,
            remote_commit: String::new(),
            release_tag: String::new(),
            has_prebuilt_release: false,
            forks: Vec::new(),
            forks_loading: false,
            checking: false,
            busy: false,
            stage: "idle".into(),
            progress: 0.0,
            status_text: String::new(),
            detail_text: String::new(),
            error: String::new(),
        }
    }
}

pub struct UpdatesHandle {
    pub state_rx: watch::Receiver<UpdatesState>,
    state_tx: watch::Sender<UpdatesState>,
    state_lock: Arc<Mutex<UpdatesState>>,
    cfg: Arc<Mutex<ShellConfig>>,
    toast: ToastFn,
    in_progress: Arc<AtomicBool>,
}

impl UpdatesHandle {
    pub fn spawn(cfg: Arc<Mutex<ShellConfig>>, toast: ToastFn) -> Arc<Self> {
        let initial = {
            let snap = cfg.lock().map(|c| c.clone()).unwrap_or_default();
            inspect_local_state(&snap, UpdatesState::default())
        };
        let (state_tx, state_rx) = watch::channel(initial.clone());
        let handle = Arc::new(Self {
            state_rx,
            state_tx,
            state_lock: Arc::new(Mutex::new(initial)),
            cfg,
            toast,
            in_progress: Arc::new(AtomicBool::new(false)),
        });

        // Background auto-updater & initial fork/update check
        let bg = Arc::clone(&handle);
        std::thread::Builder::new()
            .name("expd-updater".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(12));
                bg.fetch_forks_sync();
                bg.check_updates_sync(false);
                loop {
                    std::thread::sleep(Duration::from_secs(180));
                    let (dev_mode, auto_compile) = bg
                        .cfg
                        .lock()
                        .map(|c| (c.updates.dev_mode, c.updates.auto_compile))
                        .unwrap_or((false, false));
                    if dev_mode && auto_compile {
                        // Never auto-switch forks in background; only pull same-source updates.
                        let switch_req = bg
                            .state_lock
                            .lock()
                            .map(|s| s.fork_switch_required)
                            .unwrap_or(false);
                        if !switch_req {
                            bg.run_update_sync(false, false);
                        }
                    }
                }
            })
            .ok();

        handle
    }

    fn update_state(&self, f: impl FnOnce(&mut UpdatesState)) {
        if let Ok(mut st) = self.state_lock.lock() {
            f(&mut st);
            let _ = self.state_tx.send(st.clone());
        }
    }

    pub fn refresh_local(&self) {
        let snap = self.cfg.lock().map(|c| c.clone()).unwrap_or_default();
        self.update_state(|st| {
            let next = inspect_local_state(&snap, st.clone());
            *st = next;
        });
    }

    pub fn fetch_forks_async(self: &Arc<Self>) {
        let h = Arc::clone(self);
        std::thread::Builder::new()
            .name("expd-forks".into())
            .spawn(move || h.fetch_forks_sync())
            .ok();
    }

    pub fn check_updates_async(self: &Arc<Self>, manual: bool) {
        let h = Arc::clone(self);
        std::thread::Builder::new()
            .name("expd-check-updates".into())
            .spawn(move || h.check_updates_sync(manual))
            .ok();
    }

    pub fn apply_update_async(self: &Arc<Self>, force_switch: bool) {
        let h = Arc::clone(self);
        std::thread::Builder::new()
            .name("expd-apply-update".into())
            .spawn(move || h.run_update_sync(true, force_switch))
            .ok();
    }

    fn fetch_forks_sync(&self) {
        self.update_state(|st| {
            st.forks_loading = true;
        });

        let snap = self.cfg.lock().map(|c| c.clone()).unwrap_or_default();
        let mut forks: Vec<ForkEntry> = Vec::new();
        let mut seen = std::collections::HashSet::<String>::new();

        fn push_unique(
            forks: &mut Vec<ForkEntry>,
            seen: &mut std::collections::HashSet<String>,
            entry: ForkEntry,
        ) {
            let key = entry.full_name.to_lowercase();
            if seen.insert(key) {
                forks.push(entry);
            }
        }

        // 1. Always include upstream first
        push_unique(
            &mut forks,
            &mut seen,
            ForkEntry {
                full_name: UPSTREAM_REPO.into(),
                owner: "AngelCMHxD".into(),
                url: format!("https://github.com/{UPSTREAM_REPO}"),
                default_branch: "main".into(),
                pushed_at: String::new(),
                is_upstream: true,
                is_local_remote: false,
                stars: 0,
            },
        );

        // 2. Include any local git remotes pointing to GitHub (works even offline!)
        if let Some(repo) = resolve_repo_dir(&snap) {
            for (_rname, gh_slug) in read_local_github_remotes(&repo) {
                let owner = gh_slug.split('/').next().unwrap_or("").to_string();
                let is_up = gh_slug.eq_ignore_ascii_case(UPSTREAM_REPO);
                if let Some(existing) = forks
                    .iter_mut()
                    .find(|f| f.full_name.eq_ignore_ascii_case(&gh_slug))
                {
                    existing.is_local_remote = true;
                } else {
                    push_unique(
                        &mut forks,
                        &mut seen,
                        ForkEntry {
                            full_name: gh_slug.clone(),
                            owner,
                            url: format!("https://github.com/{gh_slug}"),
                            default_branch: "main".into(),
                            pushed_at: String::new(),
                            is_upstream: is_up,
                            is_local_remote: true,
                            stars: 0,
                        },
                    );
                }
            }
        }

        // 3. Include currently configured custom source if any
        if let Some(sel) = normalize_github_repo(&snap.updates.source_repo) {
            let owner = sel.split('/').next().unwrap_or("").to_string();
            push_unique(
                &mut forks,
                &mut seen,
                ForkEntry {
                    full_name: sel.clone(),
                    owner,
                    url: format!("https://github.com/{sel}"),
                    default_branch: "main".into(),
                    pushed_at: String::new(),
                    is_upstream: sel.eq_ignore_ascii_case(UPSTREAM_REPO),
                    is_local_remote: false,
                    stars: 0,
                },
            );
        }

        // 4. Fetch live fork list from GitHub API (`sort=newest` is valid; `pushed` returns HTTP 400).
        match github_http_client() {
            Ok(client) => {
                let url = format!(
                    "https://api.github.com/repos/{UPSTREAM_REPO}/forks?per_page=100&sort=newest"
                );
                match client.get(&url).send() {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(val) = resp.json::<serde_json::Value>()
                            && let Some(arr) = val.as_array()
                        {
                            for item in arr {
                                let Some(full_name) =
                                    item.get("full_name").and_then(|v| v.as_str())
                                else {
                                    continue;
                                };
                                let owner = item
                                    .get("owner")
                                    .and_then(|o| o.get("login"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or_else(|| full_name.split('/').next().unwrap_or(""))
                                    .to_string();
                                let html_url = item
                                    .get("html_url")
                                    .and_then(|v| v.as_str())
                                    .map(String::from)
                                    .unwrap_or_else(|| format!("https://github.com/{full_name}"));
                                let default_branch = item
                                    .get("default_branch")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("main")
                                    .to_string();
                                let pushed_at = item
                                    .get("pushed_at")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let stars = item
                                    .get("stargazers_count")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0);

                                if let Some(existing) = forks
                                    .iter_mut()
                                    .find(|f| f.full_name.eq_ignore_ascii_case(full_name))
                                {
                                    existing.default_branch = default_branch;
                                    existing.pushed_at = pushed_at;
                                    existing.stars = stars;
                                } else {
                                    push_unique(
                                        &mut forks,
                                        &mut seen,
                                        ForkEntry {
                                            full_name: full_name.to_string(),
                                            owner,
                                            url: html_url,
                                            default_branch,
                                            pushed_at,
                                            is_upstream: false,
                                            is_local_remote: false,
                                            stars,
                                        },
                                    );
                                }
                            }
                        }
                    }
                    Ok(resp) => {
                        tracing::warn!(
                            "updater: GitHub forks query returned HTTP {} for {}",
                            resp.status(),
                            url
                        );
                    }
                    Err(err) => {
                        tracing::warn!("updater: failed to fetch GitHub forks: {err}");
                    }
                }
            }
            Err(err) => {
                tracing::warn!("updater: failed to build HTTP client for forks: {err}");
            }
        }

        // Keep upstream first, then sort remaining forks by most recently pushed.
        if forks.len() > 2 {
            forks[1..].sort_by(|a, b| b.pushed_at.cmp(&a.pushed_at));
        }

        self.update_state(|st| {
            st.forks = forks;
            st.forks_loading = false;
        });
    }

    fn check_updates_sync(&self, manual: bool) {
        if self.in_progress.load(Ordering::SeqCst) {
            return;
        }
        let snap = self.cfg.lock().map(|c| c.clone()).unwrap_or_default();
        self.update_state(|st| {
            let refreshed = inspect_local_state(&snap, st.clone());
            *st = refreshed;
            st.checking = true;
            st.error.clear();
            if manual {
                st.stage = "checking".into();
                st.status_text = format!("Checking {} for updates…", st.selected_source);
                st.progress = -1.0;
            }
        });

        let selected = self
            .state_lock
            .lock()
            .map(|s| s.selected_source.clone())
            .unwrap_or_else(|_| UPSTREAM_REPO.into());
        let branch = self
            .state_lock
            .lock()
            .ok()
            .and_then(|s| {
                s.forks
                    .iter()
                    .find(|f| f.full_name.eq_ignore_ascii_case(&selected))
                    .map(|f| f.default_branch.clone())
            })
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "main".into());

        // Check latest GitHub release on selected fork
        let (release_tag, has_prebuilt) = query_latest_release_info(&selected);

        // If local repo exists, fetch selected source ref into FETCH_HEAD (non-destructive)
        let mut behind = 0usize;
        let mut ahead = 0usize;
        let mut remote_commit = String::new();
        let mut check_err = String::new();

        if let Some(repo) = resolve_repo_dir(&snap) {
            let fetch_url = format!("https://github.com/{selected}.git");
            let fetch = Command::new("git")
                .args(["fetch", "--quiet", &fetch_url, &branch])
                .current_dir(&repo)
                .output();
            match fetch {
                Ok(out) if out.status.success() => {
                    remote_commit = git_output(&repo, &["rev-parse", "--short", "FETCH_HEAD"])
                        .unwrap_or_default();
                    if let Some(counts) =
                        git_output(&repo, &["rev-list", "--left-right", "--count", "HEAD...FETCH_HEAD"])
                    {
                        let mut parts = counts.split_whitespace();
                        ahead = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                        behind = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                    }
                }
                Ok(out) => {
                    let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    check_err = if msg.is_empty() {
                        format!("Failed to check {selected}")
                    } else {
                        msg
                    };
                }
                Err(err) => {
                    check_err = format!("git fetch failed: {err}");
                }
            }
        } else {
            // No local repo: check latest commit via GitHub API
            if let Ok(client) = github_http_client()
                && let Ok(resp) = client
                    .get(format!(
                        "https://api.github.com/repos/{selected}/commits/{branch}"
                    ))
                    .send()
                && resp.status().is_success()
                && let Ok(val) = resp.json::<serde_json::Value>()
                && let Some(sha) = val.get("sha").and_then(|v| v.as_str())
            {
                remote_commit = sha.chars().take(7).collect();
            }
        }

        self.update_state(|st| {
            st.checking = false;
            st.release_tag = release_tag;
            st.has_prebuilt_release = has_prebuilt;
            st.remote_commit = remote_commit;
            st.commits_behind = behind;
            st.commits_ahead = ahead;
            st.update_available = behind > 0 || st.fork_switch_required;
            st.error = check_err.clone();
            if manual {
                st.progress = 0.0;
                st.stage = if check_err.is_empty() {
                    "idle".into()
                } else {
                    "error".into()
                };
                if !check_err.is_empty() {
                    st.status_text = "Update check failed".into();
                } else if st.fork_switch_required {
                    st.status_text = format!("Switch to {} ready", st.selected_source);
                } else if behind > 0 {
                    st.status_text = format!("{behind} new commit(s) available on {}", st.selected_source);
                } else {
                    st.status_text = format!("Up to date with {}", st.selected_source);
                }
            }
        });
    }

    fn run_update_sync(&self, manual: bool, force_switch: bool) {
        if self.in_progress.swap(true, Ordering::SeqCst) {
            if manual {
                (self.toast)("Updater", "An update or build is already running.");
            }
            return;
        }
        struct ResetGuard(Arc<AtomicBool>);
        impl Drop for ResetGuard {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        let _guard = ResetGuard(Arc::clone(&self.in_progress));

        let snap = self.cfg.lock().map(|c| c.clone()).unwrap_or_default();
        self.update_state(|st| {
            let refreshed = inspect_local_state(&snap, st.clone());
            *st = refreshed;
            st.busy = true;
            st.error.clear();
            st.stage = "checking".into();
            st.progress = 0.05;
            st.status_text = format!("Preparing update from {}…", st.selected_source);
            st.detail_text.clear();
        });

        let (selected, fork_switch, repo_opt, default_branch) = {
            let st = self.state_lock.lock().unwrap();
            let br = st
                .forks
                .iter()
                .find(|f| f.full_name.eq_ignore_ascii_case(&st.selected_source))
                .map(|f| f.default_branch.clone())
                .filter(|b| !b.is_empty())
                .unwrap_or_else(|| "main".into());
            (
                st.selected_source.clone(),
                st.fork_switch_required,
                resolve_repo_dir(&snap),
                br,
            )
        };

        // Decide whether to download a prebuilt binary or build from the local repo
        let prefer_prebuilt = !snap.updates.dev_mode && !self.state_lock.lock().unwrap().running_from_local_repo;
        if prefer_prebuilt {
            if let Some((tag, asset_url, asset_name)) = find_prebuilt_release_asset(&selected) {
                if self.apply_prebuilt_release(&selected, &tag, &asset_url, &asset_name) {
                    return;
                }
                if repo_opt.is_none() {
                    return;
                }
            } else if repo_opt.is_none() {
                self.fail_update(
                    &format!(
                        "No prebuilt release binary found on {selected} and no local git repo detected."
                    ),
                    manual,
                );
                return;
            }
        }

        let Some(repo) = repo_opt else {
            self.fail_update("Local expd git repository not found.", manual);
            return;
        };

        // Never overwrite uncommitted changes!
        if is_repo_dirty(&repo) {
            self.fail_update(
                "Local repo has uncommitted changes. Commit or stash them before updating.",
                manual,
            );
            return;
        }

        // Fetch selected fork
        self.update_state(|st| {
            st.stage = "fetching".into();
            st.progress = 0.12;
            st.status_text = format!("Fetching {selected} ({default_branch})…");
            st.detail_text = format!("https://github.com/{selected}.git");
        });

        let fetch_url = format!("https://github.com/{selected}.git");
        let fetch_out = Command::new("git")
            .args(["fetch", &fetch_url, &default_branch])
            .current_dir(&repo)
            .output();
        match fetch_out {
            Ok(out) if out.status.success() => {}
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                self.fail_update(
                    if err.is_empty() {
                        "git fetch failed."
                    } else {
                        &err
                    },
                    manual,
                );
                return;
            }
            Err(err) => {
                self.fail_update(&format!("git fetch failed: {err}"), manual);
                return;
            }
        }

        let (ahead, behind) = git_output(
            &repo,
            &["rev-list", "--left-right", "--count", "HEAD...FETCH_HEAD"],
        )
        .map(|s| {
            let mut it = s.split_whitespace();
            let a = it.next().and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
            let b = it.next().and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
            (a, b)
        })
        .unwrap_or((0, 0));

        if !fork_switch && behind == 0 {
            self.update_state(|st| {
                st.busy = false;
                st.stage = "done".into();
                st.progress = 1.0;
                st.update_available = false;
                st.commits_behind = 0;
                st.commits_ahead = ahead;
                st.status_text = format!("Already up to date with {selected}");
                st.detail_text.clear();
            });
            if manual {
                (self.toast)("Updater", &format!("expd is already up to date with {selected}."));
            }
            return;
        }

        if ahead > 0 && !force_switch {
            self.fail_update(
                &format!(
                    "Local branch has {ahead} unpushed commit(s). Push or confirm force switch before changing source."
                ),
                manual,
            );
            return;
        }

        let changed_files =
            git_output(&repo, &["diff", "--name-only", "HEAD..FETCH_HEAD"]).unwrap_or_default();
        let needs_compile = fork_switch
            || !repo.join("build").join("expd").exists()
            || changed_files.lines().any(|f| {
                f.starts_with("crates/")
                    || f.starts_with("host/")
                    || f == "CMakeLists.txt"
                    || f.starts_with("Cargo.")
            });

        // Apply git update cleanly (ff-only when same fork; reset --hard FETCH_HEAD when explicitly switching forks)
        let git_ok = if !fork_switch && ahead == 0 {
            Command::new("git")
                .args(["merge", "--ff-only", "FETCH_HEAD"])
                .current_dir(&repo)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else {
            Command::new("git")
                .args(["reset", "--hard", "FETCH_HEAD"])
                .current_dir(&repo)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        if !git_ok {
            self.fail_update("Failed to apply git update (branch diverged).", manual);
            return;
        }

        // Keep a dedicated `expd-source` remote pointing to the active fork so active_source tracks cleanly
        let _ = update_tracking_source_remote(&repo, &selected, &default_branch);

        if needs_compile {
            (self.toast)(
                "Updating expd",
                &format!("Building update from {selected} in background…"),
            );
            let build_dir = repo.join("build");
            if !self.run_progress_build(&repo, &build_dir) {
                self.fail_update("Build failed. Check compiler logs.", manual);
                return;
            }
        } else {
            (self.toast)(
                "Updating expd",
                &format!("Pulled {behind} QML commit(s) from {selected} — reloading…"),
            );
        }

        self.update_state(|st| {
            let refreshed = inspect_local_state(&snap, st.clone());
            *st = refreshed;
            st.active_source = selected.clone();
            st.fork_switch_required = false;
            st.update_available = false;
            st.commits_behind = 0;
            st.busy = false;
            st.stage = "restarting".into();
            st.progress = 1.0;
            st.status_text = format!("Updated to {selected} — restarting shell…");
            st.detail_text.clear();
        });

        info!("updater: update from {selected} complete; restarting expd");
        restart_self(&repo);
    }

    fn apply_prebuilt_release(
        &self,
        selected: &str,
        tag: &str,
        asset_url: &str,
        asset_name: &str,
    ) -> bool {
        self.update_state(|st| {
            st.stage = "downloading".into();
            st.progress = 0.05;
            st.status_text = format!("Downloading {selected} {tag}…");
            st.detail_text = asset_name.to_string();
        });

        let Ok(client) = github_http_client() else {
            self.fail_update("HTTP client initialization failed.", true);
            return false;
        };
        let Ok(mut resp) = client.get(asset_url).send() else {
            self.fail_update("Failed to download release asset.", true);
            return false;
        };
        if !resp.status().is_success() {
            self.fail_update(
                &format!("Release download failed (HTTP {}).", resp.status()),
                true,
            );
            return false;
        }

        let total_bytes = resp.content_length().unwrap_or(0);
        let tmp_dir = std::env::temp_dir().join("expd-update");
        let _ = std::fs::create_dir_all(&tmp_dir);
        let tmp_file = tmp_dir.join(asset_name);
        let Ok(mut f) = std::fs::File::create(&tmp_file) else {
            self.fail_update("Failed to create temp download file.", true);
            return false;
        };

        let mut downloaded: u64 = 0;
        let mut buf = [0u8; 32 * 1024];
        loop {
            match resp.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if f.write_all(&buf[..n]).is_err() {
                        self.fail_update("Disk write error while downloading release.", true);
                        return false;
                    }
                    downloaded += n as u64;
                    let prog = if total_bytes > 0 {
                        0.05 + 0.80 * (downloaded as f64 / total_bytes as f64).clamp(0.0, 1.0)
                    } else {
                        -1.0
                    };
                    let detail = if total_bytes > 0 {
                        format!(
                            "{:.1} / {:.1} MiB",
                            downloaded as f64 / (1024.0 * 1024.0),
                            total_bytes as f64 / (1024.0 * 1024.0)
                        )
                    } else {
                        format!("{:.1} MiB", downloaded as f64 / (1024.0 * 1024.0))
                    };
                    self.update_state(|st| {
                        st.progress = prog;
                        st.detail_text = detail;
                    });
                }
                Err(err) => {
                    self.fail_update(&format!("Download interrupted: {err}"), true);
                    return false;
                }
            }
        }
        drop(f);

        self.update_state(|st| {
            st.stage = "installing".into();
            st.progress = 0.90;
            st.status_text = "Installing downloaded release…".into();
            st.detail_text = asset_name.to_string();
        });

        let bin_dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".local/bin");
        let _ = std::fs::create_dir_all(&bin_dir);
        let target_bin = bin_dir.join("expd");

        let extracted_bin = if asset_name.ends_with(".tar.gz") || asset_name.ends_with(".tgz") {
            let status = Command::new("tar")
                .args(["-xzf", &tmp_file.to_string_lossy(), "-C", &tmp_dir.to_string_lossy()])
                .status();
            if !matches!(status, Ok(s) if s.success()) {
                self.fail_update("Failed to extract release archive.", true);
                return false;
            }
            find_file_named(&tmp_dir, "expd")
        } else {
            Some(tmp_file.clone())
        };

        let Some(new_bin) = extracted_bin else {
            self.fail_update("Release archive did not contain an expd binary.", true);
            return false;
        };

        let _ = std::fs::copy(&new_bin, &target_bin);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&target_bin, std::fs::Permissions::from_mode(0o755));
        }

        self.update_state(|st| {
            st.busy = false;
            st.active_source = selected.to_string();
            st.fork_switch_required = false;
            st.update_available = false;
            st.stage = "restarting".into();
            st.progress = 1.0;
            st.status_text = format!("Installed {selected} {tag} — restarting…");
            st.detail_text.clear();
        });

        let _ = Command::new(&target_bin)
            .arg("--replace")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        true
    }

    fn run_progress_build(&self, repo: &Path, build_dir: &Path) -> bool {
        let jobs = std::thread::available_parallelism()
            .map(|n| n.get().to_string())
            .unwrap_or_else(|_| "4".to_string());
        let build_str = build_dir.to_string_lossy().to_string();

        if !build_dir.join("build.ninja").exists() && !build_dir.join("Makefile").exists() {
            self.update_state(|st| {
                st.stage = "configuring".into();
                st.progress = 0.20;
                st.status_text = "Configuring CMake build…".into();
                st.detail_text = build_str.clone();
            });
            let configured = Command::new("cmake")
                .args(["-B", &build_str, "-DCMAKE_BUILD_TYPE=Release"])
                .current_dir(repo)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !configured {
                return false;
            }
        }

        self.update_state(|st| {
            st.stage = "compiling".into();
            st.progress = 0.25;
            st.status_text = "Compiling expd (shell stays active)…".into();
            st.detail_text = "Starting incremental build…".into();
        });

        let mut cmd = Command::new("nice");
        cmd.args([
            "-n",
            "15",
            "ionice",
            "-c",
            "3",
            "cmake",
            "--build",
            &build_str,
            "-j",
            &jobs,
        ])
        .current_dir(repo)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

        let child = cmd.spawn().or_else(|_| {
            Command::new("cmake")
                .args(["--build", &build_str, "-j", &jobs])
                .current_dir(repo)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
        });

        let Ok(mut child) = child else {
            return false;
        };

        let stderr_handle = child.stderr.take().map(|err_pipe| {
            let state_lock = Arc::clone(&self.state_lock);
            let state_tx = self.state_tx.clone();
            std::thread::spawn(move || {
                let reader = BufReader::new(err_pipe);
                for line in reader.lines().map_while(Result::ok) {
                    let t = line.trim();
                    if t.starts_with("Compiling ")
                        || t.starts_with("Building ")
                        || t.starts_with("Finished ")
                    {
                        if let Ok(mut st) = state_lock.lock() {
                            st.detail_text = t.to_string();
                            if st.progress < 0.70 {
                                st.progress = (st.progress + 0.015).min(0.70);
                            }
                            let _ = state_tx.send(st.clone());
                        }
                    }
                }
            })
        });

        if let Some(out_pipe) = child.stdout.take() {
            let reader = BufReader::new(out_pipe);
            for line in reader.lines().map_while(Result::ok) {
                let t = line.trim();
                if let Some((cur, total)) = parse_ninja_step(t) {
                    let frac = (cur as f64 / total.max(1) as f64).clamp(0.0, 1.0);
                    self.update_state(|st| {
                        st.progress = 0.25 + 0.72 * frac;
                        st.status_text = format!("Compiling expd ({cur}/{total})…");
                        st.detail_text = t.to_string();
                    });
                } else if t.starts_with('[') && t.contains('%') {
                    // Makefile `[ 45%] Building CXX ...`
                    if let Some(pct_end) = t.find('%')
                        && let Ok(pct) = t[1..pct_end].trim().parse::<f64>()
                    {
                        self.update_state(|st| {
                            st.progress = 0.25 + 0.72 * (pct / 100.0).clamp(0.0, 1.0);
                            st.status_text = format!("Compiling expd ({pct:.0}%)…");
                            st.detail_text = t.to_string();
                        });
                    }
                } else if !t.is_empty() && t.len() < 140 {
                    self.update_state(|st| {
                        st.detail_text = t.to_string();
                    });
                }
            }
        }

        if let Some(jh) = stderr_handle {
            let _ = jh.join();
        }
        child.wait().map(|s| s.success()).unwrap_or(false)
    }

    fn fail_update(&self, msg: &str, manual: bool) {
        warn!("updater: {msg}");
        self.update_state(|st| {
            st.busy = false;
            st.stage = "error".into();
            st.progress = 0.0;
            st.status_text = "Update failed".into();
            st.detail_text.clear();
            st.error = msg.to_string();
        });
        if manual {
            (self.toast)("Updater", msg);
        }
    }
}

pub fn normalize_github_repo(raw: &str) -> Option<String> {
    let s = raw.trim().trim_end_matches('/').trim_end_matches(".git");
    if s.is_empty() {
        return None;
    }
    let rest = if let Some(r) = s.strip_prefix("https://github.com/") {
        r
    } else if let Some(r) = s.strip_prefix("http://github.com/") {
        r
    } else if let Some(r) = s.strip_prefix("git@github.com:") {
        r
    } else if let Some(r) = s.strip_prefix("ssh://git@github.com/") {
        r
    } else if let Some(r) = s.strip_prefix("github.com/") {
        r
    } else {
        s
    };
    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 {
        let owner = parts[0];
        let repo = parts[1];
        let valid = |seg: &str| {
            !seg.is_empty()
                && seg
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };
        if valid(owner) && valid(repo) {
            return Some(format!("{owner}/{repo}"));
        }
    }
    None
}

pub fn resolve_repo_dir(cfg: &ShellConfig) -> Option<PathBuf> {
    let custom = cfg.updates.repo_path.trim();
    if !custom.is_empty() {
        let expanded = if let Some(rest) = custom.strip_prefix("~/") {
            dirs::home_dir()
                .map(|h| h.join(rest))
                .unwrap_or_else(|| PathBuf::from(custom))
        } else {
            PathBuf::from(custom)
        };
        if expanded.join(".git").exists() {
            return Some(expanded);
        }
    }
    // Check if the running binary itself lives inside `<repo>/build/expd`
    if let Ok(exe) = std::env::current_exe()
        && let Ok(canon) = std::fs::canonicalize(&exe)
        && let Some(parent) = canon.parent().and_then(|p| p.parent())
        && parent.join(".git").exists()
    {
        return Some(parent.to_path_buf());
    }
    if let Some(home) = dirs::home_dir() {
        let projects = home.join("Projects").join("expd");
        if projects.join(".git").exists() {
            return Some(projects);
        }
        let local_src = home.join(".local/share/expd/src");
        if local_src.join(".git").exists() {
            return Some(local_src);
        }
    }
    None
}

fn inspect_local_state(cfg: &ShellConfig, mut prev: UpdatesState) -> UpdatesState {
    let repo_opt = resolve_repo_dir(cfg);
    let running_from_local = repo_opt.as_ref().is_some_and(|repo| {
        std::env::current_exe()
            .ok()
            .and_then(|e| std::fs::canonicalize(e).ok())
            .zip(std::fs::canonicalize(repo).ok())
            .is_some_and(|(exe, r)| exe.starts_with(&r))
    });

    prev.repo_detected = repo_opt.is_some();
    prev.repo_path = repo_opt
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    prev.running_from_local_repo = running_from_local;

    let mut detected_active = String::new();
    if let Some(ref repo) = repo_opt {
        prev.branch = git_output(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
        prev.local_commit =
            git_output(repo, &["rev-parse", "--short", "HEAD"]).unwrap_or_default();
        prev.local_commit_subject =
            git_output(repo, &["log", "-1", "--format=%s"]).unwrap_or_default();
        prev.local_dirty = is_repo_dirty(repo);

        // Determine active source from upstream remote of current branch (or `expd-source`, `fork`, `origin`)
        if let Some(upstream_ref) =
            git_output(repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"])
            && let Some((remote_name, _)) = upstream_ref.split_once('/')
            && let Some(url) = git_output(repo, &["remote", "get-url", remote_name])
            && let Some(slug) = normalize_github_repo(&url)
        {
            detected_active = slug;
        }
        if detected_active.is_empty() {
            for r in ["expd-source", "fork", "origin"] {
                if let Some(url) = git_output(repo, &["remote", "get-url", r])
                    && let Some(slug) = normalize_github_repo(&url)
                {
                    detected_active = slug;
                    break;
                }
            }
        }
    }

    if detected_active.is_empty() {
        detected_active = UPSTREAM_REPO.to_string();
    }
    prev.active_source = detected_active.clone();

    let selected = normalize_github_repo(&cfg.updates.source_repo).unwrap_or(detected_active);
    prev.selected_source = selected;
    prev.fork_switch_required = !prev
        .selected_source
        .eq_ignore_ascii_case(&prev.active_source);
    if prev.fork_switch_required {
        prev.update_available = true;
    }

    prev
}

fn read_local_github_remotes(repo: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(raw) = git_output(repo, &["remote"]) else {
        return out;
    };
    for name in raw.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(url) = git_output(repo, &["remote", "get-url", name])
            && let Some(slug) = normalize_github_repo(&url)
        {
            out.push((name.to_string(), slug));
        }
    }
    out
}

fn update_tracking_source_remote(repo: &Path, selected: &str, branch: &str) -> bool {
    // If an existing remote already points to `selected`, set upstream to it; otherwise update `expd-source`.
    let remotes = read_local_github_remotes(repo);
    let remote_name = if let Some((existing, _)) = remotes
        .iter()
        .find(|(_, slug)| slug.eq_ignore_ascii_case(selected))
    {
        existing.clone()
    } else {
        let url = format!("https://github.com/{selected}.git");
        let has_src = remotes.iter().any(|(n, _)| n == "expd-source");
        if has_src {
            let _ = Command::new("git")
                .args(["remote", "set-url", "expd-source", &url])
                .current_dir(repo)
                .status();
        } else {
            let _ = Command::new("git")
                .args(["remote", "add", "expd-source", &url])
                .current_dir(repo)
                .status();
        }
        let _ = Command::new("git")
            .args(["fetch", "--quiet", "expd-source", branch])
            .current_dir(repo)
            .status();
        "expd-source".to_string()
    };
    Command::new("git")
        .args([
            "branch",
            "--set-upstream-to",
            &format!("{remote_name}/{branch}"),
        ])
        .current_dir(repo)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn git_output(repo: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).current_dir(repo).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn is_repo_dirty(repo: &Path) -> bool {
    Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(repo)
        .output()
        .map(|o| !o.stdout.is_empty())
        .unwrap_or(false)
}

fn parse_ninja_step(line: &str) -> Option<(usize, usize)> {
    let rest = line.strip_prefix('[')?;
    let end = rest.find(']')?;
    let inside = &rest[..end];
    let (a, b) = inside.split_once('/')?;
    let cur = a.trim().parse::<usize>().ok()?;
    let tot = b.trim().parse::<usize>().ok()?;
    if tot > 0 && cur <= tot {
        Some((cur, tot))
    } else {
        None
    }
}

fn github_http_client() -> Result<reqwest::blocking::Client, reqwest::Error> {
    reqwest::blocking::Client::builder()
        .user_agent("expd-updater/2.0")
        .timeout(Duration::from_secs(15))
        .build()
}

fn query_latest_release_info(slug: &str) -> (String, bool) {
    match find_prebuilt_release_asset(slug) {
        Some((tag, _, _)) => (tag, true),
        None => (String::new(), false),
    }
}

fn find_prebuilt_release_asset(slug: &str) -> Option<(String, String, String)> {
    let client = github_http_client().ok()?;
    let resp = client
        .get(format!("https://api.github.com/repos/{slug}/releases/latest"))
        .send()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: serde_json::Value = resp.json().ok()?;
    let tag = val.get("tag_name").and_then(|v| v.as_str())?.to_string();
    let assets = val.get("assets").and_then(|v| v.as_array())?;
    for a in assets {
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let low = name.to_lowercase();
        if (low.contains("linux") || low.contains("x86_64") || low == "expd")
            && !low.ends_with(".sha256")
            && !low.ends_with(".sig")
            && let Some(url) = a.get("browser_download_url").and_then(|v| v.as_str())
        {
            return Some((tag, url.to_string(), name.to_string()));
        }
    }
    None
}

fn find_file_named(dir: &Path, target: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.file_name().and_then(|n| n.to_str()) == Some(target) {
            return Some(p);
        }
        if p.is_dir()
            && let Some(found) = find_file_named(&p, target)
        {
            return Some(found);
        }
    }
    None
}

fn restart_self(repo: &Path) {
    let candidate = repo.join("build").join("expd");
    let exe = if candidate.exists() {
        candidate
    } else {
        std::env::current_exe().unwrap_or_else(|_| PathBuf::from("expd"))
    };
    let _ = Command::new(exe)
        .arg("--replace")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_github_urls_and_slugs() {
        assert_eq!(
            normalize_github_repo("https://github.com/TheBrunoRM/expd.git"),
            Some("TheBrunoRM/expd".into())
        );
        assert_eq!(
            normalize_github_repo("git@github.com:TheBrunoRM/expd.git"),
            Some("TheBrunoRM/expd".into())
        );
        assert_eq!(
            normalize_github_repo("AngelCMHxD/expd/"),
            Some("AngelCMHxD/expd".into())
        );
        assert_eq!(normalize_github_repo("not a repo"), None);
    }

    #[test]
    fn parses_ninja_progress_steps() {
        assert_eq!(parse_ninja_step("[12/34] Building CXX object foo.o"), Some((12, 34)));
        assert_eq!(parse_ninja_step("Compiling expressive-core"), None);
    }
}
