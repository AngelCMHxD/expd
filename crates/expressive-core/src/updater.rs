use serde::Serialize;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tracing::{info, warn};

use crate::config::ShellConfig;

pub const UPSTREAM_REPO: &str = "AngelCMHxD/expd";
const BG_BASE_INTERVAL_SECS: u64 = 180;
const BG_MAX_BACKOFF_SECS: u64 = 3600;

#[derive(Debug, Default, Clone)]
struct BackgroundRetryState {
    consecutive_failures: u32,
    next_allowed_at: Option<Instant>,
    last_failed_target_commit: Option<String>,
}

impl BackgroundRetryState {
    fn backoff_duration(consecutive_failures: u32) -> Duration {
        let shift = consecutive_failures.min(5);
        let secs = BG_BASE_INTERVAL_SECS
            .saturating_mul(1u64 << shift)
            .min(BG_MAX_BACKOFF_SECS);
        Duration::from_secs(secs)
    }

    fn should_wait(&self, now: Instant) -> bool {
        self.next_allowed_at.is_some_and(|t| now < t)
    }

    fn is_failed_commit(&self, sha: &str) -> bool {
        !sha.is_empty()
            && self
                .last_failed_target_commit
                .as_deref()
                .is_some_and(|s| s == sha)
    }

    fn record_failure(&mut self, now: Instant, target_commit: Option<String>) -> Duration {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        let delay = Self::backoff_duration(self.consecutive_failures);
        self.next_allowed_at = Some(now + delay);
        if let Some(sha) = target_commit
            && !sha.is_empty()
        {
            self.last_failed_target_commit = Some(sha);
        }
        delay
    }

    fn reset(&mut self) {
        self.consecutive_failures = 0;
        self.next_allowed_at = None;
        self.last_failed_target_commit = None;
    }
}

pub type ToastFn = Arc<dyn Fn(&str, &str) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BranchEntry {
    pub name: String,
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    #[serde(rename = "isDefault")]
    pub is_default: bool,
    #[serde(rename = "isLocal")]
    pub is_local: bool,
}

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
    #[serde(rename = "runningExe")]
    pub running_exe: String,
    #[serde(rename = "installPrefix")]
    pub install_prefix: String,
    #[serde(rename = "duplicateInstalls")]
    pub duplicate_installs: Vec<String>,
    #[serde(rename = "pathShadowWarning")]
    pub path_shadow_warning: String,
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
    #[serde(rename = "activeBranch")]
    pub active_branch: String,
    #[serde(rename = "selectedBranch")]
    pub selected_branch: String,
    #[serde(rename = "branchSwitchRequired")]
    pub branch_switch_required: bool,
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
    pub branches: Vec<BranchEntry>,
    #[serde(rename = "branchesLoading")]
    pub branches_loading: bool,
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
            running_exe: String::new(),
            install_prefix: String::new(),
            duplicate_installs: Vec::new(),
            path_shadow_warning: String::new(),
            branch: String::new(),
            local_commit: String::new(),
            local_commit_subject: String::new(),
            local_dirty: false,
            active_source: UPSTREAM_REPO.into(),
            selected_source: UPSTREAM_REPO.into(),
            active_branch: "main".into(),
            selected_branch: "main".into(),
            branch_switch_required: false,
            fork_switch_required: false,
            update_available: false,
            commits_behind: 0,
            commits_ahead: 0,
            remote_commit: String::new(),
            release_tag: String::new(),
            has_prebuilt_release: false,
            branches: Vec::new(),
            branches_loading: false,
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
    bg_retry: Arc<Mutex<BackgroundRetryState>>,
}

impl UpdatesHandle {
    pub fn spawn(cfg: Arc<Mutex<ShellConfig>>, toast: ToastFn) -> Arc<Self> {
        let initial = {
            let snap = cfg.lock().map(|c| c.clone()).unwrap_or_default();
            let st = inspect_local_state(&snap, UpdatesState::default());
            if !st.path_shadow_warning.is_empty() {
                warn!("updater: {}", st.path_shadow_warning);
            }
            let cur_exe = std::env::current_exe().ok();
            let repo_path_opt = (!st.repo_path.is_empty()).then(|| PathBuf::from(&st.repo_path));
            if has_unconfigured_system_repo_mismatch(
                cur_exe.as_deref(),
                repo_path_opt.as_deref(),
                st.running_from_local_repo,
                &snap.updates.repo_path,
            ) {
                warn!(
                    "updater: running system binary {} while auto-detected repo at {} (updates.repo_path is empty); background auto-updates will switch to ~/.local/bin/expd instead of invoking pkexec",
                    st.running_exe,
                    st.repo_path
                );
            }
            st
        };
        let (state_tx, state_rx) = watch::channel(initial.clone());
        let handle = Arc::new(Self {
            state_rx,
            state_tx,
            state_lock: Arc::new(Mutex::new(initial)),
            cfg,
            toast,
            in_progress: Arc::new(AtomicBool::new(false)),
            bg_retry: Arc::new(Mutex::new(BackgroundRetryState::default())),
        });

        // Background auto-updater & initial fork/update check
        let bg = Arc::clone(&handle);
        std::thread::Builder::new()
            .name("expd-updater".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(12));
                bg.fetch_branches_sync();
                bg.check_updates_sync(false);
                loop {
                    std::thread::sleep(Duration::from_secs(BG_BASE_INTERVAL_SECS));
                    let (dev_mode, auto_compile) = bg
                        .cfg
                        .lock()
                        .map(|c| (c.updates.dev_mode, c.updates.auto_compile))
                        .unwrap_or((false, false));
                    if dev_mode && auto_compile {
                        if bg
                            .bg_retry
                            .lock()
                            .map(|r| r.should_wait(Instant::now()))
                            .unwrap_or(false)
                        {
                            continue;
                        }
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
        let mut source_changed = false;
        self.update_state(|st| {
            let prev_source = st.selected_source.clone();
            let next = inspect_local_state(&snap, st.clone());
            source_changed = !prev_source.eq_ignore_ascii_case(&next.selected_source);
            *st = next;
        });
        if source_changed {
            self.reset_bg_retry();
        }
    }

    fn reset_bg_retry(&self) {
        if let Ok(mut retry) = self.bg_retry.lock() {
            retry.reset();
        }
    }

    fn record_bg_failure(&self, manual: bool, target_commit: Option<String>) {
        if manual {
            return;
        }
        if let Ok(mut retry) = self.bg_retry.lock() {
            let delay = retry.record_failure(Instant::now(), target_commit);
            warn!(
                "updater: background auto-update failed (attempt {}); backing off for {}s",
                retry.consecutive_failures,
                delay.as_secs()
            );
        }
    }

    pub fn fetch_branches_async(self: &Arc<Self>) {
        let h = Arc::clone(self);
        std::thread::Builder::new()
            .name("expd-branches".into())
            .spawn(move || h.fetch_branches_sync())
            .ok();
    }

    pub fn fetch_forks_async(self: &Arc<Self>) {
        self.fetch_branches_async();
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

    fn fetch_branches_sync(&self) {
        self.update_state(|st| {
            st.branches_loading = true;
        });

        let snap = self.cfg.lock().map(|c| c.clone()).unwrap_or_default();
        let mut branches: Vec<BranchEntry> = Vec::new();
        let mut seen = std::collections::HashSet::<String>::new();

        fn push_unique_branch(
            branches: &mut Vec<BranchEntry>,
            seen: &mut std::collections::HashSet<String>,
            entry: BranchEntry,
        ) {
            let key = entry.name.to_lowercase();
            if seen.insert(key) {
                branches.push(entry);
            }
        }

        // 1. Always include `main` first
        push_unique_branch(
            &mut branches,
            &mut seen,
            BranchEntry {
                name: "main".into(),
                commit_sha: String::new(),
                is_default: true,
                is_local: false,
            },
        );

        // 2. Include local branches and `origin/*` tracking refs (works offline too)
        if let Some(repo) = resolve_repo_dir(&snap) {
            if let Some(raw) = git_output(&repo, &["for-each-ref", "--format=%(refname:short)", "refs/remotes/origin"]) {
                for line in raw.lines() {
                    let trimmed = line.trim();
                    if let Some(name) = trimmed.strip_prefix("origin/")
                        && !name.is_empty()
                        && name != "HEAD"
                    {
                        if let Some(existing) = branches.iter_mut().find(|b| b.name.eq_ignore_ascii_case(name)) {
                            existing.is_local = true;
                        } else {
                            push_unique_branch(
                                &mut branches,
                                &mut seen,
                                BranchEntry {
                                    name: name.to_string(),
                                    commit_sha: String::new(),
                                    is_default: name == "main",
                                    is_local: true,
                                },
                            );
                        }
                    }
                }
            }
        }

        // 3. Fetch live branch list from GitHub API for AngelCMHxD/expd
        match github_http_client() {
            Ok(client) => {
                let url = format!("https://api.github.com/repos/{UPSTREAM_REPO}/branches?per_page=100");
                match client.get(&url).send() {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(val) = resp.json::<serde_json::Value>()
                            && let Some(arr) = val.as_array()
                        {
                            for item in arr {
                                let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
                                    continue;
                                };
                                let sha = item
                                    .get("commit")
                                    .and_then(|c| c.get("sha"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .chars()
                                    .take(7)
                                    .collect::<String>();
                                if let Some(existing) = branches.iter_mut().find(|b| b.name.eq_ignore_ascii_case(name)) {
                                    if !sha.is_empty() {
                                        existing.commit_sha = sha;
                                    }
                                } else {
                                    push_unique_branch(
                                        &mut branches,
                                        &mut seen,
                                        BranchEntry {
                                            name: name.to_string(),
                                            commit_sha: sha,
                                            is_default: name == "main",
                                            is_local: false,
                                        },
                                    );
                                }
                            }
                        }
                    }
                    Ok(resp) => {
                        tracing::warn!("updater: GitHub branches query returned HTTP {} for {}", resp.status(), url);
                    }
                    Err(err) => {
                        tracing::warn!("updater: failed to fetch GitHub branches: {err}");
                    }
                }
            }
            Err(err) => {
                tracing::warn!("updater: failed to build HTTP client for branches: {err}");
            }
        }

        // Keep `main` first, then sort remaining branches alphabetically
        if branches.len() > 2 {
            branches[1..].sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }

        self.update_state(|st| {
            st.branches = branches;
            st.branches_loading = false;
        });
    }

    #[allow(dead_code)]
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
        if manual {
            self.reset_bg_retry();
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

        let selected = UPSTREAM_REPO.to_string();
        let branch = self
            .state_lock
            .lock()
            .map(|s| s.selected_branch.clone())
            .ok()
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "main".into());

        // Check latest GitHub release only when tracking `main`
        let (release_tag, has_prebuilt) = if branch == "main" {
            query_latest_release_info(&selected)
        } else {
            (String::new(), false)
        };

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
        if manual {
            self.reset_bg_retry();
        }

        // In background auto-compile mode, silently skip when no local repo exists or the
        // working tree is dirty so we never auto-clone unexpectedly or flicker the UI every 3m.
        let initial_repo_opt = resolve_repo_dir(&snap);
        if !manual {
            match initial_repo_opt.as_ref() {
                None => {
                    self.update_state(|st| {
                        let refreshed = inspect_local_state(&snap, st.clone());
                        *st = refreshed;
                    });
                    return;
                }
                Some(repo) if is_repo_dirty(repo) => {
                    self.update_state(|st| {
                        let refreshed = inspect_local_state(&snap, st.clone());
                        *st = refreshed;
                    });
                    return;
                }
                Some(_) => {}
            }
        }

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

        let (selected, fork_switch, repo_opt, default_branch, known_behind, has_prebuilt_cached) = {
            let st = self.state_lock.lock().unwrap();
            let br = if st.selected_branch.is_empty() {
                "main".to_string()
            } else {
                st.selected_branch.clone()
            };
            let has_prebuilt = st.has_prebuilt_release && br == "main";
            (
                UPSTREAM_REPO.to_string(),
                st.branch_switch_required,
                initial_repo_opt,
                br,
                st.commits_behind,
                has_prebuilt,
            )
        };

        // Decide whether to download a prebuilt binary, rebuild the local checkout directly,
        // or pull remote updates and build from source.
        // If no local git repo exists and no prebuilt release binary is available on the selected fork,
        // automatically clone into the managed source directory (~/.local/share/expd/src) so switching
        // forks and updating is completely plug-and-play.
        let running_from_local = self
            .state_lock
            .lock()
            .map(|s| s.running_from_local_repo)
            .unwrap_or(false);
        let prefer_prebuilt = !snap.updates.dev_mode && !running_from_local;
        let local_rebuild_only = should_run_local_rebuild_only(
            manual,
            fork_switch,
            known_behind,
            repo_opt.is_some(),
            prefer_prebuilt && has_prebuilt_cached,
        );

        if !local_rebuild_only
            && prefer_prebuilt
            && let Some((tag, asset_url, asset_name)) = find_prebuilt_release_asset(&selected)
        {
            if self.apply_prebuilt_release(&selected, &tag, &asset_url, &asset_name) {
                return;
            }
            if repo_opt.is_none() {
                return;
            }
        }

        let (repo, freshly_cloned) = match repo_opt {
            Some(r) => (r, false),
            None => {
                (self.toast)(
                    "Updating expd",
                    &format!("Cloning {selected} to build update in background…"),
                );
                let Some(cloned) = self.clone_managed_repo(&selected, &default_branch, manual) else {
                    return;
                };
                (cloned, true)
            }
        };

        // Pure local rebuild (manual click when not switching forks and no remote commits to pull):
        // never run git fetch/merge/reset and never reject unpushed commits or uncommitted edits.
        if local_rebuild_only {
            let build_dir = repo.join("build");
            (self.toast)(
                "Rebuilding expd",
                "Compiling your local checkout (local commits and changes preserved)…",
            );
            if !self.run_progress_build(&repo, &build_dir) {
                self.fail_update("Build failed. Check compiler logs.", true);
                return;
            }
            self.reset_bg_retry();
            let restart_exe = self.sync_installed_binary(&repo, &build_dir, true);
            self.update_state(|st| {
                let refreshed = inspect_local_state(&snap, st.clone());
                *st = refreshed;
                st.busy = false;
                st.stage = "restarting".into();
                st.progress = 1.0;
                st.status_text = "Local build complete — restarting shell…".into();
                st.detail_text.clear();
            });
            info!(
                "updater: local rebuild complete; restarting via {}",
                restart_exe.display()
            );
            restart_self(&restart_exe);
            return;
        }

        // Never overwrite uncommitted changes when pulling or switching forks!
        if !freshly_cloned && is_repo_dirty(&repo) {
            self.fail_update(
                "Local repo has uncommitted changes. Commit or stash them before pulling remote updates.",
                manual,
            );
            return;
        }

        let mut behind = 0usize;
        let mut target_commit: Option<String> = None;
        let mut needs_compile = freshly_cloned
            || fork_switch
            || !repo.join("build").join("expd").exists();

        if !freshly_cloned {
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
                    self.record_bg_failure(manual, None);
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
                    self.record_bg_failure(manual, None);
                    self.fail_update(&format!("git fetch failed: {err}"), manual);
                    return;
                }
            }

            target_commit = git_output(&repo, &["rev-parse", "FETCH_HEAD"]);

            let counts = git_output(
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
            let ahead = counts.0;
            behind = counts.1;

            if !fork_switch && behind == 0 && (running_from_local || !manual) {
                self.reset_bg_retry();
                self.update_state(|st| {
                    st.busy = false;
                    st.stage = "done".into();
                    st.progress = 1.0;
                    st.update_available = false;
                    st.commits_behind = 0;
                    st.commits_ahead = ahead;
                    st.status_text = if running_from_local {
                        format!("Already up to date with {selected}")
                    } else {
                        format!("Already up to date with {selected} (running system install)")
                    };
                    st.detail_text.clear();
                });
                if manual {
                    (self.toast)(
                        "Updater",
                        &format!("expd is already up to date with {selected}."),
                    );
                }
                return;
            }

            if !manual
                && let Some(ref sha) = target_commit
                && self
                    .bg_retry
                    .lock()
                    .map(|r| r.is_failed_commit(sha))
                    .unwrap_or(false)
            {
                self.update_state(|st| {
                    st.busy = false;
                    st.stage = "idle".into();
                    st.progress = 0.0;
                    st.commits_behind = behind;
                    st.commits_ahead = ahead;
                    st.update_available = behind > 0;
                    st.detail_text.clear();
                });
                return;
            }

            if ahead > 0 && !force_switch {
                self.record_bg_failure(manual, target_commit.clone());
                let msg = if fork_switch {
                    format!(
                        "Local branch has {ahead} unpushed commit(s). Push or use Force switch to change source."
                    )
                } else {
                    format!(
                        "Local branch diverged ({ahead} local, {behind} remote commit(s)). Merge or rebase in git before pulling."
                    )
                };
                self.fail_update(&msg, manual);
                return;
            }

            let changed_files =
                git_output(&repo, &["diff", "--name-only", "HEAD..FETCH_HEAD"]).unwrap_or_default();
            if should_compile_after_fetch(
                needs_compile,
                behind,
                manual,
                running_from_local,
                &changed_files,
            ) {
                needs_compile = true;
            }

            // Apply git update cleanly (ff-only when same branch; checkout -B when switching branches)
            let git_ok = if !fork_switch && ahead == 0 {
                Command::new("git")
                    .args(["merge", "--ff-only", "FETCH_HEAD"])
                    .current_dir(&repo)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            } else {
                Command::new("git")
                    .args(["checkout", "-B", &default_branch, "FETCH_HEAD"])
                    .current_dir(&repo)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            };
            if !git_ok {
                self.record_bg_failure(manual, target_commit.clone());
                self.fail_update("Failed to apply git update (branch diverged).", manual);
                return;
            }
        }

        // Keep a dedicated `expd-source` remote pointing to the active fork so active_source tracks cleanly
        let _ = update_tracking_source_remote(&repo, &selected, &default_branch);

        let build_dir = repo.join("build");
        if needs_compile {
            if !freshly_cloned {
                (self.toast)(
                    "Updating expd",
                    &format!("Building update from {selected} in background…"),
                );
            }
            if !self.run_progress_build(&repo, &build_dir) {
                self.record_bg_failure(manual, target_commit.clone());
                self.fail_update("Build failed. Check compiler logs.", manual);
                return;
            }
        } else {
            let msg = if behind > 0 {
                format!("Pulled {behind} QML commit(s) from {selected} — reloading…")
            } else {
                format!("Reloading expd from {selected}…")
            };
            (self.toast)("Updating expd", &msg);
        }

        self.reset_bg_retry();

        // Install/sync the updated binary back into the active installation path when not running
        // directly from `<repo>/build/expd` (e.g. ~/.local/bin/expd symlink or system /usr/bin/expd).
        let restart_exe = self.sync_installed_binary(&repo, &build_dir, manual);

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

        info!(
            "updater: update from {selected} complete; restarting via {}",
            restart_exe.display()
        );
        restart_self(&restart_exe);
    }

    fn clone_managed_repo(&self, selected: &str, branch: &str, manual: bool) -> Option<PathBuf> {
        let Some(target_dir) = managed_repo_dir() else {
            self.fail_update("Could not determine home directory for managed checkout.", manual);
            return None;
        };

        if target_dir.exists() && !target_dir.join(".git").exists() {
            let _ = std::fs::remove_dir_all(&target_dir);
        }
        if let Some(parent) = target_dir.parent()
            && let Err(err) = std::fs::create_dir_all(parent)
        {
            self.fail_update(
                &format!("Failed to create {}: {err}", parent.display()),
                manual,
            );
            return None;
        }

        let clone_url = format!("https://github.com/{selected}.git");
        self.update_state(|st| {
            st.stage = "downloading".into();
            st.progress = 0.08;
            st.status_text = format!("Cloning {selected} ({branch})…");
            st.detail_text = target_dir.to_string_lossy().to_string();
        });

        let target_str = target_dir.to_string_lossy().to_string();
        let run_clone = |with_branch: bool| -> Result<std::process::Output, std::io::Error> {
            let mut cmd = Command::new("git");
            cmd.arg("clone");
            if with_branch && !branch.is_empty() {
                cmd.args(["--branch", branch]);
            }
            cmd.args([&clone_url, &target_str]);
            cmd.output()
        };

        let out = match run_clone(true) {
            Ok(o) if o.status.success() => o,
            _ => {
                let _ = std::fs::remove_dir_all(&target_dir);
                match run_clone(false) {
                    Ok(o) => o,
                    Err(err) => {
                        self.fail_update(&format!("git clone failed: {err}"), manual);
                        return None;
                    }
                }
            }
        };

        if !out.status.success() || !target_dir.join(".git").exists() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let _ = std::fs::remove_dir_all(&target_dir);
            self.fail_update(
                if err.is_empty() {
                    "git clone failed."
                } else {
                    &err
                },
                manual,
            );
            return None;
        }

        self.update_state(|st| {
            st.repo_detected = true;
            st.repo_path = target_str;
            st.progress = 0.18;
        });

        Some(target_dir)
    }

    fn sync_installed_binary(&self, repo: &Path, build_dir: &Path, manual: bool) -> PathBuf {
        let built_bin = build_dir.join("expd");
        let Ok(cur_exe) = std::env::current_exe() else {
            return built_bin;
        };
        let canon_exe = std::fs::canonicalize(&cur_exe).unwrap_or_else(|_| cur_exe.clone());
        let canon_repo = std::fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());

        // Case 1: Already running from `<repo>/build/expd` (directly or via symlink).
        if canon_exe.starts_with(&canon_repo) {
            return built_bin;
        }

        // Case 2: Running from a user-writable path (e.g. ~/.local/bin/expd) -> atomically replace
        // with a symlink to `<repo>/build/expd` so `/proc/self/exe` resolves `<repo>/qml` directly.
        if is_parent_writable(&cur_exe) && replace_with_symlink(&built_bin, &cur_exe) {
            info!(
                "updater: linked {} -> {}",
                cur_exe.display(),
                built_bin.display()
            );
            return cur_exe;
        }

        // Case 3: Running from a system prefix (e.g. /usr/bin/expd or /usr/local/bin/expd) ->
        // only prompt `pkexec cmake --install` during an explicit manual update.
        // Background auto-updates never invoke polkit and fall back directly to linking
        // ~/.local/bin/expd -> <repo>/build/expd. Explicit manual retries may prompt again.
        if let Some(prefix) = install_prefix_for_exe(&cur_exe) {
            if should_prompt_system_install(manual) {
                self.update_state(|st| {
                    st.stage = "installing".into();
                    st.progress = 0.96;
                    st.status_text = format!("Installing update to {}…", prefix.display());
                    st.detail_text = cur_exe.to_string_lossy().to_string();
                });
                let installed = Command::new("pkexec")
                    .args([
                        "cmake",
                        "--install",
                        &build_dir.to_string_lossy(),
                        "--prefix",
                        &prefix.to_string_lossy(),
                    ])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if installed {
                    info!(
                        "updater: installed updated build into {}",
                        prefix.display()
                    );
                    return cur_exe;
                }
                warn!(
                    "updater: system install to {} was skipped or cancelled; switching to local build",
                    prefix.display()
                );
                (self.toast)(
                    "Updater",
                    &format!(
                        "System install to {} was skipped — switching to local build (~/.local/bin/expd).",
                        prefix.display()
                    ),
                );
            } else {
                warn!(
                    "updater: skipping pkexec install to {} during background update; switching to local build",
                    prefix.display()
                );
            }
        }

        // Fallback: keep ~/.local/bin/expd linked to the newly built binary.
        if let Some(home) = dirs::home_dir() {
            let local_bin = home.join(".local/bin/expd");
            if let Some(parent) = local_bin.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = replace_with_symlink(&built_bin, &local_bin);
        }
        built_bin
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

        restart_self(&target_bin);
        true
    }

    fn run_cargo_progress_build(&self, repo: &Path, jobs: &str) -> bool {
        self.update_state(|st| {
            st.stage = "compiling".into();
            st.progress = 0.25;
            st.status_text = "Compiling Rust core (shell stays active)…".into();
            st.detail_text = "Starting Cargo release build…".into();
        });

        let mut cmd = Command::new("nice");
        cmd.args([
            "-n",
            "15",
            "ionice",
            "-c",
            "3",
            "cargo",
            "build",
            "--release",
            "-p",
            "expressive-ffi",
            "-j",
            jobs,
        ])
        .current_dir(repo)
        .env("CARGO_TERM_COLOR", "never")
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

        let child = cmd.spawn().or_else(|_| {
            Command::new("cargo")
                .args([
                    "build",
                    "--release",
                    "-p",
                    "expressive-ffi",
                    "-j",
                    jobs,
                ])
                .current_dir(repo)
                .env("CARGO_TERM_COLOR", "never")
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
        });

        let Ok(mut child) = child else {
            return false;
        };

        let done = Arc::new(AtomicBool::new(false));
        let current_label = Arc::new(Mutex::new(String::from("Compiling Rust crates")));
        let started_at = Instant::now();

        let ticker_done = Arc::clone(&done);
        let ticker_label = Arc::clone(&current_label);
        let ticker_state = Arc::clone(&self.state_lock);
        let ticker_tx = self.state_tx.clone();
        let ticker_handle = std::thread::spawn(move || {
            while !ticker_done.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(900));
                if ticker_done.load(Ordering::Relaxed) {
                    break;
                }
                let elapsed = started_at.elapsed().as_secs();
                let label = ticker_label
                    .lock()
                    .ok()
                    .map(|g| g.clone())
                    .unwrap_or_else(|| "Compiling Rust crates".to_string());
                let ceiling = cargo_phase_ceiling(&label);
                if let Ok(mut st) = ticker_state.lock() {
                    if st.progress < ceiling {
                        st.progress = (st.progress + (ceiling - st.progress) * 0.08).min(ceiling);
                    }
                    st.detail_text = format!("{label} ({elapsed}s)");
                    let _ = ticker_tx.send(st.clone());
                }
            }
        });

        if let Some(err_pipe) = child.stderr.take() {
            let reader = BufReader::new(err_pipe);
            let mut crates_compiled: usize = 0;
            for line in reader.lines().map_while(Result::ok) {
                let t = line.trim();
                if t.starts_with("Compiling ")
                    || t.starts_with("Checking ")
                    || t.starts_with("Updating ")
                    || t.starts_with("Downloading ")
                    || t.starts_with("Finished ")
                {
                    if t.starts_with("Compiling ") {
                        crates_compiled += 1;
                    }
                    if let Ok(mut lbl) = current_label.lock() {
                        *lbl = t.to_string();
                    }
                    let elapsed = started_at.elapsed().as_secs();
                    self.update_state(|st| {
                        st.progress = compute_cargo_progress(st.progress, crates_compiled, t);
                        if t.starts_with("Compiling ") {
                            st.status_text = format!("Compiling Rust core ({crates_compiled} crate{})…", if crates_compiled == 1 { "" } else { "s" });
                        } else if t.starts_with("Downloading ") {
                            st.status_text = "Downloading Rust dependencies…".into();
                        } else if t.starts_with("Finished ") {
                            st.status_text = "Rust core built — compiling Qt host…".into();
                        }
                        st.detail_text = if elapsed > 0 && !t.starts_with("Finished ") {
                            format!("{t} ({elapsed}s)")
                        } else {
                            t.to_string()
                        };
                    });
                }
            }
        }

        done.store(true, Ordering::Relaxed);
        let _ = ticker_handle.join();
        let ok = child.wait().map(|s| s.success()).unwrap_or(false);
        if ok {
            self.update_state(|st| {
                st.progress = st.progress.max(0.80);
                st.status_text = "Compiling Qt host & linking expd…".into();
            });
        }
        ok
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

        // Run Cargo directly first so output streams live (Ninja otherwise buffers
        // the entire Rust build until completion), covering progress 0.25 -> 0.80.
        if !self.run_cargo_progress_build(repo, &jobs) {
            return false;
        }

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
                    if !t.is_empty() && t.len() < 140 && let Ok(mut st) = state_lock.lock() {
                        st.detail_text = t.to_string();
                        let _ = state_tx.send(st.clone());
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
                        st.progress = st.progress.max(0.80 + 0.17 * frac);
                        st.status_text = format!("Compiling Qt host ({cur}/{total})…");
                        st.detail_text = t.to_string();
                    });
                } else if t.starts_with('[') && t.contains('%') {
                    // Makefile `[ 45%] Building CXX ...`
                    if let Some(pct_end) = t.find('%')
                        && let Ok(pct) = t[1..pct_end].trim().parse::<f64>()
                    {
                        self.update_state(|st| {
                            st.progress = st.progress.max(0.80 + 0.17 * (pct / 100.0).clamp(0.0, 1.0));
                            st.status_text = format!("Compiling Qt host ({pct:.0}%)…");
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

pub fn managed_repo_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".local/share/expd/src"))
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
    // 1. Check if the running binary itself lives inside `<repo>/build/expd` (follows symlinks).
    if let Ok(exe) = std::env::current_exe()
        && let Ok(canon) = std::fs::canonicalize(&exe)
        && let Some(parent) = canon.parent().and_then(|p| p.parent())
        && parent.join(".git").exists()
    {
        return Some(parent.to_path_buf());
    }
    // 2. Check the compile-time source checkout (helps when installed via `cmake --install` to /usr/bin).
    if let Some(compile_repo) = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        && compile_repo.join(".git").exists()
    {
        return Some(compile_repo.to_path_buf());
    }
    // 3. Check common checkout directories and the updater's managed checkout.
    if let Some(home) = dirs::home_dir() {
        for rel in [
            "Projects/expd",
            "projects/expd",
            "expd",
            "src/expd",
            "dev/expd",
            "Dev/expd",
            "repos/expd",
            "code/expd",
            "Code/expd",
            "git/expd",
            ".local/share/expd/src",
        ] {
            let candidate = home.join(rel);
            if candidate.join(".git").exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn is_parent_writable(path: &Path) -> bool {
    let Some(dir) = path.parent() else {
        return false;
    };
    let probe = dir.join(format!(".expd-write-test-{}", std::process::id()));
    match std::fs::File::create(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn replace_with_symlink(target: &Path, link_path: &Path) -> bool {
    #[cfg(unix)]
    {
        let Some(parent) = link_path.parent() else {
            return false;
        };
        let tmp = parent.join(format!(".expd-link-{}", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        if std::os::unix::fs::symlink(target, &tmp).is_err() {
            return false;
        }
        if std::fs::rename(&tmp, link_path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return false;
        }
        true
    }
    #[cfg(not(unix))]
    {
        let _ = (target, link_path);
        false
    }
}

fn should_prompt_system_install(manual: bool) -> bool {
    manual
}

fn should_run_local_rebuild_only(
    manual: bool,
    fork_switch: bool,
    known_behind: usize,
    repo_detected: bool,
    use_prebuilt_release: bool,
) -> bool {
    manual && !fork_switch && known_behind == 0 && repo_detected && !use_prebuilt_release
}

fn should_compile_after_fetch(
    already_needs_compile: bool,
    behind: usize,
    manual: bool,
    running_from_local: bool,
    changed_files: &str,
) -> bool {
    if already_needs_compile {
        return true;
    }
    // Manual rebuild/sync from a system install at behind == 0 must run an incremental build
    // so we never reinstall a stale `build/expd` or show "Pulled 0 QML commit(s)".
    if manual && behind == 0 && !running_from_local {
        return true;
    }
    changed_files.lines().any(|f| {
        f.starts_with("crates/")
            || f.starts_with("host/")
            || f == "CMakeLists.txt"
            || f.starts_with("Cargo.")
    })
}

fn install_prefix_for_exe(exe: &Path) -> Option<PathBuf> {
    let bin_dir = exe.parent()?;
    if bin_dir.file_name().and_then(|n| n.to_str()) != Some("bin") {
        return None;
    }
    let prefix = bin_dir.parent()?;
    let p_str = prefix.to_string_lossy();
    if p_str == "/usr" || p_str == "/usr/local" {
        Some(prefix.to_path_buf())
    } else {
        None
    }
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        (meta.permissions().mode() & 0o111) != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn find_expd_installs_in_dirs(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut seen_canon = std::collections::HashSet::<PathBuf>::new();
    for dir in dirs {
        let candidate = dir.join("expd");
        if !is_executable_file(&candidate) {
            continue;
        }
        let canon = std::fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
        if seen_canon.insert(canon) {
            found.push(candidate);
        }
    }
    found
}

fn discover_expd_installs(path_env: Option<&str>, home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(raw_path) = path_env {
        for dir in std::env::split_paths(raw_path) {
            if !dir.as_os_str().is_empty() && !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    if let Some(h) = home {
        let local_bin = h.join(".local/bin");
        if !dirs.contains(&local_bin) {
            dirs.push(local_bin);
        }
    }
    for sys_dir in [PathBuf::from("/usr/local/bin"), PathBuf::from("/usr/bin")] {
        if !dirs.contains(&sys_dir) {
            dirs.push(sys_dir);
        }
    }
    find_expd_installs_in_dirs(&dirs)
}

fn pretty_display_path(path: &Path, home: Option<&Path>) -> String {
    if let Some(h) = home
        && let Ok(rel) = path.strip_prefix(h)
    {
        return format!("~/{}", rel.display());
    }
    path.display().to_string()
}

fn describe_install_warning(
    cur_exe: Option<&Path>,
    installs: &[PathBuf],
    home: Option<&Path>,
) -> String {
    if installs.len() <= 1 {
        return String::new();
    }
    let is_local = |p: &Path| home.is_some_and(|h| p.starts_with(h));
    let local_install = installs.iter().find(|p| is_local(p));
    let first = &installs[0];

    if install_prefix_for_exe(first).is_some()
        && let Some(local) = local_install
    {
        return format!(
            "Duplicate expd install: {} shadows {} in PATH. Remove the duplicate system binary or put ~/.local/bin earlier in PATH.",
            pretty_display_path(first, home),
            pretty_display_path(local, home),
        );
    }

    if let Some(exe) = cur_exe
        && install_prefix_for_exe(exe).is_some()
        && let Some(local) = local_install
    {
        return format!(
            "Running system install {} while {} also exists. Keep a single expd installation to avoid version mismatches.",
            pretty_display_path(exe, home),
            pretty_display_path(local, home),
        );
    }

    let listed = installs
        .iter()
        .map(|p| pretty_display_path(p, home))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "Multiple expd binaries detected ({listed}). Keep a single install in PATH to avoid running a stale binary."
    )
}

fn has_unconfigured_system_repo_mismatch(
    cur_exe: Option<&Path>,
    repo_opt: Option<&Path>,
    running_from_local: bool,
    repo_path_cfg: &str,
) -> bool {
    repo_path_cfg.trim().is_empty()
        && !running_from_local
        && repo_opt.is_some()
        && cur_exe.and_then(install_prefix_for_exe).is_some()
}

fn inspect_local_state(cfg: &ShellConfig, mut prev: UpdatesState) -> UpdatesState {
    let repo_opt = resolve_repo_dir(cfg);
    let cur_exe = std::env::current_exe().ok();
    let home = dirs::home_dir();
    let running_from_local = repo_opt.as_ref().is_some_and(|repo| {
        cur_exe
            .as_ref()
            .and_then(|e| std::fs::canonicalize(e).ok())
            .zip(std::fs::canonicalize(repo).ok())
            .is_some_and(|(exe, r)| exe.starts_with(&r))
    });

    let path_env = std::env::var("PATH").ok();
    let installs = discover_expd_installs(path_env.as_deref(), home.as_deref());
    prev.running_exe = cur_exe
        .as_deref()
        .map(|p| pretty_display_path(p, home.as_deref()))
        .unwrap_or_default();
    prev.install_prefix = cur_exe
        .as_deref()
        .and_then(install_prefix_for_exe)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    prev.duplicate_installs = if installs.len() > 1 {
        installs
            .iter()
            .map(|p| pretty_display_path(p, home.as_deref()))
            .collect()
    } else {
        Vec::new()
    };
    prev.path_shadow_warning =
        describe_install_warning(cur_exe.as_deref(), &installs, home.as_deref());

    prev.repo_detected = repo_opt.is_some();
    prev.repo_path = repo_opt
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    prev.running_from_local_repo = running_from_local;

    if let Some(ref repo) = repo_opt {
        prev.branch = git_output(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
        prev.local_commit =
            git_output(repo, &["rev-parse", "--short", "HEAD"]).unwrap_or_default();
        prev.local_commit_subject =
            git_output(repo, &["log", "-1", "--format=%s"]).unwrap_or_default();
        prev.local_dirty = is_repo_dirty(repo);
    }

    prev.active_source = UPSTREAM_REPO.to_string();
    prev.selected_source = UPSTREAM_REPO.to_string();
    let active_br = if prev.branch.is_empty() || prev.branch == "HEAD" {
        "main".to_string()
    } else {
        prev.branch.clone()
    };
    prev.active_branch = active_br.clone();
    let cfg_br = cfg.updates.branch.trim().to_string();
    prev.selected_branch = if cfg_br.is_empty() { active_br } else { cfg_br };
    prev.branch_switch_required = !prev.selected_branch.eq_ignore_ascii_case(&prev.active_branch);
    prev.fork_switch_required = prev.branch_switch_required;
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

fn restart_self(exe: &Path) {
    let bin = if exe.exists() {
        exe.to_path_buf()
    } else {
        std::env::current_exe().unwrap_or_else(|_| PathBuf::from("expd"))
    };
    let side_by_side = std::env::args().any(|a| a == "--side-by-side");

    #[cfg(target_os = "linux")]
    {
        let mut run = Command::new("systemd-run");
        run.args(["--user", "--collect", "--quiet"]);
        for key in [
            "WAYLAND_DISPLAY",
            "DISPLAY",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
            "XDG_CURRENT_DESKTOP",
            "XDG_SESSION_DESKTOP",
            "UMBRIEL_SOCKET",
            "LABWC_PID",
            "SWAYSOCK",
            "HYPRLAND_INSTANCE_SIGNATURE",
            "EXPRESSIVE_QML_DIR",
        ] {
            if let Ok(val) = std::env::var(key)
                && !val.is_empty()
            {
                run.arg(format!("--setenv={key}={val}"));
            }
        }
        run.arg("--").arg(&bin).arg("--replace");
        if side_by_side {
            run.arg("--side-by-side");
        }
        run.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(st) = run.status()
            && st.success()
        {
            return;
        }
    }

    let mut cmd = Command::new(&bin);
    cmd.arg("--replace");
    if side_by_side {
        cmd.arg("--side-by-side");
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    let _ = cmd.spawn();
}

fn cargo_phase_ceiling(current_label: &str) -> f64 {
    if current_label.contains("expressive-ffi") {
        0.79
    } else if current_label.contains("expressive-core") {
        0.70
    } else if current_label.starts_with("Downloading ") || current_label.starts_with("Updating ") {
        0.32
    } else {
        0.54
    }
}

fn compute_cargo_progress(cur: f64, crates_compiled: usize, line: &str) -> f64 {
    let target = if line.starts_with("Finished ") {
        0.80
    } else if line.contains("expressive-ffi") {
        0.72
    } else if line.contains("expressive-core") {
        0.55
    } else if line.starts_with("Compiling ") {
        let n = crates_compiled as f64;
        0.25 + 0.30 * (1.0 - (-n / 45.0).exp())
    } else if line.starts_with("Downloading ") || line.starts_with("Updating ") {
        (cur + 0.01).min(0.32)
    } else {
        cur
    };
    cur.max(target).min(0.80)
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

    #[test]
    fn cargo_progress_advances_monotonically_across_phases() {
        let p1 = compute_cargo_progress(0.25, 1, "Compiling serde v1.0.0");
        let p2 = compute_cargo_progress(p1, 20, "Compiling tokio v1.40.0");
        let p3 = compute_cargo_progress(p2, 21, "Compiling expressive-core v2.0.0");
        let p4 = compute_cargo_progress(p3, 22, "Compiling expressive-ffi v2.0.0");
        let p5 = compute_cargo_progress(p4, 22, "Finished `release` profile");
        assert!(p1 > 0.25 && p2 > p1);
        assert!(p3 >= 0.55 && p3 > p2);
        assert!(p4 >= 0.72 && p4 > p3);
        assert!((p5 - 0.80).abs() < f64::EPSILON);
        assert!(cargo_phase_ceiling("Compiling expressive-core v2.0.0") < 0.72);
        assert!(cargo_phase_ceiling("Compiling expressive-ffi v2.0.0") < 0.80);
    }

    #[test]
    fn detects_system_install_prefix_from_exe_path() {
        assert_eq!(
            install_prefix_for_exe(Path::new("/usr/bin/expd")),
            Some(PathBuf::from("/usr"))
        );
        assert_eq!(
            install_prefix_for_exe(Path::new("/usr/local/bin/expd")),
            Some(PathBuf::from("/usr/local"))
        );
        assert_eq!(
            install_prefix_for_exe(Path::new("/home/user/.local/bin/expd")),
            None
        );
    }

    #[test]
    fn prompts_system_install_only_on_manual_update() {
        assert!(!should_prompt_system_install(false));
        assert!(should_prompt_system_install(true));
    }

    #[test]
    fn runs_local_rebuild_only_for_manual_non_fork_zero_behind_source_repos() {
        assert!(should_run_local_rebuild_only(true, false, 0, true, false));
        assert!(!should_run_local_rebuild_only(false, false, 0, true, false));
        assert!(!should_run_local_rebuild_only(true, true, 0, true, false));
        assert!(!should_run_local_rebuild_only(true, false, 2, true, false));
        assert!(!should_run_local_rebuild_only(true, false, 0, false, false));
        assert!(!should_run_local_rebuild_only(true, false, 0, true, true));
    }

    #[test]
    fn compiles_on_manual_system_rebuild_even_at_zero_behind() {
        assert!(should_compile_after_fetch(false, 0, true, false, ""));
        assert!(!should_compile_after_fetch(false, 0, false, false, ""));
        assert!(!should_compile_after_fetch(
            false,
            2,
            false,
            true,
            "qml/Shell.qml\n"
        ));
        assert!(should_compile_after_fetch(
            false,
            1,
            false,
            true,
            "crates/expressive-core/src/updater.rs\n"
        ));
    }

    #[test]
    fn background_retry_backoff_and_failed_commit_skip() {
        let mut retry = BackgroundRetryState::default();
        let t0 = Instant::now();
        assert!(!retry.should_wait(t0));
        assert!(!retry.is_failed_commit("deadbeef"));

        let d1 = retry.record_failure(t0, Some("deadbeef".into()));
        assert_eq!(d1, Duration::from_secs(360));
        assert!(retry.should_wait(t0 + Duration::from_secs(180)));
        assert!(!retry.should_wait(t0 + Duration::from_secs(360)));
        assert!(retry.is_failed_commit("deadbeef"));
        assert!(!retry.is_failed_commit("cafebabe"));

        let d2 = retry.record_failure(t0, None);
        assert_eq!(d2, Duration::from_secs(720));
        assert!(retry.is_failed_commit("deadbeef"));

        for _ in 0..8 {
            retry.record_failure(t0, None);
        }
        assert_eq!(
            BackgroundRetryState::backoff_duration(retry.consecutive_failures),
            Duration::from_secs(BG_MAX_BACKOFF_SECS)
        );

        retry.reset();
        assert!(!retry.should_wait(t0));
        assert!(!retry.is_failed_commit("deadbeef"));
    }

    #[test]
    fn warns_when_system_install_shadows_local_bin_in_path() {
        let home = Path::new("/home/alice");
        let sys_local = PathBuf::from("/usr/local/bin/expd");
        let user_local = PathBuf::from("/home/alice/.local/bin/expd");

        assert!(describe_install_warning(Some(&sys_local), &[sys_local.clone()], Some(home)).is_empty());

        let msg = describe_install_warning(
            Some(&sys_local),
            &[sys_local.clone(), user_local.clone()],
            Some(home),
        );
        assert!(msg.contains("/usr/local/bin/expd"));
        assert!(msg.contains("~/.local/bin/expd"));
        assert!(msg.contains("shadows"));

        let rev = describe_install_warning(
            Some(&sys_local),
            &[user_local.clone(), sys_local.clone()],
            Some(home),
        );
        assert!(rev.contains("/usr/local/bin/expd"));
        assert!(rev.contains("~/.local/bin/expd"));
    }

    #[test]
    fn detects_unconfigured_system_prefix_repo_mismatch() {
        let sys_exe = Path::new("/usr/local/bin/expd");
        let local_exe = Path::new("/home/alice/Proyectos/expd/build/expd");
        let repo = Path::new("/home/alice/Proyectos/expd");

        assert!(has_unconfigured_system_repo_mismatch(
            Some(sys_exe),
            Some(repo),
            false,
            ""
        ));
        assert!(!has_unconfigured_system_repo_mismatch(
            Some(sys_exe),
            Some(repo),
            false,
            "/home/alice/Proyectos/expd"
        ));
        assert!(!has_unconfigured_system_repo_mismatch(
            Some(local_exe),
            Some(repo),
            true,
            ""
        ));
        assert!(!has_unconfigured_system_repo_mismatch(
            Some(sys_exe),
            None,
            false,
            ""
        ));
    }

    #[cfg(unix)]
    #[test]
    fn finds_duplicate_installs_and_deduplicates_identical_symlink_targets() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let root = std::env::temp_dir().join(format!(
            "expd-updater-path-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let dir_sys = root.join("usr-local-bin");
        let dir_usr = root.join("usr-bin");
        let dir_bin_alias = root.join("bin-alias");
        let dir_local = root.join("local-bin");
        let dir_build = root.join("repo/build");
        for d in [&dir_sys, &dir_usr, &dir_local, &dir_build] {
            std::fs::create_dir_all(d).unwrap();
        }
        symlink(&dir_usr, &dir_bin_alias).unwrap();

        let make_exec = |p: &Path| {
            std::fs::write(p, b"#!/bin/sh\n").unwrap();
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        };

        let sys_bin = dir_sys.join("expd");
        let usr_bin = dir_usr.join("expd");
        let built_bin = dir_build.join("expd");
        make_exec(&sys_bin);
        make_exec(&usr_bin);
        make_exec(&built_bin);
        symlink(&built_bin, dir_local.join("expd")).unwrap();

        // /usr/bin and /bin symlink to the same directory -> must deduplicate to 1 entry,
        // while distinct binaries (/usr/local/bin/expd, /usr/bin/expd, ~/.local/bin/expd) remain.
        let found = find_expd_installs_in_dirs(&[
            dir_sys.clone(),
            dir_usr.clone(),
            dir_bin_alias.clone(),
            dir_local.clone(),
        ]);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0], sys_bin);
        assert_eq!(found[1], usr_bin);
        assert_eq!(found[2], dir_local.join("expd"));

        // Single binary reachable via usrmerge alias -> deduplicates to 1 (no false positive).
        let single = find_expd_installs_in_dirs(&[dir_usr.clone(), dir_bin_alias.clone()]);
        assert_eq!(single.len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }
}
