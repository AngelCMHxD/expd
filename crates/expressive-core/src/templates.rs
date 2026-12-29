use crate::config::ShellConfig;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const VALID_MANIFEST_NAMES: &[&str] = &["builtin.toml", "templates.toml", "template.toml"];

#[derive(Debug, Clone, Serialize)]
pub struct TemplateCatalogItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub source: String,
}

fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

fn template_roots() -> Vec<PathBuf> {
    let home = home_dir();
    vec![
        home.join(".local/state/expd/templates"),
        home.join(".config/expd/templates"),
        // Read-only fallback to v1 template directories so existing installs keep working
        home.join(".local/state/expressive-shell/templates"),
        home.join(".config/expressive-shell/templates"),
    ]
}

fn collect_manifests_recursive(
    root: &Path,
    dir: &Path,
    depth: usize,
    out: &mut Vec<PathBuf>,
    seen: &mut HashSet<PathBuf>,
) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    children.sort();
    for path in children {
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') {
                continue;
            }
            collect_manifests_recursive(root, &path, depth + 1, out, seen);
        } else if path.is_file() {
            let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if VALID_MANIFEST_NAMES.contains(&fname) && seen.insert(path.clone()) {
                out.push(path);
            }
        }
    }
}

pub fn find_template_manifests() -> Vec<PathBuf> {
    let mut manifests = Vec::new();
    let mut seen = HashSet::new();
    for root in template_roots() {
        if root.is_dir() {
            collect_manifests_recursive(&root, &root, 1, &mut manifests, &mut seen);
        }
    }
    manifests
}

/// Discover all available Noctalia / community / custom templates across known template roots.
pub fn list_available_templates() -> Vec<TemplateCatalogItem> {
    let mut items = Vec::new();
    let mut seen_ids = HashSet::new();

    for manifest in find_template_manifests() {
        let Ok(raw) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        let Ok(doc) = toml::from_str::<toml::Value>(&raw) else {
            continue;
        };
        let source = manifest
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("custom")
            .to_string();

        if let Some(catalog) = doc.get("catalog").and_then(|v| v.as_table()) {
            for (id, meta) in catalog {
                if !seen_ids.insert(id.clone()) {
                    continue;
                }
                let tbl = meta.as_table();
                let name = tbl
                    .and_then(|t| t.get("name").or_else(|| t.get("display_name")))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| prettify_id(id));
                let category = tbl
                    .and_then(|t| t.get("category"))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| "other".to_string());
                let description = tbl
                    .and_then(|t| t.get("description"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                items.push(TemplateCatalogItem {
                    id: id.clone(),
                    name,
                    category,
                    description,
                    source: source.clone(),
                });
            }
        } else if let Some(templates) = doc.get("templates").and_then(|v| v.as_table()) {
            for id in templates.keys() {
                if !seen_ids.insert(id.clone()) {
                    continue;
                }
                items.push(TemplateCatalogItem {
                    id: id.clone(),
                    name: prettify_id(id),
                    category: "custom".to_string(),
                    description: String::new(),
                    source: source.clone(),
                });
            }
        }
    }

    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    items
}

fn prettify_id(id: &str) -> String {
    id.split(['-', '_'])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn expand_template_path(raw: &str, base_dir: &Path) -> PathBuf {
    let home = home_dir();
    let xdg_config = std::env::var("XDG_CONFIG_HOME")
        .unwrap_or_else(|_| home.join(".config").to_string_lossy().into_owned());
    let xdg_data = std::env::var("XDG_DATA_HOME")
        .unwrap_or_else(|_| home.join(".local/share").to_string_lossy().into_owned());
    let xdg_cache = std::env::var("XDG_CACHE_HOME")
        .unwrap_or_else(|_| home.join(".cache").to_string_lossy().into_owned());
    let xdg_state = std::env::var("XDG_STATE_HOME")
        .unwrap_or_else(|_| home.join(".local/state").to_string_lossy().into_owned());

    let base_str = base_dir.to_string_lossy();
    let mut s = raw
        .replace("{{ config_dir }}", &base_str)
        .replace("{{config_dir}}", &base_str)
        .replace("${XDG_CONFIG_HOME}", &xdg_config)
        .replace("$XDG_CONFIG_HOME", &xdg_config)
        .replace("${XDG_DATA_HOME}", &xdg_data)
        .replace("$XDG_DATA_HOME", &xdg_data)
        .replace("${XDG_CACHE_HOME}", &xdg_cache)
        .replace("$XDG_CACHE_HOME", &xdg_cache)
        .replace("${XDG_STATE_HOME}", &xdg_state)
        .replace("$XDG_STATE_HOME", &xdg_state)
        .replace("${HOME}", &home.to_string_lossy())
        .replace("$HOME", &home.to_string_lossy());

    if let Some(rest) = s.strip_prefix("~/") {
        s = home.join(rest).to_string_lossy().into_owned();
    } else if s == "~" {
        s = home.to_string_lossy().into_owned();
    }

    let p = PathBuf::from(&s);
    if p.is_absolute() {
        p
    } else {
        base_dir.join(p)
    }
}

fn expand_hook_cmd(cmd: &str, base_dir: &Path, mode: &str) -> String {
    let base_str = base_dir.to_string_lossy();
    cmd.replace("{{ config_dir }}", &base_str)
        .replace("{{config_dir}}", &base_str)
        .replace("{{ mode }}", mode)
        .replace("{{mode}}", mode)
}

fn run_dynamic_cmd(cmd: &str, base_dir: &Path, mode: &str) -> String {
    let expanded = expand_hook_cmd(cmd, base_dir, mode);
    let Ok(out) = Command::new("sh")
        .arg("-c")
        .arg(&expanded)
        .current_dir(base_dir)
        .output()
    else {
        return String::new();
    };
    if out.status.success() {
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    } else {
        String::new()
    }
}

fn hex_to_rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 3 {
        let r = u8::from_str_radix(&h[0..1], 16).unwrap_or(0) * 17;
        let g = u8::from_str_radix(&h[1..2], 16).unwrap_or(0) * 17;
        let b = u8::from_str_radix(&h[2..3], 16).unwrap_or(0) * 17;
        return (r, g, b);
    }
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0);
        return (r, g, b);
    }
    (0, 0, 0)
}

fn rgb_to_hls(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (min + max) / 2.0;
    if (max - min).abs() < 1e-9 {
        return (0.0, l, 0.0);
    }
    let d = max - min;
    let s = if l <= 0.5 {
        d / (max + min)
    } else {
        d / (2.0 - max - min)
    };
    let h = if (max - r).abs() < 1e-9 {
        ((g - b) / d).rem_euclid(6.0)
    } else if (max - g).abs() < 1e-9 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, l, s)
}

fn hue_to_rgb(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 0.5 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

fn hls_to_rgb(h: f64, l: f64, s: f64) -> (u8, u8, u8) {
    if s.abs() < 1e-9 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let r = (hue_to_rgb(p, q, h + 1.0 / 3.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (hue_to_rgb(p, q, h) * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (hue_to_rgb(p, q, h - 1.0 / 3.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    (r, g, b)
}

fn format_color_prop(hex_color: &str, prop: &str) -> String {
    let h = if hex_color.starts_with('#') {
        hex_color.to_string()
    } else {
        format!("#{hex_color}")
    };
    let stripped = h.trim_start_matches('#');
    let (r, g, b) = hex_to_rgb(&h);
    match prop {
        "hex" => h,
        "hex_stripped" => stripped.to_string(),
        "rgb" => format!("rgb({r}, {g}, {b})"),
        "rgb_csv" => format!("{r}, {g}, {b}"),
        "rgba" => format!("rgba({r}, {g}, {b}, 1.0)"),
        "red" => r.to_string(),
        "green" => g.to_string(),
        "blue" => b.to_string(),
        "hue" | "saturation" | "lightness" => {
            let (hv, lv, sv) = rgb_to_hls(r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
            match prop {
                "hue" => (hv * 360.0).round().to_string(),
                "saturation" => (sv * 100.0).round().to_string(),
                _ => (lv * 100.0).round().to_string(),
            }
        }
        _ => h,
    }
}

fn apply_color_filter(hex_color: &str, filter_expr: &str) -> String {
    let mut parts = filter_expr.split_whitespace();
    let Some(op) = parts.next() else {
        return hex_color.to_string();
    };
    let arg = parts.next().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    let delta = if arg.abs() >= 1.0 { arg / 100.0 } else { arg };
    let (r, g, b) = hex_to_rgb(hex_color);
    let (h, mut l, mut s) = rgb_to_hls(r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    match op.to_ascii_lowercase().as_str() {
        "lighten" => l = (l + delta).min(1.0),
        "darken" => l = (l - delta).max(0.0),
        "saturate" => s = (s + delta).min(1.0),
        "desaturate" => s = (s - delta).max(0.0),
        _ => return hex_color.to_string(),
    }
    let (rr, gg, bb) = hls_to_rgb(h, l, s);
    format!("#{rr:02x}{gg:02x}{bb:02x}")
}

fn apply_string_filters(val: &str, filters: &[&str]) -> String {
    let mut res = val.to_string();
    for f in filters {
        let trimmed = f.trim();
        let fl = trimmed.to_ascii_lowercase();
        if fl == "upper" {
            res = res.to_uppercase();
        } else if fl == "lower" {
            res = res.to_lowercase();
        } else if fl == "strip_hash" {
            res = res.trim_start_matches('#').to_string();
        } else if let Some(rest) = trimmed.split_once(':').and_then(|(k, v)| {
            if k.trim().eq_ignore_ascii_case("replace") {
                Some(v.trim())
            } else {
                None
            }
        }) {
            if let Some((from, to)) = parse_replace_args(rest) {
                res = res.replace(&from, &to);
            }
        }
    }
    res
}

fn parse_replace_args(rest: &str) -> Option<(String, String)> {
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let mut parts = Vec::with_capacity(2);
    let mut chars = rest.chars().peekable();
    while parts.len() < 2 {
        while matches!(chars.peek(), Some(' ' | ',' | '\t')) {
            chars.next();
        }
        if chars.next()? != quote {
            return None;
        }
        let mut buf = String::new();
        for ch in chars.by_ref() {
            if ch == quote {
                break;
            }
            buf.push(ch);
        }
        parts.push(buf);
    }
    Some((parts[0].clone(), parts[1].clone()))
}

/// Render Noctalia / matugen `{{colors.<role>.<variant>.<format> | filter arg}}` placeholders.
pub fn render_noctalia_template(
    text: &str,
    dark_pal: &HashMap<String, String>,
    light_pal: &HashMap<String, String>,
    mode: &str,
    image: &str,
    config_dir: &Path,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        let Some(end) = after_open.find("}}") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let raw_expr = after_open[..end].trim();
        let original = &rest[start..start + 2 + end + 2];
        if let Some(rendered) = eval_placeholder(raw_expr, dark_pal, light_pal, mode, image, config_dir) {
            out.push_str(&rendered);
        } else {
            out.push_str(original);
        }
        rest = &after_open[end + 2..];
    }
    out.push_str(rest);
    out
}

fn eval_placeholder(
    raw_expr: &str,
    dark_pal: &HashMap<String, String>,
    light_pal: &HashMap<String, String>,
    mode: &str,
    image: &str,
    config_dir: &Path,
) -> Option<String> {
    let pipe_parts: Vec<&str> = raw_expr.split('|').map(|s| s.trim()).collect();
    let expr = *pipe_parts.first()?;
    let filters = &pipe_parts[1..];

    if expr == "image" {
        return Some(apply_string_filters(image, filters));
    }
    if expr == "mode" {
        return Some(apply_string_filters(mode, filters));
    }
    if expr == "config_dir" {
        return Some(apply_string_filters(&config_dir.to_string_lossy(), filters));
    }

    let parts: Vec<&str> = expr.split('.').collect();
    if parts.first().copied() == Some("colors") && parts.len() >= 2 {
        let role = parts[1];
        let mut variant = mode;
        let mut fmt = "hex";
        if parts.len() == 3 {
            if matches!(parts[2], "dark" | "light" | "default") {
                variant = if parts[2] == "default" { mode } else { parts[2] };
            } else {
                fmt = parts[2];
            }
        } else if parts.len() >= 4 {
            variant = if parts[2] == "default" { mode } else { parts[2] };
            fmt = parts[3];
        }

        let pal = if variant == "light" { light_pal } else { dark_pal };
        let mut color = pal.get(role)?.clone();
        for f in filters {
            let fl = f.to_ascii_lowercase();
            if matches!(fl.as_str(), "upper" | "lower" | "strip_hash") || fl.starts_with("replace:") {
                continue;
            }
            color = apply_color_filter(&color, f);
        }
        let formatted = format_color_prop(&color, fmt);
        return Some(apply_string_filters(&formatted, filters));
    }

    None
}

fn atomic_write_text(path: &Path, content: &str, allow_pkexec: bool) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && let Err(err) = std::fs::create_dir_all(parent)
    {
        if err.kind() == std::io::ErrorKind::PermissionDenied && allow_pkexec {
            return write_with_pkexec_chown(path, content);
        }
        return Err(err);
    }
    let tmp = path.with_extension(format!(
        "{}tmp",
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| format!("{e}."))
            .unwrap_or_default()
    ));
    match std::fs::write(&tmp, content.as_bytes()) {
        Ok(()) => std::fs::rename(&tmp, path),
        Err(err) => {
            let _ = std::fs::remove_file(&tmp);
            if err.kind() == std::io::ErrorKind::PermissionDenied {
                // If the file already exists and is writable inside a root-owned dir, write directly.
                match std::fs::write(path, content.as_bytes()) {
                    Ok(()) => Ok(()),
                    Err(e2)
                        if e2.kind() == std::io::ErrorKind::PermissionDenied && allow_pkexec =>
                    {
                        write_with_pkexec_chown(path, content)
                    }
                    Err(e2) => Err(e2),
                }
            } else {
                Err(err)
            }
        }
    }
}

/// One-time `pkexec` helper to create & chown a root-owned template target (e.g. Chromium policy JSON)
/// so future theme updates write directly without prompting.
fn write_with_pkexec_chown(path: &Path, content: &str) -> std::io::Result<()> {
    let uid = unsafe { libc::getuid() };
    let gid = unsafe { libc::getgid() };
    let status = Command::new("pkexec")
        .args([
            "sh",
            "-c",
            r#"mkdir -p "$(dirname "$1")" && touch "$1" && chown "$2:$3" "$1""#,
            "_",
            &path.to_string_lossy(),
            &uid.to_string(),
            &gid.to_string(),
        ])
        .status()?;
    if !status.success() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "pkexec declined or failed",
        ));
    }
    std::fs::write(path, content.as_bytes())
}

fn load_colors_json_maps() -> Option<(HashMap<String, String>, HashMap<String, String>, String, String)> {
    let raw = std::fs::read_to_string(ShellConfig::colors_path()).ok()?;
    let doc: Value = serde_json::from_str(&raw).ok()?;
    let extract = |k: &str| -> HashMap<String, String> {
        doc.get(k)
            .and_then(|v| v.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(rk, rv)| rv.as_str().map(|s| (rk.clone(), s.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    };
    let dark = extract("dark");
    let light = extract("light");
    let mode = doc.get("mode").and_then(|v| v.as_str()).unwrap_or("dark").to_string();
    let image = doc.get("wallpaper").and_then(|v| v.as_str()).unwrap_or("").to_string();
    Some((dark, light, mode, image))
}

/// Apply all enabled Noctalia/community/custom templates using the current `colors.json`.
/// Interactive callers (e.g. toggling or applying templates in Settings) may invoke a one-time
/// `pkexec` chown for root-owned targets such as Chromium policy files.
/// Returns the number of template files written.
pub fn apply_enabled_templates(enabled_ids: &[String], mode_override: Option<&str>) -> usize {
    apply_enabled_templates_inner(enabled_ids, mode_override, true)
}

/// Apply all enabled templates without ever invoking `pkexec` (safe for background triggers
/// such as automatic wallpaper rotation). Existing user-owned files inside root-owned
/// directories are still updated directly; unwritable targets are skipped with a warning.
pub fn apply_enabled_templates_noninteractive(
    enabled_ids: &[String],
    mode_override: Option<&str>,
) -> usize {
    apply_enabled_templates_inner(enabled_ids, mode_override, false)
}

fn apply_enabled_templates_inner(
    enabled_ids: &[String],
    mode_override: Option<&str>,
    allow_pkexec: bool,
) -> usize {
    if enabled_ids.is_empty() {
        return 0;
    }
    let Some((dark_pal, light_pal, json_mode, image)) = load_colors_json_maps() else {
        tracing::warn!("templates: colors.json not found or invalid");
        return 0;
    };
    let mode = mode_override.unwrap_or(&json_mode);
    let enabled_set: HashSet<&str> = enabled_ids.iter().map(|s| s.as_str()).collect();
    let mut written_count = 0usize;

    for manifest in find_template_manifests() {
        let Some(base_dir) = manifest.parent() else {
            continue;
        };
        let Ok(raw) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        let Ok(doc) = toml::from_str::<toml::Value>(&raw) else {
            continue;
        };
        let catalog = doc.get("catalog").and_then(|v| v.as_table());
        let Some(templates) = doc.get("templates").and_then(|v| v.as_table()) else {
            continue;
        };
        let single_cat_id = catalog.and_then(|c| if c.len() == 1 { c.keys().next().map(|s| s.as_str()) } else { None });
        let multi_bundle = single_cat_id.is_some() && templates.len() > 3;

        for (name, val) in templates {
            let Some(cfg) = val.as_table() else {
                continue;
            };
            if cfg.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
                continue;
            }
            let cat_id = cfg
                .get("catalog_id")
                .and_then(|v| v.as_str())
                .or_else(|| {
                    if catalog.is_some_and(|c| c.contains_key(name)) {
                        Some(name.as_str())
                    } else {
                        single_cat_id
                    }
                })
                .unwrap_or(name.as_str());
            if !enabled_set.contains(name.as_str()) && !enabled_set.contains(cat_id) {
                continue;
            }

            if let Some(req) = cfg.get("requires_path").and_then(|v| v.as_str())
                && !expand_template_path(req, base_dir).exists()
            {
                continue;
            }

            let in_raw = cfg
                .get("input_path")
                .and_then(|v| v.as_str())
                .map(String::from)
                .or_else(|| {
                    cfg.get("input_path_modes")
                        .and_then(|v| v.as_table())
                        .and_then(|m| m.get(mode).or_else(|| m.get("dark")))
                        .and_then(|v| v.as_str())
                        .map(String::from)
                })
                .or_else(|| {
                    cfg.get("input_path_dynamic")
                        .and_then(|v| v.as_str())
                        .map(|cmd| run_dynamic_cmd(cmd, base_dir, mode))
                        .filter(|s| !s.is_empty())
                });
            let Some(in_raw) = in_raw else {
                continue;
            };
            let in_path = expand_template_path(&in_raw, base_dir);
            let Ok(template_text) = std::fs::read_to_string(&in_path) else {
                continue;
            };

            if let Some(pre) = cfg.get("pre_hook").and_then(|v| v.as_str()) {
                let cmd = expand_hook_cmd(pre, base_dir, mode);
                let _ = Command::new("sh")
                    .arg("-c")
                    .arg(&cmd)
                    .current_dir(base_dir)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }

            let out_list: Vec<String> = if let Some(v) = cfg.get("output_path") {
                match v {
                    toml::Value::String(s) => vec![s.clone()],
                    toml::Value::Array(arr) => arr
                        .iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect(),
                    _ => Vec::new(),
                }
            } else if let Some(modes) = cfg.get("output_path_modes").and_then(|v| v.as_table()) {
                modes
                    .get(mode)
                    .or_else(|| modes.get("dark"))
                    .map(|v| match v {
                        toml::Value::String(s) => vec![s.clone()],
                        toml::Value::Array(arr) => arr
                            .iter()
                            .filter_map(|x| x.as_str().map(String::from))
                            .collect(),
                        _ => Vec::new(),
                    })
                    .unwrap_or_default()
            } else if let Some(dyn_cmd) = cfg.get("output_path_dynamic").and_then(|v| v.as_str()) {
                run_dynamic_cmd(dyn_cmd, base_dir, mode)
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect()
            } else {
                Vec::new()
            };
            if out_list.is_empty() {
                continue;
            }

            let rendered =
                render_noctalia_template(&template_text, &dark_pal, &light_pal, mode, &image, base_dir);
            let mut wrote_any = false;
            for out_entry in &out_list {
                let out_path = expand_template_path(out_entry, base_dir);
                if multi_bundle
                    && out_path.parent().is_some_and(|p| !p.exists())
                    && out_path
                        .parent()
                        .and_then(|p| p.parent())
                        .is_some_and(|gp| !gp.exists())
                {
                    continue;
                }
                match atomic_write_text(&out_path, &rendered, allow_pkexec) {
                    Ok(()) => {
                        wrote_any = true;
                        written_count += 1;
                    }
                    Err(err) => {
                        tracing::warn!("template {name}: skipped {}: {err}", out_path.display());
                    }
                }
            }

            if wrote_any
                && let Some(post) = cfg.get("post_hook").and_then(|v| v.as_str())
            {
                let cmd = expand_hook_cmd(post, base_dir, mode);
                let is_async = cfg
                    .get("hook_async")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let mut command = Command::new("sh");
                command
                    .arg("-c")
                    .arg(&cmd)
                    .current_dir(base_dir)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                if is_async {
                    let _ = command.spawn();
                } else {
                    let _ = command.status();
                }
            }
        }
    }

    tracing::info!(
        "templates: applied {} enabled template(s), wrote {written_count} file(s)",
        enabled_ids.len()
    );
    written_count
}

/// Run `undo_hook` for a disabled template across all discovered manifests.
pub fn run_template_undo(target_id: &str, mode: &str) {
    for manifest in find_template_manifests() {
        let Some(base_dir) = manifest.parent() else {
            continue;
        };
        let Ok(raw) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        let Ok(doc) = toml::from_str::<toml::Value>(&raw) else {
            continue;
        };
        let catalog = doc.get("catalog").and_then(|v| v.as_table());
        let Some(templates) = doc.get("templates").and_then(|v| v.as_table()) else {
            continue;
        };
        let single_cat_id = catalog.and_then(|c| {
            if c.len() == 1 {
                c.keys().next().map(|s| s.as_str())
            } else {
                None
            }
        });

        for (name, val) in templates {
            let Some(cfg) = val.as_table() else {
                continue;
            };
            let cat_id = cfg
                .get("catalog_id")
                .and_then(|v| v.as_str())
                .or_else(|| {
                    if catalog.is_some_and(|c| c.contains_key(name)) {
                        Some(name.as_str())
                    } else {
                        single_cat_id
                    }
                })
                .unwrap_or(name.as_str());
            if target_id != name && target_id != cat_id {
                continue;
            }
            if let Some(undo) = cfg.get("undo_hook").and_then(|v| v.as_str()) {
                let cmd = expand_hook_cmd(undo, base_dir, mode);
                let _ = Command::new("sh")
                    .arg("-c")
                    .arg(&cmd)
                    .current_dir(base_dir)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                tracing::info!("templates: ran undo_hook for {name}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_noctalia_placeholders_and_filters() {
        let mut dark = HashMap::new();
        dark.insert("primary".to_string(), "#80d5c4".to_string());
        let light = dark.clone();
        let tpl = "a={{colors.primary.default.hex}} b={{colors.primary.dark.hex_stripped}} c={{colors.primary.default.rgb_csv}} d={{mode|upper}}";
        let out = render_noctalia_template(tpl, &dark, &light, "dark", "/tmp/w.png", Path::new("/tmp"));
        assert_eq!(out, "a=#80d5c4 b=80d5c4 c=128, 213, 196 d=DARK");
    }

    #[cfg(unix)]
    #[test]
    fn noninteractive_write_skips_pkexec_on_permission_denied_but_updates_writable_file() {
        use std::os::unix::fs::PermissionsExt;

        if unsafe { libc::geteuid() } == 0 {
            return;
        }

        let root = std::env::temp_dir().join(format!(
            "expd-templates-perm-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let existing_file = root.join("writable.json");
        std::fs::write(&existing_file, b"old").unwrap();
        std::fs::set_permissions(&existing_file, std::fs::Permissions::from_mode(0o644)).unwrap();

        let missing_file = root.join("new.json");

        // Lock directory read-only to simulate a root-owned directory (e.g. /etc/chromium/policies/managed)
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o555)).unwrap();

        // Already-owned file inside read-only dir can still be updated directly without pkexec.
        atomic_write_text(&existing_file, "updated", false).unwrap();
        assert_eq!(std::fs::read_to_string(&existing_file).unwrap(), "updated");

        // Missing file inside read-only dir fails with PermissionDenied immediately (no pkexec prompt).
        let err = atomic_write_text(&missing_file, "blocked", false).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);

        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }
}
