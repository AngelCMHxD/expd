use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Compositor-agnostic interface for reading and updating compositor configuration.
///
/// New compositors (e.g. Niri, Hyprland, Sway) can implement this trait and be
/// registered in [`active_adapter`] so the shared QML `CompositorTab`,
/// `MonitorLayoutEditor`, and `KeybindRecorder` work without UI rewrites.
pub trait CompositorConfigAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn config_path(&self) -> Option<PathBuf>;
    fn is_available(&self) -> bool;
    fn read_state(&self) -> Value;
    fn apply_patch(&self, payload: &Value) -> Value;
    /// Apply cursor theme and size in the active compositor configuration.
    /// Default no-op keeps non-cursor-managing adapters compatible.
    fn apply_cursor(&self, _theme: &str, _size: u32) -> Result<(), String> {
        Ok(())
    }
}

/// Returns the active compositor configuration adapter for the current session.
pub fn active_adapter() -> Option<Box<dyn CompositorConfigAdapter>> {
    let umbriel = UmbrielConfigAdapter::new();
    if umbriel.is_available() {
        return Some(Box::new(umbriel));
    }
    let labwc = crate::labwc_config::LabwcConfigAdapter::new();
    if labwc.is_available() {
        return Some(Box::new(labwc));
    }
    None
}

pub fn read_compositor_state() -> Value {
    match active_adapter() {
        Some(adapter) => {
            let mut state = adapter.read_state();
            if let Some(obj) = state.as_object_mut() {
                obj.insert("available".into(), json!(true));
                obj.insert("compositorId".into(), json!(adapter.id()));
                obj.insert("compositorName".into(), json!(adapter.display_name()));
                if let Some(p) = adapter.config_path() {
                    obj.insert("configPath".into(), json!(p.to_string_lossy().to_string()));
                }
            }
            state
        }
        None => json!({
            "ok": true,
            "available": false,
            "compositorId": "",
            "compositorName": "",
        }),
    }
}

pub fn apply_compositor_patch(payload: &Value) -> Value {
    match active_adapter() {
        Some(adapter) => {
            let mut res = adapter.apply_patch(payload);
            if let Some(obj) = res.as_object_mut() {
                obj.insert("available".into(), json!(true));
                obj.insert("compositorId".into(), json!(adapter.id()));
                obj.insert("compositorName".into(), json!(adapter.display_name()));
                if let Some(p) = adapter.config_path() {
                    obj.insert("configPath".into(), json!(p.to_string_lossy().to_string()));
                }
            }
            res
        }
        None => json!({
            "ok": false,
            "available": false,
            "error": "No supported compositor detected",
        }),
    }
}

pub fn apply_compositor_cursor(theme: &str, size: u32) -> Result<(), String> {
    if !crate::system_theme::is_valid_cursor_theme_name(theme) {
        return Err("Invalid cursor theme name".to_string());
    }
    match active_adapter() {
        Some(adapter) => adapter.apply_cursor(theme, size),
        None => Ok(()),
    }
}

pub struct UmbrielConfigAdapter {
    config_path: PathBuf,
    outputs_path: PathBuf,
    effects_dir: PathBuf,
}

impl UmbrielConfigAdapter {
    pub fn new() -> Self {
        let base = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("~/.config"))
            .join("umbriel");
        Self {
            config_path: base.join("config.toml"),
            outputs_path: base.join("outputs.toml"),
            effects_dir: PathBuf::from("/usr/share/umbriel/effects"),
        }
    }

    fn has_umbriel_session(&self) -> bool {
        if let Ok(sock) = std::env::var("UMBRIEL_SOCKET")
            && !sock.is_empty()
        {
            return true;
        }
        if let Some(sock) = crate::umbriel::socket_path()
            && sock.exists()
        {
            return true;
        }
        if let Ok(desk) = std::env::var("XDG_CURRENT_DESKTOP")
            && desk.to_lowercase().contains("umbriel")
        {
            return true;
        }
        false
    }

    fn discover_effects(&self) -> Value {
        let mut border = Vec::new();
        let mut cursor = Vec::new();
        let mut animation = Vec::new();
        let mut window = Vec::new();
        let mut screen = Vec::new();

        fn visit(
            base: &Path,
            dir: &Path,
            border: &mut Vec<String>,
            cursor: &mut Vec<String>,
            animation: &mut Vec<String>,
            window: &mut Vec<String>,
            screen: &mut Vec<String>,
        ) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
            paths.sort();
            for path in paths {
                if path.is_dir() {
                    visit(base, &path, border, cursor, animation, window, screen);
                } else if path.file_name().and_then(|n| n.to_str()) == Some("effect.toml")
                    && let Ok(rel) = path.relative_to(base)
                {
                    let parts: Vec<&str> = rel
                        .iter()
                        .filter_map(|c| c.to_str())
                        .collect();
                    if parts.len() >= 3 {
                        let kind = parts[0];
                        let name = parts[1].to_string();
                        let list: &mut Vec<String> = match kind {
                            "border" => &mut *border,
                            "cursor" => &mut *cursor,
                            "animation" => &mut *animation,
                            "window" => &mut *window,
                            "screen" => &mut *screen,
                            _ => continue,
                        };
                        if !list.contains(&name) {
                            list.push(name);
                        }
                    }
                }
            }
        }

        if self.effects_dir.is_dir() {
            visit(
                &self.effects_dir,
                &self.effects_dir,
                &mut border,
                &mut cursor,
                &mut animation,
                &mut window,
                &mut screen,
            );
        }

        json!({
            "border": border,
            "cursor": cursor,
            "animation": animation,
            "window": window,
            "screen": screen,
        })
    }

    fn read_live_outputs(&self) -> Vec<Value> {
        let Ok(out) = Command::new("umbriel").args(["outputs", "--json"]).output() else {
            return Vec::new();
        };
        if !out.status.success() {
            return Vec::new();
        }
        let Ok(text) = String::from_utf8(out.stdout) else {
            return Vec::new();
        };
        serde_json::from_str::<Vec<Value>>(text.trim()).unwrap_or_default()
    }

    fn ensure_effect_include(&self, text: &str, kind: &str, name: &str) -> String {
        let Ok(val) = toml::from_str::<toml::Value>(text) else {
            return text.to_string();
        };
        let prefix = format!("/usr/share/umbriel/effects/{kind}/");
        let mut files: Vec<Value> = val
            .get("include")
            .and_then(|v| v.get("files"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str())
                    .filter(|s| !s.starts_with(&prefix))
                    .map(|s| Value::String(s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        if !name.is_empty() {
            let eff_path = format!("{prefix}{name}/effect.toml");
            if Path::new(&eff_path).is_file()
                && !files.iter().any(|v| v.as_str() == Some(eff_path.as_str()))
            {
                files.push(Value::String(eff_path));
            }
        }
        set_toml_key(text, "include", "files", Some(&Value::Array(files)))
    }

    fn ensure_optional_outputs_include(text: &str) -> String {
        let Ok(val) = toml::from_str::<toml::Value>(text) else {
            return text.to_string();
        };
        let mut files: Vec<Value> = val
            .get("include")
            .and_then(|v| v.get("optional"))
            .and_then(|v| v.get("files"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str())
                    .map(|s| Value::String(s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        if !files.iter().any(|v| v.as_str() == Some("outputs.toml")) {
            files.push(Value::String("outputs.toml".into()));
            return set_toml_key(text, "include.optional", "files", Some(&Value::Array(files)));
        }
        text.to_string()
    }
}

impl Default for UmbrielConfigAdapter {
    fn default() -> Self {
        Self::new()
    }
}

trait PathExt {
    fn relative_to<'a>(&'a self, base: &Path) -> Result<&'a Path, ()>;
}

impl PathExt for Path {
    fn relative_to<'a>(&'a self, base: &Path) -> Result<&'a Path, ()> {
        self.strip_prefix(base).map_err(|_| ())
    }
}

impl CompositorConfigAdapter for UmbrielConfigAdapter {
    fn id(&self) -> &'static str {
        "umbriel"
    }

    fn display_name(&self) -> &'static str {
        "Umbriel"
    }

    fn config_path(&self) -> Option<PathBuf> {
        Some(self.config_path.clone())
    }

    fn is_available(&self) -> bool {
        self.config_path.is_file() && self.has_umbriel_session()
    }

    fn read_state(&self) -> Value {
        let cfg: toml::Value = std::fs::read_to_string(&self.config_path)
            .ok()
            .and_then(|s| toml::from_str::<toml::Value>(&s).ok())
            .unwrap_or_else(|| toml::Value::Table(toml::map::Map::new()));

        let out_cfg: toml::Value = std::fs::read_to_string(&self.outputs_path)
            .ok()
            .and_then(|s| toml::from_str::<toml::Value>(&s).ok())
            .unwrap_or_else(|| toml::Value::Table(toml::map::Map::new()));

        let mut binds = Vec::new();
        if let Some(raw_binds) = cfg.get("keybinds").and_then(|v| v.as_table()) {
            for (k, v) in raw_binds {
                if let Some(s) = v.as_str() {
                    binds.push(json!({
                        "key": k,
                        "action": s,
                        "repeat": true,
                        "allow_when_locked": false,
                        "allow_when_inhibited": false,
                    }));
                } else if let Some(tbl) = v.as_table() {
                    binds.push(json!({
                        "key": k,
                        "action": tbl.get("action").and_then(|x| x.as_str()).unwrap_or(""),
                        "repeat": tbl.get("repeat").and_then(|x| x.as_bool()).unwrap_or(true),
                        "allow_when_locked": tbl.get("allow_when_locked").and_then(|x| x.as_bool()).unwrap_or(false),
                        "allow_when_inhibited": tbl.get("allow_when_inhibited").and_then(|x| x.as_bool()).unwrap_or(false),
                    }));
                }
            }
        }

        let mut output_overrides: Map<String, Value> = Map::new();
        for src in [
            out_cfg.get("output").and_then(|v| v.as_table()),
            cfg.get("output").and_then(|v| v.as_table()),
        ]
        .into_iter()
        .flatten()
        {
            for (name, ocfg) in src {
                if let Ok(jv) = serde_json::to_value(ocfg)
                    && jv.is_object()
                {
                    output_overrides.insert(name.clone(), jv);
                }
            }
        }

        let mut outputs = Vec::new();
        for o in self.read_live_outputs() {
            let name = o.get("name").and_then(Value::as_str).unwrap_or("");
            let cname = o
                .get("config_name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(name);
            let ov = output_overrides
                .get(cname)
                .or_else(|| output_overrides.get(name))
                .and_then(Value::as_object);

            let mut uniq_modes = Vec::new();
            let mut seen_m = HashSet::new();
            let mut cur_mode = String::new();
            if let Some(modes) = o.get("modes").and_then(Value::as_array) {
                for m in modes {
                    let mw = m.get("width").and_then(Value::as_i64).unwrap_or(0);
                    let mh = m.get("height").and_then(Value::as_i64).unwrap_or(0);
                    let hz = (m.get("refresh_mhz").and_then(Value::as_f64).unwrap_or(60000.0) / 1000.0)
                        .round() as i64;
                    let ms = format!("{mw}x{mh}@{hz}");
                    if m.get("current").and_then(Value::as_bool).unwrap_or(false) {
                        cur_mode = ms.clone();
                    }
                    if seen_m.insert(ms.clone()) {
                        uniq_modes.push(Value::String(ms));
                    }
                }
            }

            let lsize = o.get("logical_size").and_then(Value::as_object);
            let lpos = o.get("position").and_then(Value::as_object);
            let pos_ov = ov.and_then(|m| m.get("position")).and_then(Value::as_array);
            let (pos_x, pos_y) = if let Some(arr) = pos_ov
                && arr.len() >= 2
            {
                (
                    arr[0].as_i64().unwrap_or(0),
                    arr[1].as_i64().unwrap_or(0),
                )
            } else {
                (
                    lpos.and_then(|p| p.get("x")).and_then(Value::as_i64).unwrap_or(0),
                    lpos.and_then(|p| p.get("y")).and_then(Value::as_i64).unwrap_or(0),
                )
            };

            let default_vrr = if o.get("adaptive_sync").and_then(Value::as_bool).unwrap_or(false) {
                "always"
            } else {
                "disabled"
            };

            outputs.push(json!({
                "name": name,
                "config_name": cname,
                "description": o.get("description").and_then(Value::as_str).unwrap_or(cname),
                "scale": ov.and_then(|m| m.get("scale")).and_then(Value::as_f64)
                    .or_else(|| o.get("scale").and_then(Value::as_f64))
                    .unwrap_or(1.0),
                "mode": ov.and_then(|m| m.get("mode")).and_then(Value::as_str)
                    .unwrap_or(&cur_mode),
                "modes": uniq_modes,
                "logical_w": lsize.and_then(|s| s.get("width")).and_then(Value::as_i64).unwrap_or(1920),
                "logical_h": lsize.and_then(|s| s.get("height")).and_then(Value::as_i64).unwrap_or(1080),
                "pos_x": pos_x,
                "pos_y": pos_y,
                "transform": ov.and_then(|m| m.get("transform")).and_then(Value::as_str)
                    .or_else(|| o.get("transform").and_then(Value::as_str))
                    .unwrap_or("normal"),
                "vrr": ov.and_then(|m| m.get("vrr")).and_then(Value::as_str).unwrap_or(default_vrr),
                "hdr": ov.and_then(|m| m.get("hdr")).and_then(Value::as_str).unwrap_or("off"),
                "bit_depth": ov.and_then(|m| m.get("bit_depth")).and_then(Value::as_i64).unwrap_or(8),
                "tearing": ov.and_then(|m| m.get("tearing")).and_then(Value::as_bool).unwrap_or(false),
                "direct_scanout": ov.and_then(|m| m.get("direct_scanout")).and_then(Value::as_bool).unwrap_or(true),
                "workspace_axis": ov.and_then(|m| m.get("workspace_axis")).and_then(Value::as_str).unwrap_or("vertical"),
                "cyclic_workspaces": ov.and_then(|m| m.get("cyclic_workspaces")).and_then(Value::as_bool).unwrap_or(false),
                "focus_at_startup": ov.and_then(|m| m.get("focus_at_startup")).and_then(Value::as_bool).unwrap_or(false),
            }));
        }

        let fm = match get_toml(&cfg, "input.focus.follows_mouse") {
            Some(toml::Value::Boolean(b)) => if *b { "sloppy" } else { "off" }.to_string(),
            Some(toml::Value::String(s)) => s.clone(),
            _ => "off".to_string(),
        };

        json!({
            "ok": true,
            "capabilities": {
                "subTabs": ["layout", "looks", "effects", "overview", "input", "binds", "outputs", "system"],
                "isUmbriel": true,
                "isLabwc": false,
                "supportsBindFlags": true,
                "supportsXkbEnv": false,
                "supportsDesktopCount": false,
                "supportsTouchpadMiddleEmulation": false,
                "supportsTouchpadLeftHanded": false,
            },
            "general": {
                "mod_key": get_str(&cfg, "general.mod_key", "Super"),
                "show_cheatsheet": get_bool(&cfg, "general.show_cheatsheet", true),
                "xwayland": get_bool(&cfg, "general.xwayland", true),
                "xwayland_native_resolution": get_bool(&cfg, "general.xwayland_native_resolution", false),
                "xwayland_xsettings": get_bool(&cfg, "general.xwayland_xsettings", true),
                "attach_modal_dialogs": get_bool(&cfg, "general.attach_modal_dialogs", true),
                "focus_on_activate": get_bool(&cfg, "general.focus_on_activate", false),
                "honor_restored_maximize": get_bool(&cfg, "general.honor_restored_maximize", false),
                "nvidia_sync_workaround": get_bool(&cfg, "general.nvidia_sync_workaround", true),
                "autostart": get_str_vec(&cfg, "general.autostart"),
                "disable_dynamic_confirmation": get_bool(&cfg, "screencast.disable_dynamic_confirmation", false),
            },
            "layout": {
                "mode": get_str(&cfg, "layout.mode", "scrolling"),
                "gap": get_int(&cfg, "layout.gap", 8),
                "client_maximize": get_str(&cfg, "layout.client_maximize", "column"),
                "default_extent_fraction": get_float(&cfg, "layout.scrolling.default_extent_fraction", 0.5),
                "center_focused": get_str(&cfg, "layout.scrolling.center_focused", "never"),
                "center_underfull_strip": get_bool(&cfg, "layout.scrolling.center_underfull_strip", true),
                "center_on_overview_select": get_bool(&cfg, "layout.scrolling.center_on_overview_select", false),
                "scroll_step": get_int(&cfg, "layout.scrolling.scroll_step", 60),
                "master_position": get_str(&cfg, "layout.master.position", "left"),
                "master_width": get_float(&cfg, "layout.master.default_width_fraction", 0.55),
                "master_new_becomes_master": get_bool(&cfg, "layout.master.new_becomes_master", false),
                "master_new_on_top": get_bool(&cfg, "layout.master.new_on_top", true),
                "dwindle_preserve_split": get_bool(&cfg, "layout.dwindle.preserve_split", false),
                "dwindle_new_toward_cursor": get_bool(&cfg, "layout.dwindle.new_toward_cursor", false),
                "stacking_drop_zones": get_bool(&cfg, "layout.stacking.drop_zones", true),
                "tabs_default_display": get_str(&cfg, "layout.tabs.default_display", "normal"),
                "tabs_new_position": get_str(&cfg, "layout.tabs.new_tab_position", "end"),
                "tabs_middle_click_closes": get_bool(&cfg, "layout.tabs.middle_click_closes", false),
                "tabs_scroll_switches": get_bool(&cfg, "layout.tabs.scroll_switches_tabs", true),
                "tabs_wrap_focus": get_bool(&cfg, "layout.tabs.wrap_focus", true),
                "struts_left": get_int(&cfg, "layout.struts.left", 0),
                "struts_right": get_int(&cfg, "layout.struts.right", 0),
                "struts_top": get_int(&cfg, "layout.struts.top", 0),
                "struts_bottom": get_int(&cfg, "layout.struts.bottom", 0),
            },
            "appearance": {
                "border_width": get_int(&cfg, "appearance.border_width", 2),
                "outer_border_width": get_int(&cfg, "appearance.outer_border_width", 0),
                "corner_radius": get_int(&cfg, "appearance.corner_radius", 10),
                "drag_opacity": get_float(&cfg, "appearance.drag_opacity", 0.75),
                "prefer_no_csd": get_bool(&cfg, "appearance.prefer_no_csd", true),
                "opaque_fullscreen": get_bool(&cfg, "appearance.opaque_fullscreen", true),
                "blur_enabled": get_bool(&cfg, "appearance.blur.enabled", true),
                "blur_radius": get_int(&cfg, "appearance.blur.radius", 5),
                "blur_passes": get_int(&cfg, "appearance.blur.passes", 2),
                "blur_optimized": get_bool(&cfg, "appearance.blur.optimized", true),
                "blur_client_requests": get_bool(&cfg, "appearance.blur.client_requests", true),
                "blur_noise": get_float(&cfg, "appearance.blur.noise", 0.02),
                "blur_brightness": get_float(&cfg, "appearance.blur.brightness", 0.9),
                "blur_contrast": get_float(&cfg, "appearance.blur.contrast", 0.9),
                "blur_saturation": get_float(&cfg, "appearance.blur.saturation", 1.1),
                "shadow_enabled": get_bool(&cfg, "appearance.shadow.enabled", true),
                "shadow_softness": get_int(&cfg, "appearance.shadow.softness", 10),
                "shadow_offset_x": get_int(&cfg, "appearance.shadow.offset_x", 2),
                "shadow_offset_y": get_int(&cfg, "appearance.shadow.offset_y", 2),
                "title_bar_mode": get_str(&cfg, "appearance.title_bar.mode", "off"),
                "title_bar_height": get_int(&cfg, "appearance.title_bar.height", 28),
                "title_bar_button_position": get_str(&cfg, "appearance.title_bar.button_position", "right"),
                "title_bar_title_align": get_str(&cfg, "appearance.title_bar.title_align", "left"),
                "title_bar_button_glyph": get_str(&cfg, "appearance.title_bar.button_glyph", "hover"),
                "title_bar_button_bg": get_bool(&cfg, "appearance.title_bar.button_background", true),
                "tab_bar_visible": get_bool(&cfg, "appearance.tab_bar.visible", true),
                "tab_bar_style": get_str(&cfg, "appearance.tab_bar.style", "titles"),
                "tab_bar_position": get_str(&cfg, "appearance.tab_bar.position", "top"),
                "tab_bar_height": get_int(&cfg, "appearance.tab_bar.height", 24),
                "tab_bar_hide_when_single": get_bool(&cfg, "appearance.tab_bar.hide_when_single", false),
                "tab_bar_overflow": get_str(&cfg, "appearance.tab_bar.overflow", "scroll"),
            },
            "effects": {
                "border": get_str(&cfg, "effects.border", ""),
                "border_unfocused": get_bool(&cfg, "effects.border_unfocused", false),
                "cursor": get_str(&cfg, "effects.cursor", ""),
                "window": get_str(&cfg, "effects.window", ""),
                "screen": get_str(&cfg, "effects.screen", ""),
                "in_capture": get_bool(&cfg, "effects.in_capture", false),
                "max_fps": get_int(&cfg, "effects.max_fps", 0),
                "anim_enabled": get_bool(&cfg, "animation.enabled", true),
                "anim_duration_ms": get_int(&cfg, "animation.duration_ms", 250),
                "windows_in_style": get_str(&cfg, "animation.windows_in.style", "popin"),
                "windows_out_style": get_str(&cfg, "animation.windows_out.style", "popin"),
                "workspace_style": get_str(&cfg, "animation.workspaces.style", "slide"),
                "drag_physics": get_bool(&cfg, "animation.windows_drag.physics", false),
                "dim_unfocused_enabled": get_bool(&cfg, "animation.dim_unfocused.enabled", false),
                "dim_unfocused_dim": get_float(&cfg, "animation.dim_unfocused.dim", 0.0),
                "dialogs_dim": get_float(&cfg, "animation.dialogs.dim", 0.3),
                "scratchpad_dim": get_float(&cfg, "animation.scratchpad.dim", 0.8),
                "scratchpad_blur": get_bool(&cfg, "animation.scratchpad.blur", false),
                "layers_enabled": get_bool(&cfg, "animation.layers.enabled", false),
            },
            "overview": {
                "zoom": get_float(&cfg, "overview.zoom", 0.5),
                "background_blur": get_bool(&cfg, "overview.background_blur", true),
                "titles": get_bool(&cfg, "overview.titles", true),
                "close_buttons": get_bool(&cfg, "overview.close_buttons", true),
                "shortcuts": get_bool(&cfg, "overview.shortcuts", true),
                "workspace_wallpaper": get_bool(&cfg, "overview.workspace_wallpaper", true),
                "spread_all_outputs": get_bool(&cfg, "overview.spread.all_outputs", true),
                "spread_all_workspaces": get_bool(&cfg, "overview.spread.all_workspaces", true),
                "tl_enabled": get_bool(&cfg, "hot_corners.top_left.enabled", false),
                "tl_delay_ms": get_int(&cfg, "hot_corners.top_left.delay_ms", 500),
                "tr_enabled": get_bool(&cfg, "hot_corners.top_right.enabled", false),
                "bl_enabled": get_bool(&cfg, "hot_corners.bottom_left.enabled", false),
                "br_enabled": get_bool(&cfg, "hot_corners.bottom_right.enabled", false),
            },
            "input": {
                "follows_mouse": fm,
                "hover_raises": get_bool(&cfg, "input.focus.hover_raises", true),
                "refocus_raises": get_bool(&cfg, "input.focus.refocus_raises", true),
                "numlock_toggle": get_bool(&cfg, "input.keyboard.numlock_toggle", false),
                "repeat_delay": get_int(&cfg, "input.keyboard.repeat_delay", 600),
                "repeat_rate": get_int(&cfg, "input.keyboard.repeat_rate", 25),
                "track_layout": get_str(&cfg, "input.keyboard.track_layout", "global"),
                "tp_enabled": get_bool(&cfg, "input.touchpad.enabled", true),
                "tp_natural_scroll": get_bool(&cfg, "input.touchpad.natural_scroll", false),
                "tp_tap": get_bool(&cfg, "input.touchpad.tap", true),
                "tp_tap_and_drag": get_bool(&cfg, "input.touchpad.tap_and_drag", true),
                "tp_dwt": get_bool(&cfg, "input.touchpad.disable_while_typing", true),
                "tp_disable_ext": get_bool(&cfg, "input.touchpad.disable_on_external_mouse", false),
                "tp_click_method": get_str(&cfg, "input.touchpad.click_method", "button_areas"),
                "tp_scroll_method": get_str(&cfg, "input.touchpad.scroll_method", "two_finger"),
                "tp_sensitivity": get_float(&cfg, "input.touchpad.sensitivity", 0.0),
                "tp_accel": get_str(&cfg, "input.touchpad.accel_profile", "adaptive"),
                "mouse_natural_scroll": get_bool(&cfg, "input.mouse.natural_scroll", false),
                "mouse_sensitivity": get_float(&cfg, "input.mouse.sensitivity", 0.0),
                "mouse_accel": get_str(&cfg, "input.mouse.accel_profile", "adaptive"),
                "middle_click_paste": get_bool(&cfg, "input.middle_click_paste", true),
                "client_window_drag": get_bool(&cfg, "input.client_window_drag", true),
                "window_drag_toggle": get_str(&cfg, "input.window_drag_toggle", "none"),
                "mod_right_double_click": get_str(&cfg, "input.mod_right_double_click", "none"),
                "cursor_theme": get_str(&cfg, "input.cursor.theme", ""),
                "cursor_size": get_int(&cfg, "input.cursor.size", 24),
                "cursor_follows_focus": get_bool(&cfg, "input.cursor.follows_focus", false),
                "cursor_hardware": get_bool(&cfg, "input.cursor.hardware_cursor", true),
                "cursor_hide_typing": get_bool(&cfg, "input.cursor.hide_when_typing", false),
                "cursor_hide_touch": get_bool(&cfg, "input.cursor.hide_on_touch", true),
            },
            "keybinds": binds,
            "outputs": outputs,
            "available_effects": self.discover_effects(),
        })
    }

    fn apply_patch(&self, payload: &Value) -> Value {
        if !self.config_path.is_file() {
            return json!({
                "ok": false,
                "error": format!("Missing {}", self.config_path.display()),
            });
        }

        let Ok(orig_config) = std::fs::read_to_string(&self.config_path) else {
            return json!({ "ok": false, "error": "Failed to read config.toml" });
        };
        let orig_outputs = if self.outputs_path.is_file() {
            std::fs::read_to_string(&self.outputs_path).ok()
        } else {
            None
        };

        let mut text = orig_config.clone();
        let mut out_text = orig_outputs.clone();

        let action = payload.get("action").and_then(Value::as_str).unwrap_or("batch");

        match action {
            "set_effect" => {
                let kind = payload.get("kind").and_then(Value::as_str).unwrap_or("border");
                let name = payload.get("name").and_then(Value::as_str).unwrap_or("");
                text = self.ensure_effect_include(&text, kind, name);
                let val = if name.is_empty() {
                    None
                } else {
                    Some(Value::String(name.to_string()))
                };
                text = set_toml_key(&text, "effects", kind, val.as_ref());
            }
            "set_workspace_style" => {
                let style = payload.get("style").and_then(Value::as_str).unwrap_or("slide");
                if style == "reveal" {
                    if let Ok(parsed) = toml::from_str::<toml::Value>(&text) {
                        let wipe = "/usr/share/umbriel/effects/animation/workspace_wipe/effect.toml";
                        let mut files: Vec<Value> = parsed
                            .get("include")
                            .and_then(|v| v.get("files"))
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|x| x.as_str())
                                    .map(|s| Value::String(s.to_string()))
                                    .collect()
                            })
                            .unwrap_or_default();
                        if Path::new(wipe).is_file()
                            && !files.iter().any(|v| v.as_str() == Some(wipe))
                        {
                            files.push(Value::String(wipe.into()));
                            text = set_toml_key(&text, "include", "files", Some(&Value::Array(files)));
                        }
                    }
                    text = set_toml_key(&text, "animation.workspaces", "style", Some(&json!("reveal")));
                    text = set_toml_key(
                        &text,
                        "animation.workspaces",
                        "effect",
                        Some(&json!("workspace_wipe")),
                    );
                } else {
                    text = set_toml_key(&text, "animation.workspaces", "style", Some(&json!("slide")));
                    text = set_toml_key(&text, "animation.workspaces", "effect", None);
                }
            }
            "set_bind" => {
                let old_key = payload.get("old_key").and_then(Value::as_str).unwrap_or("");
                let key = payload.get("key").and_then(Value::as_str).unwrap_or("").trim();
                let act = payload
                    .get("bind_action")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if key.is_empty() || act.is_empty() {
                    return json!({ "ok": false, "error": "Key and action are required" });
                }
                if !old_key.is_empty() && old_key != key {
                    text = set_toml_key(&text, "keybinds", old_key, None);
                }
                let repeat = payload.get("repeat").and_then(Value::as_bool).unwrap_or(true);
                let allow_locked = payload
                    .get("allow_when_locked")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let allow_inhib = payload
                    .get("allow_when_inhibited")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let val = if repeat && !allow_locked && !allow_inhib {
                    json!(act)
                } else {
                    let mut m = Map::new();
                    m.insert("action".into(), json!(act));
                    if !repeat {
                        m.insert("repeat".into(), json!(false));
                    }
                    if allow_locked {
                        m.insert("allow_when_locked".into(), json!(true));
                    }
                    if allow_inhib {
                        m.insert("allow_when_inhibited".into(), json!(true));
                    }
                    Value::Object(m)
                };
                text = set_toml_key(&text, "keybinds", key, Some(&val));
            }
            "delete_bind" => {
                let key = payload.get("key").and_then(Value::as_str).unwrap_or("");
                if !key.is_empty() {
                    text = set_toml_key(&text, "keybinds", key, None);
                }
            }
            "set_outputs_positions" => {
                let Some(positions) = payload.get("positions").and_then(Value::as_array) else {
                    return json!({ "ok": false, "error": "No output positions provided" });
                };
                if positions.is_empty() {
                    return json!({ "ok": false, "error": "No output positions provided" });
                }
                let target_outputs = out_text.is_some();
                let mut tgt = out_text.clone().unwrap_or_else(|| text.clone());
                let min_x = positions
                    .iter()
                    .map(|p| p.get("x").and_then(Value::as_i64).unwrap_or(0))
                    .min()
                    .unwrap_or(0);
                let min_y = positions
                    .iter()
                    .map(|p| p.get("y").and_then(Value::as_i64).unwrap_or(0))
                    .min()
                    .unwrap_or(0);
                for p in positions {
                    let cname = p.get("config_name").and_then(Value::as_str).unwrap_or("");
                    if cname.is_empty() {
                        continue;
                    }
                    let sec = format!("output.\"{cname}\"");
                    let nx = p.get("x").and_then(Value::as_i64).unwrap_or(0) - min_x;
                    let ny = p.get("y").and_then(Value::as_i64).unwrap_or(0) - min_y;
                    tgt = set_toml_key(&tgt, &sec, "position", Some(&json!([nx, ny])));
                }
                if target_outputs {
                    out_text = Some(tgt);
                    text = Self::ensure_optional_outputs_include(&text);
                } else {
                    text = tgt;
                }
            }
            "set_output" => {
                let cname = payload.get("config_name").and_then(Value::as_str).unwrap_or("");
                if cname.is_empty() {
                    return json!({ "ok": false, "error": "Missing output name" });
                }
                let target_outputs = out_text.is_some();
                let mut tgt = out_text.clone().unwrap_or_else(|| text.clone());
                let sec = format!("output.\"{cname}\"");
                for k in [
                    "scale",
                    "mode",
                    "transform",
                    "vrr",
                    "hdr",
                    "bit_depth",
                    "tearing",
                    "direct_scanout",
                    "workspace_axis",
                    "cyclic_workspaces",
                    "focus_at_startup",
                ] {
                    if let Some(v) = payload.get(k) {
                        tgt = set_toml_key(&tgt, &sec, k, Some(v));
                    }
                }
                if target_outputs {
                    out_text = Some(tgt);
                    text = Self::ensure_optional_outputs_include(&text);
                } else {
                    text = tgt;
                }
            }
            _ => {
                let updates: Vec<&Value> = if let Some(arr) = payload.get("updates").and_then(Value::as_array) {
                    arr.iter().collect()
                } else if payload.get("section").is_some() {
                    vec![payload]
                } else {
                    Vec::new()
                };
                for u in updates {
                    if let (Some(sec), Some(key)) = (
                        u.get("section").and_then(Value::as_str),
                        u.get("key").and_then(Value::as_str),
                    ) {
                        let val = u.get("value").filter(|v| !v.is_null());
                        text = set_toml_key(&text, sec, key, val);
                    }
                }
            }
        }

        if let Err(err) = toml::from_str::<toml::Value>(&text) {
            return json!({ "ok": false, "error": format!("TOML syntax error: {err}") });
        }
        if let Some(ref ot) = out_text
            && let Err(err) = toml::from_str::<toml::Value>(ot)
        {
            return json!({ "ok": false, "error": format!("TOML syntax error in outputs.toml: {err}") });
        }

        if let Err(err) = std::fs::write(&self.config_path, &text) {
            return json!({ "ok": false, "error": format!("Write failed: {err}") });
        }
        if let Some(ref ot) = out_text
            && let Err(err) = std::fs::write(&self.outputs_path, ot)
        {
            let _ = std::fs::write(&self.config_path, &orig_config);
            return json!({ "ok": false, "error": format!("Write outputs.toml failed: {err}") });
        }

        let val_out = Command::new("umbriel").args(["config", "validate"]).output();
        if let Ok(out) = val_out
            && !out.status.success()
        {
            let _ = std::fs::write(&self.config_path, &orig_config);
            if let Some(ref orig_out) = orig_outputs {
                let _ = std::fs::write(&self.outputs_path, orig_out);
            }
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let err = if !stderr.is_empty() {
                stderr
            } else if !stdout.is_empty() {
                stdout
            } else {
                "Validation failed".into()
            };
            return json!({ "ok": false, "error": err });
        }

        let _ = Command::new("umbriel").args(["msg", "config-reload"]).output();

        let mut res = self.read_state();
        if let Some(obj) = res.as_object_mut() {
            obj.insert("saved".into(), json!(true));
        }
        res
    }

    fn apply_cursor(&self, theme: &str, size: u32) -> Result<(), String> {
        if !self.config_path.is_file() {
            return Ok(());
        }
        let orig_config = std::fs::read_to_string(&self.config_path)
            .map_err(|e| format!("Read config failed: {e}"))?;
        let text = Self::apply_cursor_to_toml(&orig_config, theme, size);
        if text == orig_config {
            return Ok(());
        }
        toml::from_str::<toml::Value>(&text)
            .map_err(|e| format!("TOML syntax error: {e}"))?;

        write_atomic_file(&self.config_path, &text)
            .map_err(|e| format!("Write failed: {e}"))?;

        if let Ok(out) = Command::new("umbriel").args(["config", "validate"]).output()
            && !out.status.success()
        {
            let _ = write_atomic_file(&self.config_path, &orig_config);
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let err = if !stderr.is_empty() {
                stderr
            } else if !stdout.is_empty() {
                stdout
            } else {
                "Validation failed".into()
            };
            return Err(err);
        }

        let _ = Command::new("umbriel").args(["msg", "config-reload"]).output();
        Ok(())
    }
}

impl UmbrielConfigAdapter {
    fn apply_cursor_to_toml(text: &str, theme: &str, size: u32) -> String {
        let theme = theme.trim();
        let size = size.clamp(16, 64);
        let mut out = if theme.is_empty() {
            set_toml_key(text, "input.cursor", "theme", None)
        } else {
            set_toml_key(text, "input.cursor", "theme", Some(&json!(theme)))
        };
        out = set_toml_key(&out, "input.cursor", "size", Some(&json!(size)));
        out
    }
}

fn write_atomic_file(path: &Path, content: &str) -> std::io::Result<()> {
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let pid = std::process::id();
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.toml");
    let tmp = path.with_file_name(format!(".{fname}.{pid}.{seq}.tmp"));
    let res = std::fs::write(&tmp, content.as_bytes()).and_then(|()| std::fs::rename(&tmp, path));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

fn get_toml<'a>(root: &'a toml::Value, path: &str) -> Option<&'a toml::Value> {
    let mut cur = root;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    Some(cur)
}

fn get_str(root: &toml::Value, path: &str, default: &str) -> String {
    get_toml(root, path)
        .and_then(|v| v.as_str())
        .unwrap_or(default)
        .to_string()
}

fn get_bool(root: &toml::Value, path: &str, default: bool) -> bool {
    get_toml(root, path)
        .and_then(|v| v.as_bool())
        .unwrap_or(default)
}

fn get_int(root: &toml::Value, path: &str, default: i64) -> i64 {
    match get_toml(root, path) {
        Some(toml::Value::Integer(i)) => *i,
        Some(toml::Value::Float(f)) => *f as i64,
        _ => default,
    }
}

fn get_float(root: &toml::Value, path: &str, default: f64) -> f64 {
    match get_toml(root, path) {
        Some(toml::Value::Float(f)) => *f,
        Some(toml::Value::Integer(i)) => *i as f64,
        _ => default,
    }
}

fn get_str_vec(root: &toml::Value, path: &str) -> Vec<String> {
    get_toml(root, path)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn format_toml_value(val: &Value) -> String {
    match val {
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else if let Some(u) = n.as_u64() {
                u.to_string()
            } else if let Some(f) = n.as_f64() {
                let s = format!("{f:.3}");
                let s = s.trim_end_matches('0').trim_end_matches('.');
                if s.contains('.') {
                    s.to_string()
                } else {
                    format!("{s}.0")
                }
            } else {
                "0".into()
            }
        }
        Value::String(s) => {
            let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
            format!("\"{escaped}\"")
        }
        Value::Array(arr) => {
            if arr.len() > 2 && arr.iter().all(|x| x.is_string()) {
                let inner: Vec<String> = arr
                    .iter()
                    .map(|x| format!("  {}", format_toml_value(x)))
                    .collect();
                format!("[\n{},\n]", inner.join(",\n"))
            } else {
                let inner: Vec<String> = arr.iter().map(format_toml_value).collect();
                format!("[{}]", inner.join(", "))
            }
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{k} = {}", format_toml_value(v)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        Value::Null => "\"\"".into(),
    }
}

fn is_section_header(line: &str, section: &str, commented: bool) -> bool {
    let mut s = line.trim_start();
    if commented {
        let Some(rest) = s.strip_prefix('#') else {
            return false;
        };
        s = rest.trim_start();
    }
    let Some(rest) = s.strip_prefix('[') else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(section) else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(']') else {
        return false;
    };
    let rest = rest.trim_start();
    rest.is_empty() || rest.starts_with('#')
}

fn find_section_bounds(lines: &[String], section: &str) -> (Option<usize>, usize, bool) {
    for commented in [false, true] {
        for (i, line) in lines.iter().enumerate() {
            if is_section_header(line, section, commented) {
                let mut end = lines.len();
                for (j, next) in lines.iter().enumerate().skip(i + 1) {
                    let stripped = next.trim();
                    if stripped.starts_with('[') && !stripped.starts_with("[#") {
                        end = j;
                        break;
                    }
                    if commented {
                        if let Some(after) = stripped.strip_prefix('#')
                            && after.trim_start().starts_with('[')
                        {
                            end = j;
                            break;
                        }
                    }
                }
                return (Some(i), end, commented);
            }
        }
    }
    (None, lines.len(), false)
}

fn key_matches(line: &str, key: &str, commented: bool) -> bool {
    let mut s = line.trim_start();
    if commented {
        let Some(rest) = s.strip_prefix('#') else {
            return false;
        };
        s = rest.trim_start();
    }
    let rest = if let Some(after) = s.strip_prefix('"') {
        let Some(after_key) = after.strip_prefix(key) else {
            return false;
        };
        let Some(after_q) = after_key.strip_prefix('"') else {
            return false;
        };
        after_q
    } else if let Some(after_key) = s.strip_prefix(key) {
        after_key
    } else {
        return false;
    };
    rest.trim_start().starts_with('=')
}

fn statement_span(lines: &[String], start: usize, end: usize) -> usize {
    let mut in_sq = false;
    let mut in_dq = false;
    let mut depth: i32 = 0;
    for idx in start..end {
        let bytes = lines[idx].as_bytes();
        let mut j = 0;
        while j < bytes.len() {
            let ch = bytes[j] as char;
            if ch == '\\' && in_dq {
                j += 2;
                continue;
            }
            if ch == '"' && !in_sq {
                in_dq = !in_dq;
            } else if ch == '\'' && !in_dq {
                in_sq = !in_sq;
            } else if !in_sq && !in_dq {
                if ch == '#' {
                    break;
                }
                if ch == '[' || ch == '{' {
                    depth += 1;
                } else if ch == ']' || ch == '}' {
                    depth -= 1;
                }
            }
            j += 1;
        }
        if depth <= 0 {
            return idx;
        }
    }
    start
}

fn needs_key_quoting(key: &str) -> bool {
    key.is_empty()
        || key
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
}

pub fn set_toml_key(text: &str, section: &str, key: &str, value: Option<&Value>) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let (hdr_opt, end_idx, was_commented) = find_section_bounds(&lines, section);
    let key_str = if needs_key_quoting(key) {
        format_toml_value(&Value::String(key.to_string()))
    } else {
        key.to_string()
    };
    let new_lines: Option<Vec<String>> = value.map(|v| {
        format!("{key_str} = {}", format_toml_value(v))
            .lines()
            .map(String::from)
            .collect()
    });

    let Some(hdr_idx) = hdr_opt else {
        let Some(nl) = new_lines else {
            return text.to_string();
        };
        if lines.last().is_some_and(|l| !l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push(format!("[{section}]"));
        lines.extend(nl);
        return lines.join("\n") + "\n";
    };

    if was_commented {
        if new_lines.is_none() {
            return text.to_string();
        }
        lines[hdr_idx] = format!("[{section}]");
    }

    for i in (hdr_idx + 1)..end_idx {
        if key_matches(&lines[i], key, false) {
            let span_end = statement_span(&lines, i, end_idx);
            if let Some(nl) = new_lines {
                lines.splice(i..=span_end, nl);
            } else {
                lines.drain(i..=span_end);
            }
            return lines.join("\n") + "\n";
        }
    }

    let Some(nl) = new_lines else {
        return lines.join("\n") + "\n";
    };

    for i in (hdr_idx + 1)..end_idx {
        if key_matches(&lines[i], key, true) {
            lines.splice(i..=i, nl);
            return lines.join("\n") + "\n";
        }
    }

    let mut insert_at = end_idx;
    while insert_at > hdr_idx + 1 && lines[insert_at - 1].trim().is_empty() {
        insert_at -= 1;
    }
    lines.splice(insert_at..insert_at, nl);
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_surgical_update_preserves_comments() {
        let src = "# header\n[layout]\n# gap comment\ngap = 8\nmode = \"scrolling\"\n\n[appearance]\n# corner_radius = 12\n";
        let out = set_toml_key(src, "layout", "gap", Some(&json!(16)));
        assert!(out.contains("# gap comment\ngap = 16\n"));
        assert!(out.contains("mode = \"scrolling\""));
        let out2 = set_toml_key(&out, "appearance", "corner_radius", Some(&json!(14)));
        assert!(out2.contains("\ncorner_radius = 14\n"));
        let out3 = set_toml_key(&out2, "layout", "mode", None);
        assert!(!out3.contains("mode = \"scrolling\""));
    }

    #[test]
    fn toml_quoted_key_update_and_delete() {
        let src = "[keybinds]\n\"Mod+Return\" = \"spawn foot\"\n";
        let out = set_toml_key(src, "keybinds", "Mod+Return", Some(&json!("spawn kitty")));
        assert!(out.contains("\"Mod+Return\" = \"spawn kitty\""));
        let out2 = set_toml_key(&out, "keybinds", "Mod+Return", None);
        assert!(!out2.contains("Mod+Return"));
    }

    #[test]
    fn toml_document_with_leading_comment_parses_and_updates() {
        let src = "# Umbriel starting configuration\n\n[layout]\ngap = 10\nmode = \"scrolling\"\n";
        let parsed: toml::Value = toml::from_str(src).expect("should parse full TOML doc");
        assert_eq!(get_int(&parsed, "layout.gap", 0), 10);
        let out = set_toml_key(src, "layout", "gap", Some(&json!(12)));
        assert!(out.starts_with("# Umbriel starting configuration\n"));
        assert!(out.contains("gap = 12\n"));
        assert!(toml::from_str::<toml::Value>(&out).is_ok());
    }

    #[test]
    fn umbriel_apply_cursor_updates_and_clears_theme_cleanly() {
        let src = "# Keep comment\n[layout]\ngap = 8\n\n[input.cursor]\nhardware_cursor = true\n";
        let updated = UmbrielConfigAdapter::apply_cursor_to_toml(src, "breeze", 32);
        let parsed: toml::Value = toml::from_str(&updated).expect("valid TOML");
        assert_eq!(get_str(&parsed, "input.cursor.theme", ""), "breeze");
        assert_eq!(get_int(&parsed, "input.cursor.size", 0), 32);
        assert!(get_bool(&parsed, "input.cursor.hardware_cursor", false));
        assert!(updated.contains("# Keep comment"));

        // Clearing theme back to system default removes `theme` while preserving `size`
        let cleared = UmbrielConfigAdapter::apply_cursor_to_toml(&updated, "", 24);
        let parsed2: toml::Value = toml::from_str(&cleared).expect("valid TOML");
        assert_eq!(get_str(&parsed2, "input.cursor.theme", ""), "");
        assert_eq!(get_int(&parsed2, "input.cursor.size", 0), 24);
        assert!(!cleared.contains("theme ="));
    }
}
