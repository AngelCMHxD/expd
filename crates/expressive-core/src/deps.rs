use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

pub const ALL_DEP_IDS: &[&str] = &["awww", "wfRecorder", "goa"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Pacman,
    Dnf,
    Apt,
    Zypper,
    Xbps,
    Apk,
    Eopkg,
}

impl PackageManager {
    pub const ALL: [PackageManager; 7] = [
        PackageManager::Pacman,
        PackageManager::Dnf,
        PackageManager::Apt,
        PackageManager::Zypper,
        PackageManager::Xbps,
        PackageManager::Apk,
        PackageManager::Eopkg,
    ];

    pub fn id(self) -> &'static str {
        match self {
            PackageManager::Pacman => "pacman",
            PackageManager::Dnf => "dnf",
            PackageManager::Apt => "apt",
            PackageManager::Zypper => "zypper",
            PackageManager::Xbps => "xbps",
            PackageManager::Apk => "apk",
            PackageManager::Eopkg => "eopkg",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PackageManager::Pacman => "pacman",
            PackageManager::Dnf => "dnf",
            PackageManager::Apt => "apt",
            PackageManager::Zypper => "zypper",
            PackageManager::Xbps => "xbps-install",
            PackageManager::Apk => "apk",
            PackageManager::Eopkg => "eopkg",
        }
    }

    pub fn binary(self) -> &'static str {
        match self {
            PackageManager::Pacman => "pacman",
            PackageManager::Dnf => "dnf",
            PackageManager::Apt => "apt-get",
            PackageManager::Zypper => "zypper",
            PackageManager::Xbps => "xbps-install",
            PackageManager::Apk => "apk",
            PackageManager::Eopkg => "eopkg",
        }
    }

    /// Arguments passed directly to `pkexec` (no shell interpolation).
    pub fn install_argv(self, packages: &[String]) -> Vec<String> {
        let mut argv: Vec<String> = match self {
            PackageManager::Pacman => {
                vec!["pacman", "-S", "--needed", "--noconfirm"]
            }
            PackageManager::Dnf => vec!["dnf", "install", "-y"],
            // `pkexec` strips environment variables, so invoke `env` inside pkexec.
            PackageManager::Apt => {
                vec!["env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y"]
            }
            PackageManager::Zypper => vec!["zypper", "--non-interactive", "install"],
            PackageManager::Xbps => vec!["xbps-install", "-Sy"],
            PackageManager::Apk => vec!["apk", "add"],
            PackageManager::Eopkg => vec!["eopkg", "install", "-y"],
        }
        .into_iter()
        .map(str::to_string)
        .collect();
        argv.extend(packages.iter().cloned());
        argv
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct OsRelease {
    id: String,
    id_like: Vec<String>,
    variant_id: String,
    ostree_version: String,
}

impl OsRelease {
    fn parse(text: &str) -> Self {
        let mut info = Self::default();
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let val = v.trim().trim_matches('"').trim_matches('\'').to_lowercase();
            match k.trim() {
                "ID" => info.id = val,
                "ID_LIKE" => {
                    info.id_like = val
                        .split_whitespace()
                        .map(str::to_string)
                        .collect();
                }
                "VARIANT_ID" => info.variant_id = val,
                "OSTREE_VERSION" => info.ostree_version = val,
                _ => {}
            }
        }
        info
    }

    fn immutable_reason(&self, has_nixos_marker: bool, has_ostree_marker: bool) -> Option<&'static str> {
        if has_nixos_marker || self.id == "nixos" {
            return Some("NixOS uses declarative package management");
        }
        if has_ostree_marker
            || !self.ostree_version.is_empty()
            || matches!(
                self.variant_id.as_str(),
                "silverblue" | "kinoite" | "sericea" | "onyx" | "bazzite" | "aurora" | "bluefin"
            )
        {
            return Some("Immutable/ostree system (install via rpm-ostree)");
        }
        if self.id == "steamos" {
            return Some("SteamOS uses a read-only root filesystem");
        }
        None
    }
}

fn pm_for_distro_token(token: &str) -> Option<PackageManager> {
    match token {
        "arch" | "archlinux" | "cachyos" | "endeavouros" | "manjaro" | "garuda" | "artix" => {
            Some(PackageManager::Pacman)
        }
        "fedora" | "nobara" | "rhel" | "centos" | "rocky" | "almalinux" | "ultramarine" => {
            Some(PackageManager::Dnf)
        }
        "debian" | "ubuntu" | "linuxmint" | "pop" | "elementary" | "zorin" | "kali" | "neon" => {
            Some(PackageManager::Apt)
        }
        "opensuse"
        | "opensuse-tumbleweed"
        | "opensuse-leap"
        | "opensuse-microos"
        | "sles"
        | "suse" => Some(PackageManager::Zypper),
        "void" => Some(PackageManager::Xbps),
        "alpine" | "postmarketos" => Some(PackageManager::Apk),
        "solus" => Some(PackageManager::Eopkg),
        _ => None,
    }
}

pub fn has_bin(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| dir.join(bin).is_file())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedEnv {
    pub pm: Option<PackageManager>,
    pub has_pkexec: bool,
    pub unsupported_reason: String,
}

impl DetectedEnv {
    pub fn can_install(&self) -> bool {
        self.pm.is_some() && self.has_pkexec
    }
}

fn detect_env_from<F>(
    os_release_text: &str,
    has_nixos_marker: bool,
    has_ostree_marker: bool,
    bin_exists: F,
) -> DetectedEnv
where
    F: Fn(&str) -> bool,
{
    let os = OsRelease::parse(os_release_text);
    let has_pkexec = bin_exists("pkexec");

    if let Some(reason) = os.immutable_reason(has_nixos_marker, has_ostree_marker) {
        return DetectedEnv {
            pm: None,
            has_pkexec,
            unsupported_reason: reason.to_string(),
        };
    }

    // Prefer `/etc/os-release` ID, then ID_LIKE, then direct binary probe.
    let mut pm = None;
    if !os.id.is_empty()
        && let Some(candidate) = pm_for_distro_token(&os.id)
        && bin_exists(candidate.binary())
    {
        pm = Some(candidate);
    }
    if pm.is_none() {
        for like in &os.id_like {
            if let Some(candidate) = pm_for_distro_token(like)
                && bin_exists(candidate.binary())
            {
                pm = Some(candidate);
                break;
            }
        }
    }
    if pm.is_none() {
        for candidate in PackageManager::ALL {
            if bin_exists(candidate.binary()) {
                pm = Some(candidate);
                break;
            }
        }
    }

    let unsupported_reason = match (pm, has_pkexec) {
        (None, _) => "No supported package manager detected".to_string(),
        (Some(_), false) => "pkexec not installed (install polkit for one-click install)".to_string(),
        (Some(_), true) => String::new(),
    };

    DetectedEnv {
        pm,
        has_pkexec,
        unsupported_reason,
    }
}

pub fn detect_env() -> DetectedEnv {
    let os_text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let has_nixos = Path::new("/etc/NIXOS").exists();
    let has_ostree = Path::new("/run/ostree-booted").exists();
    detect_env_from(&os_text, has_nixos, has_ostree, has_bin)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepItemStatus {
    pub installed: bool,
    pub supported: bool,
    pub packages: Vec<String>,
    pub hint: String,
}

/// Resolves packages and availability hint for a logical dependency ID.
pub fn resolve_dep_packages(dep_id: &str, pm: Option<PackageManager>) -> (Option<&'static [&'static str]>, &'static str) {
    match (dep_id, pm) {
        // awww (animated wallpaper daemon)
        ("awww", Some(PackageManager::Pacman)) => (Some(&["awww"]), ""),
        ("awww", Some(PackageManager::Zypper)) => (Some(&["awww"]), ""),
        ("awww", Some(PackageManager::Apk)) => (Some(&["awww"]), ""),
        ("awww", Some(PackageManager::Dnf)) => (
            None,
            "Not in default Fedora repos (enable COPR scottames/awww or run `cargo install awww`)",
        ),
        ("awww", Some(PackageManager::Apt)) => (
            None,
            "Not in default Debian/Ubuntu repos (install via `cargo install awww`)",
        ),
        ("awww", Some(PackageManager::Xbps)) => (
            None,
            "Check mirror for awww/swww or install via `cargo install awww`",
        ),
        ("awww", Some(PackageManager::Eopkg)) => (
            None,
            "Not in default Solus repos (install via `cargo install awww`)",
        ),
        ("awww", None) => (None, "Install `awww` from your package manager or `cargo install awww`"),

        // wf-recorder (Wayland screen recorder)
        ("wfRecorder", Some(PackageManager::Pacman))
        | ("wfRecorder", Some(PackageManager::Dnf))
        | ("wfRecorder", Some(PackageManager::Apt))
        | ("wfRecorder", Some(PackageManager::Zypper))
        | ("wfRecorder", Some(PackageManager::Xbps))
        | ("wfRecorder", Some(PackageManager::Apk)) => (Some(&["wf-recorder"]), ""),
        ("wfRecorder", Some(PackageManager::Eopkg)) => (
            None,
            "Check Solus repo or build `wf-recorder` from source",
        ),
        ("wfRecorder", None) => (None, "Install `wf-recorder` via your package manager"),

        // gnome-online-accounts + gnome-online-accounts-gtk (Google Calendar sync)
        ("goa", Some(PackageManager::Pacman))
        | ("goa", Some(PackageManager::Dnf))
        | ("goa", Some(PackageManager::Apt)) => (
            Some(&["gnome-online-accounts", "gnome-online-accounts-gtk"]),
            "",
        ),
        ("goa", Some(PackageManager::Zypper)) => (
            None,
            "`gnome-online-accounts-gtk` is not in default openSUSE repos",
        ),
        ("goa", Some(PackageManager::Xbps)) => (
            None,
            "`gnome-online-accounts-gtk` is not packaged in Void repos",
        ),
        ("goa", Some(PackageManager::Apk)) => (
            None,
            "`gnome-online-accounts-gtk` is not packaged in Alpine repos",
        ),
        ("goa", Some(PackageManager::Eopkg)) => (
            None,
            "`gnome-online-accounts-gtk` is not in default Solus repos",
        ),
        ("goa", None) => (
            None,
            "Install `gnome-online-accounts` and `gnome-online-accounts-gtk`",
        ),

        _ => (None, ""),
    }
}

pub fn is_valid_package_name(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('-')
        && p.chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "-_.+".contains(ch))
}

/// Resolves an install request from logical `ids` (preferred) or validated raw `packages`.
/// Returns `(primary_key_for_ui, packages_to_install)`.
pub fn resolve_install_request(payload: &Value, pm: PackageManager) -> Result<(String, Vec<String>), String> {
    if let Some(ids) = payload.get("ids").and_then(Value::as_array) {
        let mut pkgs: Vec<String> = Vec::new();
        let mut primary = String::new();
        for raw_id in ids.iter().filter_map(Value::as_str) {
            if primary.is_empty() {
                primary = raw_id.to_string();
            }
            let (maybe_pkgs, hint) = resolve_dep_packages(raw_id, Some(pm));
            let Some(list) = maybe_pkgs else {
                let msg = if !hint.is_empty() {
                    hint.to_string()
                } else {
                    format!("Package unavailable for {raw_id} on {}", pm.label())
                };
                return Err(msg);
            };
            for p in list {
                let s = (*p).to_string();
                if !pkgs.contains(&s) {
                    pkgs.push(s);
                }
            }
        }
        if pkgs.is_empty() {
            return Err("No dependencies selected".to_string());
        }
        return Ok((primary, pkgs));
    }

    let pkgs: Vec<String> = payload
        .get("packages")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .filter(|p| is_valid_package_name(p))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if pkgs.is_empty() {
        return Err("No valid packages provided".to_string());
    }
    let primary = pkgs[0].clone();
    Ok((primary, pkgs))
}

pub fn extract_install_error(exit_code: Option<i32>, stderr: &str, stdout: &str) -> String {
    if matches!(exit_code, Some(126)) {
        return "Authentication cancelled".to_string();
    }
    fn pick(s: &str) -> &str {
        s.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .last()
            .unwrap_or("")
    }
    let mut detail = pick(stderr);
    if detail.is_empty() {
        detail = pick(stdout);
    }
    if detail.len() > 160 {
        let mut end = 160;
        while !detail.is_char_boundary(end) {
            end -= 1;
        }
        detail = &detail[..end];
    }
    match (exit_code, detail.is_empty()) {
        (_, false) => detail.to_string(),
        (Some(code), true) => format!("Install failed (exit {code})"),
        (None, true) => "Install terminated unexpectedly".to_string(),
    }
}

pub fn deps_json(installing: &str, error_dep: &str, error: &str) -> Value {
    let has_awww = has_bin("awww");
    let has_wf_recorder = has_bin("wf-recorder");
    let has_goa_daemon = Path::new("/usr/lib/goa-daemon").is_file()
        || Path::new("/usr/libexec/goa-daemon").is_file()
        || has_bin("goa-daemon");
    let has_goa_gtk = has_bin("gnome-online-accounts-gtk");
    // Treat goa-daemon alone as installed so setups without the standalone GTK helper aren't flagged.
    let has_goa = has_goa_daemon;

    let env = detect_env();
    let mut items: HashMap<&'static str, DepItemStatus> = HashMap::new();
    for &id in ALL_DEP_IDS {
        let installed = match id {
            "awww" => has_awww,
            "wfRecorder" => has_wf_recorder,
            "goa" => has_goa,
            _ => false,
        };
        let (maybe_pkgs, hint) = resolve_dep_packages(id, env.pm);
        let (supported, packages) = match maybe_pkgs {
            Some(list) => (true, list.iter().map(|s| (*s).to_string()).collect()),
            None => (false, Vec::new()),
        };
        items.insert(
            id,
            DepItemStatus {
                installed,
                supported,
                packages,
                hint: hint.to_string(),
            },
        );
    }

    json!({
        "awww": has_awww,
        "wfRecorder": has_wf_recorder,
        "goa": has_goa,
        "goaDaemon": has_goa_daemon,
        "goaGtk": has_goa_gtk,
        "pkexec": env.has_pkexec,
        "pacman": env.pm == Some(PackageManager::Pacman),
        "packageManager": env.pm.map(PackageManager::label).unwrap_or(""),
        "canInstall": env.can_install(),
        "unsupportedReason": env.unsupported_reason,
        "installing": installing,
        "errorDep": error_dep,
        "error": error,
        "items": items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only_bins<'a>(list: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
        move |b| list.contains(&b)
    }

    #[test]
    fn detects_major_distros_from_os_release() {
        let arch = detect_env_from("ID=cachyos\nID_LIKE=arch\n", false, false, only_bins(&["pkexec", "pacman"]));
        assert_eq!(arch.pm, Some(PackageManager::Pacman));
        assert!(arch.can_install());

        let ubuntu = detect_env_from("ID=ubuntu\nID_LIKE=debian\n", false, false, only_bins(&["pkexec", "apt-get"]));
        assert_eq!(ubuntu.pm, Some(PackageManager::Apt));
        assert!(ubuntu.can_install());

        let fedora = detect_env_from("ID=fedora\n", false, false, only_bins(&["pkexec", "dnf"]));
        assert_eq!(fedora.pm, Some(PackageManager::Dnf));
        assert!(fedora.can_install());

        let suse = detect_env_from("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n", false, false, only_bins(&["pkexec", "zypper"]));
        assert_eq!(suse.pm, Some(PackageManager::Zypper));
        assert!(suse.can_install());

        let void = detect_env_from("ID=void\n", false, false, only_bins(&["pkexec", "xbps-install"]));
        assert_eq!(void.pm, Some(PackageManager::Xbps));

        let alpine = detect_env_from("ID=alpine\n", false, false, only_bins(&["pkexec", "apk"]));
        assert_eq!(alpine.pm, Some(PackageManager::Apk));
    }

    #[test]
    fn disables_install_on_immutable_distros() {
        let nixos = detect_env_from("ID=nixos\n", true, false, only_bins(&["pkexec", "nix"]));
        assert!(!nixos.can_install());
        assert!(nixos.unsupported_reason.contains("NixOS"));

        let bazzite = detect_env_from("ID=bazzite\nVARIANT_ID=bazzite\n", false, true, only_bins(&["pkexec", "dnf"]));
        assert!(!bazzite.can_install());
        assert!(bazzite.unsupported_reason.contains("ostree"));
    }

    #[test]
    fn requires_pkexec_for_can_install() {
        let env = detect_env_from("ID=fedora\n", false, false, only_bins(&["dnf"]));
        assert_eq!(env.pm, Some(PackageManager::Dnf));
        assert!(!env.can_install());
        assert!(env.unsupported_reason.contains("pkexec"));
    }

    #[test]
    fn builds_expected_install_argv() {
        let pkgs = vec!["wf-recorder".to_string()];
        assert_eq!(
            PackageManager::Pacman.install_argv(&pkgs),
            vec!["pacman", "-S", "--needed", "--noconfirm", "wf-recorder"]
        );
        assert_eq!(
            PackageManager::Apt.install_argv(&pkgs),
            vec!["env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y", "wf-recorder"]
        );
        assert_eq!(
            PackageManager::Dnf.install_argv(&pkgs),
            vec!["dnf", "install", "-y", "wf-recorder"]
        );
        assert_eq!(
            PackageManager::Zypper.install_argv(&pkgs),
            vec!["zypper", "--non-interactive", "install", "wf-recorder"]
        );
    }

    #[test]
    fn resolves_dep_availability_and_sanitizes_packages() {
        assert!(resolve_dep_packages("wfRecorder", Some(PackageManager::Dnf)).0.is_some());
        assert!(resolve_dep_packages("awww", Some(PackageManager::Apt)).0.is_none());
        assert!(!resolve_dep_packages("awww", Some(PackageManager::Apt)).1.is_empty());
        assert!(resolve_dep_packages("goa", Some(PackageManager::Zypper)).0.is_none());

        assert!(is_valid_package_name("wf-recorder"));
        assert!(is_valid_package_name("gtk+3"));
        assert!(!is_valid_package_name("-y"));
        assert!(!is_valid_package_name("foo;rm"));
        assert!(!is_valid_package_name(""));

        let req = json!({ "ids": ["wfRecorder"] });
        let (primary, pkgs) = resolve_install_request(&req, PackageManager::Apt).unwrap();
        assert_eq!(primary, "wfRecorder");
        assert_eq!(pkgs, vec!["wf-recorder"]);

        let unavail = json!({ "ids": ["awww"] });
        assert!(resolve_install_request(&unavail, PackageManager::Apt).is_err());
    }

    #[test]
    fn extracts_meaningful_install_errors() {
        assert_eq!(extract_install_error(Some(126), "", ""), "Authentication cancelled");
        assert_eq!(
            extract_install_error(Some(1), "line1\nE: Unable to locate package awww\n", ""),
            "E: Unable to locate package awww"
        );
        assert_eq!(extract_install_error(Some(1), "", ""), "Install failed (exit 1)");
    }
}
