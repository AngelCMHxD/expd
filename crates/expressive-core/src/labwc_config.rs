use crate::compositor_config::CompositorConfigAdapter;
use quick_xml::Reader;
use quick_xml::events::Event;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
enum XmlNode {
    Decl(String),
    Comment(String),
    Text(String),
    CData(String),
    PI(String),
    Element {
        name: String,
        attrs: Vec<(String, String)>,
        children: Vec<XmlNode>,
    },
}

fn xml_escape_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn xml_escape_attr(s: &str) -> String {
    xml_escape_text(s)
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn parse_xml_nodes(src: &str) -> Result<Vec<XmlNode>, String> {
    let mut reader = Reader::from_str(src);
    reader.config_mut().check_end_names = true;

    let mut stack: Vec<(String, Vec<(String, String)>, Vec<XmlNode>)> = Vec::new();
    let mut roots: Vec<XmlNode> = Vec::new();

    let push_node = |stack: &mut Vec<(String, Vec<(String, String)>, Vec<XmlNode>)>,
                     roots: &mut Vec<XmlNode>,
                     node: XmlNode| {
        if let Some(top) = stack.last_mut() {
            top.2.push(node);
        } else {
            roots.push(node);
        }
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attrs = Vec::new();
                for a in e.attributes() {
                    let a = a.map_err(|err| format!("XML attribute error: {err}"))?;
                    let k = String::from_utf8_lossy(a.key.as_ref()).to_string();
                    let v = a
                        .decoded_and_normalized_value(quick_xml::XmlVersion::Explicit1_0, reader.decoder())
                        .map_err(|err| format!("XML attr decode error: {err}"))?
                        .into_owned();
                    attrs.push((k, v));
                }
                stack.push((name, attrs, Vec::new()));
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attrs = Vec::new();
                for a in e.attributes() {
                    let a = a.map_err(|err| format!("XML attribute error: {err}"))?;
                    let k = String::from_utf8_lossy(a.key.as_ref()).to_string();
                    let v = a
                        .decoded_and_normalized_value(quick_xml::XmlVersion::Explicit1_0, reader.decoder())
                        .map_err(|err| format!("XML attr decode error: {err}"))?
                        .into_owned();
                    attrs.push((k, v));
                }
                push_node(
                    &mut stack,
                    &mut roots,
                    XmlNode::Element {
                        name,
                        attrs,
                        children: Vec::new(),
                    },
                );
            }
            Ok(Event::End(_)) => {
                let Some((name, attrs, children)) = stack.pop() else {
                    return Err("Unexpected closing XML tag".into());
                };
                push_node(
                    &mut stack,
                    &mut roots,
                    XmlNode::Element {
                        name,
                        attrs,
                        children,
                    },
                );
            }
            Ok(Event::Text(e)) => {
                let txt = e
                    .decode()
                    .map_err(|err| format!("XML text decode error: {err}"))?
                    .into_owned();
                let unesc = quick_xml::escape::unescape(&txt)
                    .map(|c| c.into_owned())
                    .unwrap_or(txt);
                push_node(&mut stack, &mut roots, XmlNode::Text(unesc));
            }
            Ok(Event::GeneralRef(e)) => {
                let raw = String::from_utf8_lossy(e.as_ref()).to_string();
                let resolved = match raw.as_str() {
                    "amp" => "&".to_string(),
                    "lt" => "<".to_string(),
                    "gt" => ">".to_string(),
                    "quot" => "\"".to_string(),
                    "apos" => "'".to_string(),
                    other => format!("&{other};"),
                };
                if let Some(XmlNode::Text(prev)) = stack
                    .last_mut()
                    .and_then(|t| t.2.last_mut())
                    .or_else(|| roots.last_mut())
                {
                    prev.push_str(&resolved);
                } else {
                    push_node(&mut stack, &mut roots, XmlNode::Text(resolved));
                }
            }
            Ok(Event::Comment(e)) => {
                let txt = String::from_utf8_lossy(e.as_ref()).to_string();
                push_node(&mut stack, &mut roots, XmlNode::Comment(txt));
            }
            Ok(Event::Decl(e)) => {
                let txt = String::from_utf8_lossy(e.as_ref()).to_string();
                push_node(&mut stack, &mut roots, XmlNode::Decl(txt));
            }
            Ok(Event::CData(e)) => {
                let txt = String::from_utf8_lossy(e.as_ref()).to_string();
                push_node(&mut stack, &mut roots, XmlNode::CData(txt));
            }
            Ok(Event::PI(e)) => {
                let txt = String::from_utf8_lossy(e.as_ref()).to_string();
                push_node(&mut stack, &mut roots, XmlNode::PI(txt));
            }
            Ok(Event::DocType(_)) => {}
            Ok(Event::Eof) => break,
            Err(err) => return Err(format!("XML parse error: {err}")),
        }
    }

    if !stack.is_empty() {
        return Err("Unclosed XML element".into());
    }
    Ok(roots)
}

fn serialize_xml_nodes(nodes: &[XmlNode]) -> String {
    let mut out = String::new();
    for n in nodes {
        write_xml_node(n, &mut out);
    }
    out
}

fn write_xml_node(node: &XmlNode, out: &mut String) {
    match node {
        XmlNode::Decl(s) => {
            out.push_str("<?");
            out.push_str(s);
            out.push_str("?>");
        }
        XmlNode::Comment(s) => {
            out.push_str("<!--");
            out.push_str(s);
            out.push_str("-->");
        }
        XmlNode::Text(s) => out.push_str(&xml_escape_text(s)),
        XmlNode::CData(s) => {
            out.push_str("<![CDATA[");
            out.push_str(s);
            out.push_str("]]>");
        }
        XmlNode::PI(s) => {
            out.push_str("<?");
            out.push_str(s);
            out.push_str("?>");
        }
        XmlNode::Element {
            name,
            attrs,
            children,
        } => {
            out.push('<');
            out.push_str(name);
            for (k, v) in attrs {
                out.push(' ');
                out.push_str(k);
                out.push_str("=\"");
                out.push_str(&xml_escape_attr(v));
                out.push('"');
            }
            if children.is_empty() {
                out.push_str(" />");
            } else {
                out.push('>');
                for c in children {
                    write_xml_node(c, out);
                }
                out.push_str("</");
                out.push_str(name);
                out.push('>');
            }
        }
    }
}

fn validate_xml(src: &str) -> Result<(), String> {
    parse_xml_nodes(src).map(|_| ())
}

fn ensure_root_element(nodes: &mut Vec<XmlNode>) -> &mut Vec<XmlNode> {
    if !nodes
        .iter()
        .any(|n| matches!(n, XmlNode::Element { name, .. } if name == "labwc_config"))
    {
        if !nodes.iter().any(|n| matches!(n, XmlNode::Decl(_))) {
            nodes.insert(0, XmlNode::Decl("xml version=\"1.0\"".into()));
            nodes.insert(1, XmlNode::Text("\n".into()));
        }
        nodes.push(XmlNode::Element {
            name: "labwc_config".into(),
            attrs: Vec::new(),
            children: vec![XmlNode::Text("\n".into())],
        });
        nodes.push(XmlNode::Text("\n".into()));
    }
    for n in nodes.iter_mut() {
        if let XmlNode::Element { name, children, .. } = n
            && name == "labwc_config"
        {
            return children;
        }
    }
    unreachable!()
}

fn find_child<'a>(children: &'a [XmlNode], tag: &str) -> Option<&'a XmlNode> {
    children
        .iter()
        .find(|n| matches!(n, XmlNode::Element { name, .. } if name == tag))
}

fn ensure_child<'a>(children: &'a mut Vec<XmlNode>, tag: &str, indent: &str) -> &'a mut Vec<XmlNode> {
    let idx = children
        .iter()
        .position(|n| matches!(n, XmlNode::Element { name, .. } if name == tag));
    let idx = if let Some(i) = idx {
        i
    } else {
        if !children
            .last()
            .is_some_and(|n| matches!(n, XmlNode::Text(t) if t.ends_with('\n')))
        {
            children.push(XmlNode::Text("\n".into()));
        }
        children.push(XmlNode::Text(indent.to_string()));
        children.push(XmlNode::Element {
            name: tag.to_string(),
            attrs: Vec::new(),
            children: vec![XmlNode::Text(format!("\n{indent}"))],
        });
        children.push(XmlNode::Text("\n".into()));
        children.len() - 2
    };
    match &mut children[idx] {
        XmlNode::Element { children: c, .. } => c,
        _ => unreachable!(),
    }
}

fn element_text(node: &XmlNode) -> String {
    match node {
        XmlNode::Element { children, .. } => {
            let mut s = String::new();
            for c in children {
                if let XmlNode::Text(t) = c {
                    s.push_str(t);
                }
            }
            s.trim().to_string()
        }
        _ => String::new(),
    }
}

fn element_attr<'a>(node: &'a XmlNode, key: &str) -> Option<&'a str> {
    match node {
        XmlNode::Element { attrs, .. } => attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str()),
        _ => None,
    }
}

fn set_child_text(parent: &mut Vec<XmlNode>, tag: &str, value: &str, indent: &str) {
    for n in parent.iter_mut() {
        if let XmlNode::Element { name, children, .. } = n
            && name == tag
        {
            *children = vec![XmlNode::Text(value.to_string())];
            return;
        }
    }
    let elem = XmlNode::Element {
        name: tag.to_string(),
        attrs: Vec::new(),
        children: vec![XmlNode::Text(value.to_string())],
    };
    // Insert cleanly before trailing indentation whitespace if present
    let insert_pos = if matches!(parent.last(), Some(XmlNode::Text(t)) if t.trim().is_empty()) {
        parent.len() - 1
    } else {
        parent.len()
    };
    parent.insert(insert_pos, XmlNode::Text(format!("\n{indent}")));
    parent.insert(insert_pos + 1, elem);
}

fn find_libinput_device<'a>(libinput_children: &'a [XmlNode], category: &str) -> Option<&'a Vec<XmlNode>> {
    for n in libinput_children {
        if let XmlNode::Element {
            name,
            attrs,
            children,
        } = n
            && name == "device"
        {
            let cat = attrs
                .iter()
                .find(|(k, _)| k == "category")
                .map(|(_, v)| v.as_str())
                .unwrap_or("default");
            if cat.eq_ignore_ascii_case(category) {
                return Some(children);
            }
        }
    }
    None
}

fn ensure_libinput_device<'a>(
    libinput_children: &'a mut Vec<XmlNode>,
    category: &str,
) -> &'a mut Vec<XmlNode> {
    let idx = libinput_children.iter().position(|n| {
        if let XmlNode::Element { name, attrs, .. } = n
            && name == "device"
        {
            let cat = attrs
                .iter()
                .find(|(k, _)| k == "category")
                .map(|(_, v)| v.as_str())
                .unwrap_or("default");
            cat.eq_ignore_ascii_case(category)
        } else {
            false
        }
    });
    let idx = if let Some(i) = idx {
        i
    } else {
        let insert_pos = if matches!(
            libinput_children.last(),
            Some(XmlNode::Text(t)) if t.trim().is_empty()
        ) {
            libinput_children.len() - 1
        } else {
            libinput_children.len()
        };
        let attrs = if category == "default" {
            vec![("category".into(), "default".into())]
        } else {
            vec![("category".into(), category.to_string())]
        };
        libinput_children.insert(insert_pos, XmlNode::Text("\n    ".into()));
        libinput_children.insert(
            insert_pos + 1,
            XmlNode::Element {
                name: "device".into(),
                attrs,
                children: vec![XmlNode::Text("\n    ".into())],
            },
        );
        insert_pos + 1
    };
    match &mut libinput_children[idx] {
        XmlNode::Element { children, .. } => children,
        _ => unreachable!(),
    }
}

fn xml_bool(s: &str, default: bool) -> bool {
    match s.trim().to_lowercase().as_str() {
        "yes" | "true" | "1" | "on" => true,
        "no" | "false" | "0" | "off" => false,
        _ => default,
    }
}

fn to_labwc_bool(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// Convert generic/Umbriel keybind combo (`Mod+Shift+Return`) into labwc syntax (`W-S-Return`).
/// Already-labwc combos (`W-S-Return`, `A-Tab`, `XF86AudioMute`) are normalized cleanly.
pub fn normalize_labwc_key(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if s.contains('+') {
        let parts: Vec<&str> = s.split('+').filter(|p| !p.trim().is_empty()).collect();
        if parts.is_empty() {
            return String::new();
        }
        let mut out = Vec::with_capacity(parts.len());
        for (idx, p) in parts.iter().enumerate() {
            let trimmed = p.trim();
            if idx + 1 < parts.len() {
                match trimmed.to_lowercase().as_str() {
                    "mod" | "super" | "meta" | "w" => out.push("W".to_string()),
                    "ctrl" | "control" | "c" => out.push("C".to_string()),
                    "alt" | "a" => out.push("A".to_string()),
                    "shift" | "s" => out.push("S".to_string()),
                    other => out.push(other.to_string()),
                }
            } else {
                // Single letter keys in labwc are lowercase unless Shift modifies case;
                // labwc accepts keysyms like `Return`, `Tab`, `q`, `F1`, `XF86AudioRaiseVolume`.
                let key = if trimmed.len() == 1 && trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
                    trimmed.to_lowercase()
                } else {
                    trimmed.to_string()
                };
                out.push(key);
            }
        }
        return out.join("-");
    }
    s.to_string()
}

fn format_labwc_action(keybind_children: &[XmlNode]) -> String {
    let mut parts = Vec::new();
    for c in keybind_children {
        if let XmlNode::Element {
            name,
            attrs,
            children,
        } = c
            && name == "action"
        {
            let act_name = attrs
                .iter()
                .find(|(k, _)| k == "name")
                .map(|(_, v)| v.as_str())
                .unwrap_or("");
            if act_name.eq_ignore_ascii_case("Execute") {
                let cmd = attrs
                    .iter()
                    .find(|(k, _)| k == "command")
                    .map(|(_, v)| v.clone())
                    .or_else(|| find_child(children, "command").map(element_text))
                    .unwrap_or_default();
                if !cmd.is_empty() {
                    parts.push(format!("Execute {cmd}"));
                } else {
                    parts.push("Execute".into());
                }
            } else if act_name.eq_ignore_ascii_case("GoToDesktop")
                || act_name.eq_ignore_ascii_case("SendToDesktop")
            {
                let to = attrs
                    .iter()
                    .find(|(k, _)| k == "to")
                    .map(|(_, v)| v.clone())
                    .or_else(|| find_child(children, "to").map(element_text))
                    .unwrap_or_default();
                if !to.is_empty() {
                    parts.push(format!("{act_name} {to}"));
                } else {
                    parts.push(act_name.to_string());
                }
            } else if act_name.eq_ignore_ascii_case("MoveToEdge")
                || act_name.eq_ignore_ascii_case("SnapToEdge")
            {
                let dir = attrs
                    .iter()
                    .find(|(k, _)| k == "direction")
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default();
                if !dir.is_empty() {
                    parts.push(format!("{act_name} {dir}"));
                } else {
                    parts.push(act_name.to_string());
                }
            } else if !act_name.is_empty() {
                parts.push(act_name.to_string());
            }
        }
    }
    parts.join("; ")
}

fn build_labwc_action_node(spec: &str) -> XmlNode {
    let trimmed = spec.trim();
    if let Some(cmd) = trimmed
        .strip_prefix("Execute ")
        .or_else(|| trimmed.strip_prefix("execute "))
        .or_else(|| trimmed.strip_prefix("spawn "))
    {
        return XmlNode::Element {
            name: "action".into(),
            attrs: vec![
                ("name".into(), "Execute".into()),
                ("command".into(), cmd.trim().to_string()),
            ],
            children: Vec::new(),
        };
    }
    if let Some(to) = trimmed.strip_prefix("GoToDesktop ") {
        return XmlNode::Element {
            name: "action".into(),
            attrs: vec![
                ("name".into(), "GoToDesktop".into()),
                ("to".into(), to.trim().to_string()),
            ],
            children: Vec::new(),
        };
    }
    if let Some(to) = trimmed.strip_prefix("SendToDesktop ") {
        return XmlNode::Element {
            name: "action".into(),
            attrs: vec![
                ("name".into(), "SendToDesktop".into()),
                ("to".into(), to.trim().to_string()),
            ],
            children: Vec::new(),
        };
    }
    if let Some(dir) = trimmed.strip_prefix("MoveToEdge ") {
        return XmlNode::Element {
            name: "action".into(),
            attrs: vec![
                ("name".into(), "MoveToEdge".into()),
                ("direction".into(), dir.trim().to_string()),
            ],
            children: Vec::new(),
        };
    }
    if let Some(dir) = trimmed.strip_prefix("SnapToEdge ") {
        return XmlNode::Element {
            name: "action".into(),
            attrs: vec![
                ("name".into(), "SnapToEdge".into()),
                ("direction".into(), dir.trim().to_string()),
            ],
            children: Vec::new(),
        };
    }
    // Single-token known labwc action vs shell command
    if !trimmed.contains(' ') {
        XmlNode::Element {
            name: "action".into(),
            attrs: vec![("name".into(), trimmed.to_string())],
            children: Vec::new(),
        }
    } else {
        // Multi-word input not matching a built-in action -> treat as Execute command
        XmlNode::Element {
            name: "action".into(),
            attrs: vec![
                ("name".into(), "Execute".into()),
                ("command".into(), trimmed.to_string()),
            ],
            children: Vec::new(),
        }
    }
}

fn read_env_map(path: &Path) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return map;
    };
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().trim_matches('"').to_string());
        }
    }
    map
}

fn update_env_file_text(orig: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = orig.lines().map(String::from).collect();
    let val_trimmed = value.trim();
    let mut found = false;
    let mut idx = 0;
    while idx < lines.len() {
        let t = lines[idx].trim();
        if !t.starts_with('#')
            && let Some((k, _)) = t.split_once('=')
            && k.trim() == key
        {
            if val_trimmed.is_empty() {
                lines.remove(idx);
                continue;
            } else {
                lines[idx] = format!("{key}={val_trimmed}");
                found = true;
            }
        }
        idx += 1;
    }
    if !found && !val_trimmed.is_empty() {
        lines.push(format!("{key}={val_trimmed}"));
    }
    if lines.is_empty() {
        String::new()
    } else {
        lines.join("\n") + "\n"
    }
}

fn read_autostart_commands(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.trim_end_matches('&').trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn update_autostart_text(orig: &str, commands: &[String]) -> String {
    let comments: Vec<String> = orig
        .lines()
        .filter(|l| l.trim_start().starts_with('#'))
        .map(String::from)
        .collect();
    let mut out = comments;
    if !out.is_empty() && !commands.is_empty() {
        out.push(String::new());
    }
    for cmd in commands {
        let c = cmd.trim();
        if c.is_empty() {
            continue;
        }
        if c.ends_with('&') {
            out.push(c.to_string());
        } else {
            out.push(format!("{c} &"));
        }
    }
    if out.is_empty() {
        String::new()
    } else {
        out.join("\n") + "\n"
    }
}

pub struct LabwcConfigAdapter {
    dir: PathBuf,
    rc_path: PathBuf,
    env_path: PathBuf,
    autostart_path: PathBuf,
}

impl LabwcConfigAdapter {
    pub fn new() -> Self {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("~/.config"))
            .join("labwc");
        Self {
            rc_path: dir.join("rc.xml"),
            env_path: dir.join("environment"),
            autostart_path: dir.join("autostart"),
            dir,
        }
    }

    fn has_labwc_session(&self) -> bool {
        if std::env::var("LABWC_PID")
            .ok()
            .is_some_and(|v| !v.trim().is_empty())
        {
            return true;
        }
        if let Ok(desk) = std::env::var("XDG_CURRENT_DESKTOP")
            && desk.to_lowercase().contains("labwc")
        {
            return true;
        }
        false
    }

    fn read_rc_xml_text(&self) -> String {
        std::fs::read_to_string(&self.rc_path)
            .unwrap_or_else(|_| "<?xml version=\"1.0\"?>\n<labwc_config>\n</labwc_config>\n".into())
    }
}

impl Default for LabwcConfigAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositorConfigAdapter for LabwcConfigAdapter {
    fn id(&self) -> &'static str {
        "labwc"
    }

    fn display_name(&self) -> &'static str {
        "labwc"
    }

    fn config_path(&self) -> Option<PathBuf> {
        Some(self.rc_path.clone())
    }

    fn is_available(&self) -> bool {
        self.has_labwc_session()
    }

    fn read_state(&self) -> Value {
        let raw_xml = self.read_rc_xml_text();
        let nodes = parse_xml_nodes(&raw_xml).unwrap_or_default();
        let root_children: &[XmlNode] = nodes
            .iter()
            .find_map(|n| match n {
                XmlNode::Element { name, children, .. } if name == "labwc_config" => {
                    Some(children.as_slice())
                }
                _ => None,
            })
            .unwrap_or(&[]);

        // Focus
        let focus_children = find_child(root_children, "focus")
            .and_then(|n| match n {
                XmlNode::Element { children, .. } => Some(children.as_slice()),
                _ => None,
            })
            .unwrap_or(&[]);
        let follow_mouse = find_child(focus_children, "followMouse")
            .map(|n| xml_bool(&element_text(n), false))
            .unwrap_or(false);
        let raise_on_focus = find_child(focus_children, "raiseOnFocus")
            .map(|n| xml_bool(&element_text(n), false))
            .unwrap_or(false);

        // Desktops
        let desktops_children = find_child(root_children, "desktops")
            .and_then(|n| match n {
                XmlNode::Element { children, .. } => Some(children.as_slice()),
                _ => None,
            })
            .unwrap_or(&[]);
        let desktop_number = find_child(desktops_children, "number")
            .and_then(|n| element_text(n).parse::<i64>().ok())
            .unwrap_or(4)
            .clamp(1, 12);

        // Keyboard + Keybinds
        let kb_children = find_child(root_children, "keyboard")
            .and_then(|n| match n {
                XmlNode::Element { children, .. } => Some(children.as_slice()),
                _ => None,
            })
            .unwrap_or(&[]);
        let repeat_rate = find_child(kb_children, "repeatRate")
            .and_then(|n| element_text(n).parse::<i64>().ok())
            .unwrap_or(25);
        let repeat_delay = find_child(kb_children, "repeatDelay")
            .and_then(|n| element_text(n).parse::<i64>().ok())
            .unwrap_or(600);
        let mut binds = Vec::new();
        for c in kb_children {
            if let XmlNode::Element {
                name,
                attrs,
                children,
            } = c
                && name == "keybind"
            {
                let key = attrs
                    .iter()
                    .find(|(k, _)| k == "key")
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default();
                if !key.is_empty() {
                    let act = format_labwc_action(children);
                    binds.push(json!({
                        "key": key,
                        "action": act,
                        "repeat": true,
                        "allow_when_locked": false,
                        "allow_when_inhibited": false,
                    }));
                }
            }
        }

        // Libinput (mouse default + touchpad)
        let libinput_children = find_child(root_children, "libinput")
            .and_then(|n| match n {
                XmlNode::Element { children, .. } => Some(children.as_slice()),
                _ => None,
            })
            .unwrap_or(&[]);
        let mouse_dev = find_libinput_device(libinput_children, "default")
            .or_else(|| find_libinput_device(libinput_children, "non-touch"))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let tp_dev = find_libinput_device(libinput_children, "touchpad")
            .or_else(|| find_libinput_device(libinput_children, "touch"))
            .map(Vec::as_slice)
            .unwrap_or(mouse_dev);

        let dev_str = |dev: &[XmlNode], tag: &str, def: &str| -> String {
            find_child(dev, tag)
                .map(element_text)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| def.to_string())
        };
        let dev_bool = |dev: &[XmlNode], tag: &str, def: bool| -> bool {
            find_child(dev, tag)
                .map(|n| xml_bool(&element_text(n), def))
                .unwrap_or(def)
        };
        let dev_f64 = |dev: &[XmlNode], tag: &str, def: f64| -> f64 {
            find_child(dev, tag)
                .and_then(|n| element_text(n).parse::<f64>().ok())
                .unwrap_or(def)
        };

        // Environment & autostart
        let env_map = read_env_map(&self.env_path);
        let xkb_layout = env_map
            .get("XKB_DEFAULT_LAYOUT")
            .cloned()
            .unwrap_or_default();
        let xkb_variant = env_map
            .get("XKB_DEFAULT_VARIANT")
            .cloned()
            .unwrap_or_default();
        let xkb_options = env_map
            .get("XKB_DEFAULT_OPTIONS")
            .cloned()
            .unwrap_or_default();
        let autostart = read_autostart_commands(&self.autostart_path);

        json!({
            "ok": true,
            "capabilities": {
                "subTabs": ["input", "binds", "system"],
                "isUmbriel": false,
                "isLabwc": true,
                "supportsBindFlags": false,
                "supportsXkbEnv": true,
                "supportsDesktopCount": true,
                "supportsTouchpadMiddleEmulation": true,
                "supportsTouchpadLeftHanded": true,
            },
            "general": {
                "desktop_number": desktop_number,
                "autostart": autostart,
            },
            "input": {
                "follows_mouse": if follow_mouse { "yes" } else { "no" },
                "hover_raises": raise_on_focus,
                "repeat_delay": repeat_delay,
                "repeat_rate": repeat_rate,
                "xkb_layout": xkb_layout,
                "xkb_variant": xkb_variant,
                "xkb_options": xkb_options,
                "mouse_accel": dev_str(mouse_dev, "accelProfile", "adaptive"),
                "mouse_sensitivity": dev_f64(mouse_dev, "pointerSpeed", 0.0),
                "mouse_natural_scroll": dev_bool(mouse_dev, "naturalScroll", false),
                "mouse_left_handed": dev_bool(mouse_dev, "leftHanded", false),
                "tp_tap": dev_bool(tp_dev, "tap", true),
                "tp_natural_scroll": dev_bool(tp_dev, "naturalScroll", false),
                "tp_dwt": dev_bool(tp_dev, "disableWhileTyping", true),
                "tp_middle_emulation": dev_bool(tp_dev, "middleEmulation", false),
                "tp_left_handed": dev_bool(tp_dev, "leftHanded", false),
                "tp_accel": dev_str(tp_dev, "accelProfile", "adaptive"),
                "tp_sensitivity": dev_f64(tp_dev, "pointerSpeed", 0.0),
            },
            "keybinds": binds,
            "outputs": [],
            "available_effects": {},
        })
    }

    fn apply_patch(&self, payload: &Value) -> Value {
        if let Err(err) = std::fs::create_dir_all(&self.dir) {
            return json!({ "ok": false, "error": format!("Failed to create {}: {err}", self.dir.display()) });
        }

        let orig_rc = std::fs::read_to_string(&self.rc_path).ok();
        let orig_env = std::fs::read_to_string(&self.env_path).ok();
        let orig_auto = std::fs::read_to_string(&self.autostart_path).ok();

        let base_rc = orig_rc
            .clone()
            .unwrap_or_else(|| "<?xml version=\"1.0\"?>\n<labwc_config>\n</labwc_config>\n".into());
        let mut nodes = match parse_xml_nodes(&base_rc) {
            Ok(n) => n,
            Err(err) => return json!({ "ok": false, "error": format!("Invalid rc.xml: {err}") }),
        };

        let mut env_text = orig_env.clone();
        let mut auto_text = orig_auto.clone();
        let mut rc_dirty = false;

        let action = payload.get("action").and_then(Value::as_str).unwrap_or("batch");
        match action {
            "set_bind" => {
                let old_key = payload.get("old_key").and_then(Value::as_str).unwrap_or("").trim();
                let raw_key = payload.get("key").and_then(Value::as_str).unwrap_or("").trim();
                let act = payload
                    .get("bind_action")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let key = normalize_labwc_key(raw_key);
                if key.is_empty() || act.is_empty() {
                    return json!({ "ok": false, "error": "Key and action are required" });
                }
                let root = ensure_root_element(&mut nodes);
                let kb = ensure_child(root, "keyboard", "  ");

                // Remove old_key if renamed
                if !old_key.is_empty() && old_key != key {
                    kb.retain(|n| {
                        !(matches!(n, XmlNode::Element { name, .. } if name == "keybind")
                            && element_attr(n, "key") == Some(old_key))
                    });
                }

                let action_node = build_labwc_action_node(act);
                let mut updated = false;
                for n in kb.iter_mut() {
                    if let XmlNode::Element {
                        name,
                        attrs,
                        children,
                    } = n
                        && name == "keybind"
                        && attrs.iter().any(|(k, v)| k == "key" && v == &key)
                    {
                        *children = vec![
                            XmlNode::Text("\n      ".into()),
                            action_node.clone(),
                            XmlNode::Text("\n    ".into()),
                        ];
                        updated = true;
                        break;
                    }
                }
                if !updated {
                    let insert_pos = if matches!(kb.last(), Some(XmlNode::Text(t)) if t.trim().is_empty()) {
                        kb.len() - 1
                    } else {
                        kb.len()
                    };
                    kb.insert(insert_pos, XmlNode::Text("\n    ".into()));
                    kb.insert(
                        insert_pos + 1,
                        XmlNode::Element {
                            name: "keybind".into(),
                            attrs: vec![("key".into(), key)],
                            children: vec![
                                XmlNode::Text("\n      ".into()),
                                action_node,
                                XmlNode::Text("\n    ".into()),
                            ],
                        },
                    );
                }
                rc_dirty = true;
            }
            "delete_bind" => {
                let key = payload.get("key").and_then(Value::as_str).unwrap_or("").trim();
                if !key.is_empty() {
                    let root = ensure_root_element(&mut nodes);
                    let kb = ensure_child(root, "keyboard", "  ");
                    kb.retain(|n| {
                        !(matches!(n, XmlNode::Element { name, .. } if name == "keybind")
                            && element_attr(n, "key") == Some(key))
                    });
                    rc_dirty = true;
                }
            }
            _ => {
                let updates: Vec<&Value> =
                    if let Some(arr) = payload.get("updates").and_then(Value::as_array) {
                        arr.iter().collect()
                    } else if payload.get("section").is_some() {
                        vec![payload]
                    } else {
                        Vec::new()
                    };

                for u in updates {
                    let Some(sec) = u.get("section").and_then(Value::as_str) else {
                        continue;
                    };
                    let Some(key) = u.get("key").and_then(Value::as_str) else {
                        continue;
                    };
                    let val = u.get("value");

                    match (sec, key) {
                        ("input.focus", "follows_mouse") => {
                            let b = val
                                .and_then(|v| {
                                    v.as_bool()
                                        .or_else(|| v.as_str().map(|s| xml_bool(s, false)))
                                })
                                .unwrap_or(false);
                            let root = ensure_root_element(&mut nodes);
                            let focus = ensure_child(root, "focus", "  ");
                            set_child_text(focus, "followMouse", to_labwc_bool(b), "    ");
                            rc_dirty = true;
                        }
                        ("input.focus", "hover_raises") => {
                            let b = val.and_then(Value::as_bool).unwrap_or(false);
                            let root = ensure_root_element(&mut nodes);
                            let focus = ensure_child(root, "focus", "  ");
                            set_child_text(focus, "raiseOnFocus", to_labwc_bool(b), "    ");
                            rc_dirty = true;
                        }
                        ("desktops", "number") => {
                            let n = val.and_then(Value::as_i64).unwrap_or(4).clamp(1, 12);
                            let root = ensure_root_element(&mut nodes);
                            let desk = ensure_child(root, "desktops", "  ");
                            set_child_text(desk, "number", &n.to_string(), "    ");
                            rc_dirty = true;
                        }
                        ("input.keyboard", "repeat_delay") => {
                            let n = val.and_then(Value::as_i64).unwrap_or(600).clamp(100, 2000);
                            let root = ensure_root_element(&mut nodes);
                            let kb = ensure_child(root, "keyboard", "  ");
                            set_child_text(kb, "repeatDelay", &n.to_string(), "    ");
                            rc_dirty = true;
                        }
                        ("input.keyboard", "repeat_rate") => {
                            let n = val.and_then(Value::as_i64).unwrap_or(25).clamp(5, 120);
                            let root = ensure_root_element(&mut nodes);
                            let kb = ensure_child(root, "keyboard", "  ");
                            set_child_text(kb, "repeatRate", &n.to_string(), "    ");
                            rc_dirty = true;
                        }
                        ("input.mouse", "accel_profile") => {
                            let s = val.and_then(Value::as_str).unwrap_or("adaptive");
                            let v = if s == "flat" { "flat" } else { "adaptive" };
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "default");
                            set_child_text(dev, "accelProfile", v, "      ");
                            rc_dirty = true;
                        }
                        ("input.mouse", "sensitivity") => {
                            let f = val.and_then(Value::as_f64).unwrap_or(0.0).clamp(-1.0, 1.0);
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "default");
                            set_child_text(dev, "pointerSpeed", &format!("{f:.2}"), "      ");
                            rc_dirty = true;
                        }
                        ("input.mouse", "natural_scroll") => {
                            let b = val.and_then(Value::as_bool).unwrap_or(false);
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "default");
                            set_child_text(dev, "naturalScroll", to_labwc_bool(b), "      ");
                            rc_dirty = true;
                        }
                        ("input.mouse", "left_handed") => {
                            let b = val.and_then(Value::as_bool).unwrap_or(false);
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "default");
                            set_child_text(dev, "leftHanded", to_labwc_bool(b), "      ");
                            rc_dirty = true;
                        }
                        ("input.touchpad", "tap") => {
                            let b = val.and_then(Value::as_bool).unwrap_or(true);
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "touchpad");
                            set_child_text(dev, "tap", to_labwc_bool(b), "      ");
                            rc_dirty = true;
                        }
                        ("input.touchpad", "natural_scroll") => {
                            let b = val.and_then(Value::as_bool).unwrap_or(false);
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "touchpad");
                            set_child_text(dev, "naturalScroll", to_labwc_bool(b), "      ");
                            rc_dirty = true;
                        }
                        ("input.touchpad", "disable_while_typing") => {
                            let b = val.and_then(Value::as_bool).unwrap_or(true);
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "touchpad");
                            set_child_text(dev, "disableWhileTyping", to_labwc_bool(b), "      ");
                            rc_dirty = true;
                        }
                        ("input.touchpad", "middle_emulation") => {
                            let b = val.and_then(Value::as_bool).unwrap_or(false);
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "touchpad");
                            set_child_text(dev, "middleEmulation", to_labwc_bool(b), "      ");
                            rc_dirty = true;
                        }
                        ("input.touchpad", "left_handed") => {
                            let b = val.and_then(Value::as_bool).unwrap_or(false);
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "touchpad");
                            set_child_text(dev, "leftHanded", to_labwc_bool(b), "      ");
                            rc_dirty = true;
                        }
                        ("input.touchpad", "accel_profile") => {
                            let s = val.and_then(Value::as_str).unwrap_or("adaptive");
                            let v = if s == "flat" { "flat" } else { "adaptive" };
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "touchpad");
                            set_child_text(dev, "accelProfile", v, "      ");
                            rc_dirty = true;
                        }
                        ("input.touchpad", "sensitivity") => {
                            let f = val.and_then(Value::as_f64).unwrap_or(0.0).clamp(-1.0, 1.0);
                            let root = ensure_root_element(&mut nodes);
                            let li = ensure_child(root, "libinput", "  ");
                            let dev = ensure_libinput_device(li, "touchpad");
                            set_child_text(dev, "pointerSpeed", &format!("{f:.2}"), "      ");
                            rc_dirty = true;
                        }
                        ("environment", env_key)
                            if matches!(
                                env_key,
                                "XKB_DEFAULT_LAYOUT"
                                    | "XKB_DEFAULT_VARIANT"
                                    | "XKB_DEFAULT_OPTIONS"
                            ) =>
                        {
                            let s = val.and_then(Value::as_str).unwrap_or("");
                            let cur = env_text.clone().unwrap_or_default();
                            env_text = Some(update_env_file_text(&cur, env_key, s));
                        }
                        ("general", "autostart") => {
                            if let Some(arr) = val.and_then(Value::as_array) {
                                let cmds: Vec<String> = arr
                                    .iter()
                                    .filter_map(Value::as_str)
                                    .map(String::from)
                                    .collect();
                                let cur = auto_text.clone().unwrap_or_default();
                                auto_text = Some(update_autostart_text(&cur, &cmds));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        let new_rc = if rc_dirty {
            let s = serialize_xml_nodes(&nodes);
            if let Err(err) = validate_xml(&s) {
                return json!({ "ok": false, "error": format!("Generated invalid XML: {err}") });
            }
            Some(s)
        } else {
            None
        };

        // Write files atomically with full rollback on error or failed `labwc --reconfigure`
        let rollback = || {
            if let Some(ref s) = orig_rc {
                let _ = std::fs::write(&self.rc_path, s);
            } else if new_rc.is_some() {
                let _ = std::fs::remove_file(&self.rc_path);
            }
            if let Some(ref s) = orig_env {
                let _ = std::fs::write(&self.env_path, s);
            } else if env_text.is_some() {
                let _ = std::fs::remove_file(&self.env_path);
            }
            if let Some(ref s) = orig_auto {
                let _ = std::fs::write(&self.autostart_path, s);
            } else if auto_text.is_some() {
                let _ = std::fs::remove_file(&self.autostart_path);
            }
        };

        if let Some(ref s) = new_rc
            && let Err(err) = std::fs::write(&self.rc_path, s)
        {
            rollback();
            return json!({ "ok": false, "error": format!("Failed to write rc.xml: {err}") });
        }
        if let Some(ref s) = env_text
            && env_text != orig_env
            && let Err(err) = std::fs::write(&self.env_path, s)
        {
            rollback();
            return json!({ "ok": false, "error": format!("Failed to write environment: {err}") });
        }
        if let Some(ref s) = auto_text
            && auto_text != orig_auto
            && let Err(err) = std::fs::write(&self.autostart_path, s)
        {
            rollback();
            return json!({ "ok": false, "error": format!("Failed to write autostart: {err}") });
        }

        if new_rc.is_some() || env_text != orig_env {
            if let Ok(out) = Command::new("labwc").arg("--reconfigure").output()
                && !out.status.success()
            {
                rollback();
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let err = if stderr.is_empty() {
                    "labwc --reconfigure failed; changes reverted".to_string()
                } else {
                    format!("labwc --reconfigure failed: {stderr}")
                };
                return json!({ "ok": false, "error": err });
            }
        }

        let mut res = self.read_state();
        if let Some(obj) = res.as_object_mut() {
            obj.insert("saved".into(), json!(true));
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labwc_xml_roundtrip_preserves_unmanaged_sections() {
        let sample = r#"<?xml version="1.0"?>
<labwc_config>
  <!-- keep my comment -->
  <theme><name>Adwaita</name></theme>
  <windowRules>
    <windowRule identifier="foot"><action name="Maximize" /></windowRule>
  </windowRules>
  <keyboard>
    <default />
    <keybind key="W-Return"><action name="Execute" command="foot" /></keybind>
  </keyboard>
</labwc_config>
"#;
        let mut nodes = parse_xml_nodes(sample).expect("parse sample");
        let root = ensure_root_element(&mut nodes);
        let li = ensure_child(root, "libinput", "  ");
        let dev = ensure_libinput_device(li, "default");
        set_child_text(dev, "accelProfile", "flat", "      ");
        set_child_text(dev, "pointerSpeed", "-0.25", "      ");
        let out = serialize_xml_nodes(&nodes);
        validate_xml(&out).expect("serialized XML must be valid");
        assert!(out.contains("<!-- keep my comment -->"));
        assert!(out.contains("<theme><name>Adwaita</name></theme>"));
        assert!(out.contains("<windowRules>"));
        assert!(out.contains("<default />"));
        assert!(out.contains("<accelProfile>flat</accelProfile>"));
        assert!(out.contains("<pointerSpeed>-0.25</pointerSpeed>"));
    }

    #[test]
    fn labwc_key_syntax_mapping() {
        assert_eq!(normalize_labwc_key("Mod+Return"), "W-Return");
        assert_eq!(normalize_labwc_key("Mod+Shift+Q"), "W-S-q");
        assert_eq!(normalize_labwc_key("Ctrl+Alt+Tab"), "C-A-Tab");
        assert_eq!(normalize_labwc_key("W-Return"), "W-Return");
    }

    #[test]
    fn labwc_env_and_autostart_preserve_comments() {
        let env = "# custom\nFOO=bar\nXKB_DEFAULT_LAYOUT=us\n";
        let env2 = update_env_file_text(env, "XKB_DEFAULT_LAYOUT", "latam");
        assert!(env2.contains("# custom"));
        assert!(env2.contains("FOO=bar"));
        assert!(env2.contains("XKB_DEFAULT_LAYOUT=latam"));

        let auto = "# my startup\nwaybar &\n";
        let auto2 = update_autostart_text(auto, &["expd".into(), "nm-applet &".into()]);
        assert!(auto2.contains("# my startup"));
        assert!(auto2.contains("expd &"));
        assert!(auto2.contains("nm-applet &"));
    }
}
