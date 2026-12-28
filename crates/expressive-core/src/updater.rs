use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tracing::{info, warn};

use crate::config::ShellConfig;

pub type ToastFn = Arc<dyn Fn(&str, &str) + Send + Sync>;

static UPDATE_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

pub fn resolve_repo_dir(cfg: &ShellConfig) -> Option<PathBuf> {
    let custom = cfg.updates.repo_path.trim();
    if !custom.is_empty() {
        let p = PathBuf::from(custom);
        if p.join(".git").exists() {
            return Some(p);
        }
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

pub fn spawn_updater(cfg: Arc<Mutex<ShellConfig>>, toast: ToastFn) {
    std::thread::Builder::new()
        .name("expd-updater".into())
        .spawn(move || {
            // Wait a bit after startup before first background check
            std::thread::sleep(Duration::from_secs(45));
            loop {
                let (dev_mode, auto_compile, snapshot) = match cfg.lock() {
                    Ok(c) => (c.updates.dev_mode, c.updates.auto_compile, c.clone()),
                    Err(_) => (false, false, ShellConfig::default()),
                };
                if dev_mode && auto_compile {
                    run_dev_update(&snapshot, &toast, false);
                }
                std::thread::sleep(Duration::from_secs(180));
            }
        })
        .ok();
}

pub fn trigger_manual_update(cfg: Arc<Mutex<ShellConfig>>, toast: ToastFn) {
    std::thread::Builder::new()
        .name("expd-updater-manual".into())
        .spawn(move || {
            let snapshot = match cfg.lock() {
                Ok(c) => c.clone(),
                Err(_) => return,
            };
            run_dev_update(&snapshot, &toast, true);
        })
        .ok();
}

fn run_dev_update(cfg: &ShellConfig, toast: &ToastFn, manual: bool) {
    if UPDATE_IN_PROGRESS.swap(true, Ordering::SeqCst) {
        if manual {
            toast("Updater", "An update or build is already running.");
        }
        return;
    }
    struct ResetGuard;
    impl Drop for ResetGuard {
        fn drop(&mut self) {
            UPDATE_IN_PROGRESS.store(false, Ordering::SeqCst);
        }
    }
    let _guard = ResetGuard;

    let Some(repo) = resolve_repo_dir(cfg) else {
        if manual {
            toast("Updater", "Local expd git repository not found.");
        }
        return;
    };

    // Only auto-update when checked out on `main` so feature branches are never touched.
    let branch_ok = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(&repo)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim() == "main")
        .unwrap_or(false);
    if !branch_ok {
        if manual {
            toast("Updater", "Skipped: local repo is not on the main branch.");
        }
        return;
    }

    // Never auto-pull over uncommitted local changes
    if let Ok(st) = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&repo)
        .output()
    {
        if !st.stdout.is_empty() {
            if manual {
                toast("Updater", "Skipped: local repo has uncommitted changes.");
            }
            return;
        }
    }

    let fetch = Command::new("git")
        .args(["fetch", "--quiet", "origin", "main"])
        .current_dir(&repo)
        .status();
    if !matches!(fetch, Ok(s) if s.success()) {
        if manual {
            toast("Updater", "Failed to fetch origin/main.");
        }
        return;
    }

    let count_out = Command::new("git")
        .args(["rev-list", "--count", "HEAD..origin/main"])
        .current_dir(&repo)
        .output();
    let behind: usize = count_out
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);

    if behind == 0 {
        if manual {
            toast("Updater", "expd is already up to date.");
        }
        return;
    }

    let diff_out = Command::new("git")
        .args(["diff", "--name-only", "HEAD..origin/main"])
        .current_dir(&repo)
        .output();
    let changed_files = diff_out
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();
    let needs_compile = changed_files.lines().any(|f| {
        f.starts_with("crates/")
            || f.starts_with("host/")
            || f == "CMakeLists.txt"
            || f.starts_with("Cargo.")
    });

    info!(
        "updater: {} new commit(s) on origin/main (needs_compile={})",
        behind, needs_compile
    );

    let pull = Command::new("git")
        .args(["pull", "--ff-only", "origin", "main"])
        .current_dir(&repo)
        .status();
    if !matches!(pull, Ok(s) if s.success()) {
        warn!("updater: git pull --ff-only failed");
        toast("Updater", "git pull --ff-only failed (diverged branch).");
        return;
    }

    if needs_compile {
        toast(
            "Updating expd",
            &format!("Pulled {behind} commit(s). Running incremental build…"),
        );
        let build_dir = repo.join("build");
        let build_ok = run_low_priority_build(&repo, &build_dir);
        if !build_ok {
            warn!("updater: incremental build failed");
            toast("Updater", "Incremental build failed. Check logs.");
            return;
        }
    } else {
        toast(
            "Updating expd",
            &format!("Pulled {behind} QML commit(s) — reloading instantly…"),
        );
    }

    restart_self(&repo);
}

fn run_low_priority_build(repo: &Path, build_dir: &Path) -> bool {
    let jobs = std::thread::available_parallelism()
        .map(|n| n.get().to_string())
        .unwrap_or_else(|_| "4".to_string());
    let build_str = build_dir.to_string_lossy().to_string();

    // Ensure CMake has configured `build_dir` on fresh clones.
    if !build_dir.join("build.ninja").exists() && !build_dir.join("Makefile").exists() {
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

    // Run with low CPU (nice 15) and idle I/O (ionice -c 3) priority so background
    // auto-compilation stays unobtrusive.
    let status = Command::new("nice")
        .args([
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
        .status();

    match status {
        Ok(s) => s.success(),
        Err(_) => Command::new("cmake")
            .args(["--build", &build_str, "-j", &jobs])
            .current_dir(repo)
            .status()
            .map(|s| s.success())
            .unwrap_or(false),
    }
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
