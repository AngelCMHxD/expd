use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

const EMOJI_JSON: &str = include_str!("../../../data/emojis.json");
const MAX_RECENT: usize = 16;
const MAX_RESULTS: usize = 240;

#[derive(Debug, Clone, Deserialize)]
struct RawEmoji {
    ch: String,
    kw: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmojiItem {
    pub ch: String,
    pub kw: String,
    pub cat: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecentEmoji {
    pub ch: String,
    pub kw: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmojiSearchResult {
    pub query: String,
    pub category: String,
    pub recent: Vec<RecentEmoji>,
    pub items: Vec<EmojiItem>,
    pub total: usize,
    pub has_wtype: bool,
    pub skin_tone: String,
}

fn skin_tone_char(tone: &str) -> Option<char> {
    match tone {
        "light" => Some('\u{1F3FB}'),
        "medium-light" => Some('\u{1F3FC}'),
        "medium" => Some('\u{1F3FD}'),
        "medium-dark" => Some('\u{1F3FE}'),
        "dark" => Some('\u{1F3FF}'),
        _ => None,
    }
}

fn normalize_tone_id(tone: &str) -> String {
    match tone.trim() {
        "light" | "medium-light" | "medium" | "medium-dark" | "dark" => tone.trim().to_string(),
        _ => String::new(),
    }
}

fn is_skin_tone_modifier(c: char) -> bool {
    matches!(c as u32, 0x1F3FB..=0x1F3FF)
}

fn is_emoji_modifier_base(cp: u32) -> bool {
    matches!(
        cp,
        0x261D
            | 0x26F9
            | 0x270A..=0x270D
            | 0x1F385
            | 0x1F3C2..=0x1F3C4
            | 0x1F3C7
            | 0x1F3CA..=0x1F3CC
            | 0x1F442..=0x1F443
            | 0x1F446..=0x1F450
            | 0x1F466..=0x1F478
            | 0x1F47C
            | 0x1F481..=0x1F483
            | 0x1F485..=0x1F487
            | 0x1F48F
            | 0x1F491
            | 0x1F4AA
            | 0x1F574..=0x1F575
            | 0x1F57A
            | 0x1F590
            | 0x1F595..=0x1F596
            | 0x1F645..=0x1F647
            | 0x1F64B..=0x1F64F
            | 0x1F6A3
            | 0x1F6B4..=0x1F6B6
            | 0x1F6C0
            | 0x1F6CC
            | 0x1F90C
            | 0x1F90F
            | 0x1F918..=0x1F91F
            | 0x1F926
            | 0x1F930..=0x1F939
            | 0x1F93C..=0x1F93E
            | 0x1F977
            | 0x1F9B5..=0x1F9B6
            | 0x1F9B8..=0x1F9B9
            | 0x1F9BB
            | 0x1F9CD..=0x1F9CF
            | 0x1F9D1..=0x1F9DD
            | 0x1FAC3..=0x1FAC5
            | 0x1FAF0..=0x1FAF8
    )
}

fn apply_skin_tone(ch: &str, tone: &str) -> String {
    let Some(mod_ch) = skin_tone_char(tone) else {
        return ch.to_string();
    };
    if ch.chars().any(is_skin_tone_modifier) {
        return ch.to_string();
    }
    let mut chars = ch.chars();
    let Some(first) = chars.next() else {
        return ch.to_string();
    };
    if !is_emoji_modifier_base(first as u32) {
        return ch.to_string();
    }
    let rest: Vec<char> = chars.collect();
    // Skip multi-person ZWJ sequences (e.g. family/handshake with multiple people) that break with single modifier
    let zwj_count = rest.iter().filter(|&&c| c == '\u{200D}').count();
    if zwj_count > 1 {
        return ch.to_string();
    }
    let mut out = String::with_capacity(ch.len() + 4);
    out.push(first);
    let mut idx = 0;
    // Replace immediate VS16 (U+FE0F) with the skin tone modifier
    if rest.first() == Some(&'\u{FE0F}') {
        idx = 1;
    }
    out.push(mod_ch);
    for &c in &rest[idx..] {
        out.push(c);
    }
    out
}

fn strip_skin_tone(ch: &str) -> String {
    if !ch.chars().any(is_skin_tone_modifier) {
        return ch.to_string();
    }
    // Check if stripping matches a base catalog entry (including VS16 variants like ✌️)
    let stripped: String = ch.chars().filter(|&c| !is_skin_tone_modifier(c)).collect();
    let all = catalog();
    if all.iter().any(|e| e.ch == stripped) {
        return stripped;
    }
    let mut chars = stripped.chars();
    if let Some(first) = chars.next() {
        let mut with_vs16 = String::with_capacity(stripped.len() + 3);
        with_vs16.push(first);
        with_vs16.push('\u{FE0F}');
        for c in chars {
            with_vs16.push(c);
        }
        if all.iter().any(|e| e.ch == with_vs16) {
            return with_vs16;
        }
    }
    stripped
}

fn prefs_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expd")
        .join("emoji-prefs.json")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct EmojiPrefs {
    #[serde(default)]
    skin_tone: String,
}

fn load_prefs() -> EmojiPrefs {
    let Ok(raw) = std::fs::read_to_string(prefs_path()) else {
        return EmojiPrefs::default();
    };
    let mut prefs = serde_json::from_str::<EmojiPrefs>(&raw).unwrap_or_default();
    prefs.skin_tone = normalize_tone_id(&prefs.skin_tone);
    prefs
}

fn save_prefs(prefs: &EmojiPrefs) {
    let p = prefs_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(prefs) {
        let _ = std::fs::write(p, json);
    }
}

pub fn has_wtype() -> bool {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let p = dir.join("wtype");
            if p.is_file() {
                return true;
            }
        }
    }
    false
}

use crate::clipboard::{wl_copy_bytes, wl_copy_clear, ClipboardEntry, ClipboardHandle};
use std::sync::{Condvar, LazyLock};
use std::time::{Duration, Instant};

struct PasteRestoreState {
    generation: u64,
    ready_generation: u64,
    saved: Option<ClipboardEntry>,
    restore_pending: bool,
}

static PASTE_STATE: LazyLock<(Mutex<PasteRestoreState>, Condvar)> = LazyLock::new(|| {
    (
        Mutex::new(PasteRestoreState {
            generation: 0,
            ready_generation: 0,
            saved: None,
            restore_pending: false,
        }),
        Condvar::new(),
    )
});

fn restore_clipboard_entry(entry: Option<ClipboardEntry>) {
    match entry {
        Some(e) if e.is_image => {
            let p = e.image_path.trim_start_matches("file://");
            if let Ok(bytes) = std::fs::read(p) {
                let _ = wl_copy_bytes(&e.mime, &bytes);
            }
        }
        Some(e) => {
            let _ = wl_copy_bytes("text/plain;charset=utf-8", e.text.as_bytes());
        }
        None => {
            let _ = wl_copy_clear();
        }
    }
}

/// Snapshot the user's latest clipboard entry from memory (zero Wayland IPC,
/// never blocks the UI thread) and place the chosen emoji on the clipboard via
/// `wl-copy` on a background thread while suppressing clipboard history updates.
pub fn prepare_paste(ch: &str, clipboard: &Arc<ClipboardHandle>) {
    if ch.is_empty() {
        return;
    }
    let emoji_bytes = ch.as_bytes().to_vec();
    let my_gen = {
        let Ok(mut st) = PASTE_STATE.0.lock() else {
            return;
        };
        st.generation = st.generation.wrapping_add(1);
        if !st.restore_pending {
            st.saved = clipboard.latest_entry();
            st.restore_pending = true;
        }
        st.generation
    };
    clipboard.suppress_watch_for(Duration::from_millis(800));
    std::thread::spawn(move || {
        let _ = wl_copy_bytes("text/plain;charset=utf-8", &emoji_bytes);
        if let Ok(mut st) = PASTE_STATE.0.lock() {
            if st.ready_generation < my_gen {
                st.ready_generation = my_gen;
            }
            PASTE_STATE.1.notify_all();
        }
    });
}

pub fn type_emoji(ch: &str, clipboard: &Arc<ClipboardHandle>) {
    if ch.is_empty() {
        return;
    }
    let my_gen = PASTE_STATE.0.lock().map(|s| s.generation).unwrap_or(0);
    let clip = Arc::clone(clipboard);

    // Wait briefly (if needed) for `wl-copy` to finish taking clipboard ownership
    // before sending Ctrl+V via `wtype`, then restore the user's original clipboard.
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_millis(120);
        if let Ok(mut st) = PASTE_STATE.0.lock() {
            while st.ready_generation < my_gen {
                let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                    break;
                };
                match PASTE_STATE.1.wait_timeout(st, rem) {
                    Ok((guard, res)) => {
                        st = guard;
                        if res.timed_out() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }

        // Paste via Ctrl+V (works reliably across Chromium/Wayland Ozone, Electron,
        // GTK, Qt, and XWayland where synthetic Unicode keysyms from `wtype -- <ch>`
        // are dropped for non-BMP emojis).
        let wtype_child = std::process::Command::new("wtype")
            .args(["-M", "ctrl", "-k", "v", "-m", "ctrl"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok();

        if let Some(mut child) = wtype_child {
            let _ = child.wait();
        }
        std::thread::sleep(Duration::from_millis(220));
        let to_restore = {
            let Ok(mut st) = PASTE_STATE.0.lock() else {
                return;
            };
            if st.generation != my_gen || !st.restore_pending {
                return;
            }
            st.restore_pending = false;
            st.saved.take()
        };
        clip.suppress_watch_for(Duration::from_millis(500));
        restore_clipboard_entry(to_restore);
    });
}

fn extra_aliases(ch: &str) -> &'static str {
    match ch {
        "😭" => "sob cry ",
        "😢" => "cry ",
        "😂" => "joy laugh lol xd ",
        "🤣" => "rofl laugh xd ",
        "😅" => "sweat_smile ",
        "😊" => "blush smile ",
        "😍" => "heart_eyes love ",
        "🥰" => "smiling_face_with_3_hearts love ",
        "😘" => "kissing_heart kiss ",
        "😎" => "sunglasses cool ",
        "🤔" => "thinking think hmm ",
        "🥺" => "pleading ",
        "🤯" => "exploding_head mindblown ",
        "💀" => "skull dead rip ",
        "🔥" => "fire lit ",
        "✨" => "sparkles ",
        "❤️" => "heart love ",
        "💔" => "broken_heart ",
        "👍" => "thumbsup +1 yes ok like ",
        "👎" => "thumbsdown -1 no dislike ",
        "🙏" => "pray please thanks ",
        "👏" => "clap ",
        "🎉" => "tada party ",
        "💯" => "100 ",
        "👀" => "eyes ",
        "✅" => "white_check_mark check done ",
        "❌" => "x cross no ",
        "🚀" => "rocket ",
        "🗿" => "moyai moai ",
        _ => "",
    }
}

/// Standard emoji picker category order rank.
fn category_order(cat: &str) -> u8 {
    match cat {
        "smileys" => 0,
        "people" => 1,
        "nature" => 2,
        "food" => 3,
        "travel" => 4,
        "activities" => 5,
        "objects" => 6,
        "symbols" => 7,
        "flags" => 8,
        _ => 9,
    }
}

fn classify_emoji(ch: &str, kw: &str) -> (&'static str, bool) {
    let first = ch.chars().next().map(|c| c as u32).unwrap_or(0);
    let is_regional = (0x1F1E6..=0x1F1FF).contains(&first) || kw.contains("regional indicator");
    if is_regional || kw.contains("flag") {
        return ("flags", is_regional);
    }
    if (0x1F600..=0x1F64F).contains(&first)
        || (0x1F910..=0x1F92F).contains(&first)
        || (0x1F970..=0x1F97A).contains(&first)
        || matches!(first, 0x1F479..=0x1F480 | 0x1F4A9 | 0x1F9D0 | 0x1FAE0..=0x1FAE8 | 0x2639 | 0x263A | 0x2620)
    {
        return ("smileys", false);
    }
    if (0x1F440..=0x1F478).contains(&first)
        || (0x1F481..=0x1F487).contains(&first)
        || (0x1F574..=0x1F596).contains(&first)
        || (0x1F90C..=0x1F90F).contains(&first)
        || (0x1F918..=0x1F91F).contains(&first)
        || (0x1F930..=0x1F93E).contains(&first)
        || (0x1F9B0..=0x1F9CF).contains(&first)
        || (0x1F9D1..=0x1F9DF).contains(&first)
        || (0x1FAF0..=0x1FAF8).contains(&first)
        || kw.contains("hand")
        || kw.contains("finger")
        || kw.contains("person")
        || kw.contains("woman")
        || kw.contains("man")
        || kw.contains("child")
        || kw.contains("baby")
    {
        return ("people", false);
    }
    if (0x1F300..=0x1F344).contains(&first)
        || (0x1F400..=0x1F43F).contains(&first)
        || (0x1F980..=0x1F9AE).contains(&first)
        || (0x1FAB0..=0x1FABD).contains(&first)
        || kw.contains("flower")
        || kw.contains("tree")
        || kw.contains("leaf")
        || kw.contains("plant")
        || kw.contains("cat")
        || kw.contains("dog")
        || kw.contains("bird")
        || kw.contains("fish")
        || kw.contains("bug")
        || kw.contains("moon")
        || kw.contains("sun")
        || kw.contains("weather")
        || kw.contains("cloud")
        || kw.contains("rain")
        || kw.contains("snow")
        || kw.contains("fire")
    {
        return ("nature", false);
    }
    if (0x1F345..=0x1F37F).contains(&first)
        || (0x1F940..=0x1F96F).contains(&first)
        || (0x1F9C0..=0x1F9CB).contains(&first)
        || (0x1FAD0..=0x1FADA).contains(&first)
        || kw.contains("food")
        || kw.contains("fruit")
        || kw.contains("drink")
        || kw.contains("coffee")
        || kw.contains("tea")
        || kw.contains("beer")
        || kw.contains("wine")
        || kw.contains("pizza")
        || kw.contains("cake")
        || kw.contains("bread")
    {
        return ("food", false);
    }
    if (0x1F380..=0x1F3CA).contains(&first)
        || (0x1F3CF..=0x1F3D3).contains(&first)
        || (0x1F3F8..=0x1F3FF).contains(&first)
        || (0x1F93F..=0x1F94F).contains(&first)
        || kw.contains("sport")
        || kw.contains("ball")
        || kw.contains("game")
        || kw.contains("music")
        || kw.contains("party")
        || kw.contains("trophy")
        || kw.contains("medal")
        || kw.contains("dice")
        || kw.contains("chess")
    {
        return ("activities", false);
    }
    if (0x1F3D4..=0x1F3F7).contains(&first)
        || (0x1F680..=0x1F6F9).contains(&first)
        || kw.contains("car")
        || kw.contains("train")
        || kw.contains("plane")
        || kw.contains("airplane")
        || kw.contains("ship")
        || kw.contains("rocket")
        || kw.contains("house")
        || kw.contains("building")
        || kw.contains("hotel")
        || kw.contains("mountain")
        || kw.contains("beach")
        || kw.contains("world")
        || kw.contains("globe")
        || kw.contains("map")
    {
        return ("travel", false);
    }
    if (0x1F488..=0x1F4FF).contains(&first)
        || (0x1F500..=0x1F53D).contains(&first)
        || (0x1F550..=0x1F567).contains(&first)
        || (0x1F5A4..=0x1F5FF).contains(&first)
        || (0x1F6E0..=0x1F6FF).contains(&first)
        || (0x1F9E0..=0x1F9FF).contains(&first)
        || (0x1FA70..=0x1FAA8).contains(&first)
        || kw.contains("phone")
        || kw.contains("computer")
        || kw.contains("laptop")
        || kw.contains("keyboard")
        || kw.contains("book")
        || kw.contains("pen")
        || kw.contains("lock")
        || kw.contains("key")
        || kw.contains("tool")
        || kw.contains("hammer")
        || kw.contains("light")
        || kw.contains("clock")
        || kw.contains("money")
        || kw.contains("gift")
    {
        return ("objects", false);
    }
    ("symbols", false)
}

fn catalog() -> &'static [EmojiItem] {
    static CAT: OnceLock<Vec<EmojiItem>> = OnceLock::new();
    CAT.get_or_init(|| {
        let raw: Vec<RawEmoji> = serde_json::from_str(EMOJI_JSON).unwrap_or_default();
        let mut tagged: Vec<(u8, bool, usize, EmojiItem)> = raw
            .into_iter()
            .enumerate()
            .map(|(orig_idx, mut e)| {
                let alias = extra_aliases(&e.ch);
                if !alias.is_empty() {
                    e.kw = format!("{alias}{}", e.kw);
                }
                let kw = e.kw.to_lowercase();
                let (cat, is_regional) = classify_emoji(&e.ch, &kw);
                let order = category_order(cat);
                (order, is_regional, orig_idx, EmojiItem { ch: e.ch, kw, cat })
            })
            .collect();

        // Standard picker order: Smileys -> People -> Nature -> Food -> Travel -> Activities -> Objects -> Symbols -> Flags (regional indicators very last).
        tagged.sort_by_key(|(order, is_regional, orig_idx, _)| (*order, *is_regional, *orig_idx));
        tagged.into_iter().map(|(_, _, _, item)| item).collect()
    })
}

fn recent_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("expd")
        .join("recent-emojis.json")
}

fn load_usage() -> HashMap<String, u32> {
    let Ok(raw) = std::fs::read_to_string(recent_path()) else {
        return HashMap::new();
    };
    if let Ok(map) = serde_json::from_str::<HashMap<String, u32>>(&raw) {
        return map;
    }
    // Migrate legacy Vec<String> format if present.
    if let Ok(vec) = serde_json::from_str::<Vec<String>>(&raw) {
        let mut map = HashMap::new();
        let len = vec.len() as u32;
        for (i, ch) in vec.into_iter().enumerate() {
            map.insert(ch, (len - i as u32).max(1));
        }
        return map;
    }
    HashMap::new()
}

fn save_usage(map: &HashMap<String, u32>) {
    let p = recent_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(map) {
        let _ = std::fs::write(p, json);
    }
}

pub struct EmojiHandle {
    usage: Mutex<HashMap<String, u32>>,
    skin_tone: Mutex<String>,
}

impl EmojiHandle {
    pub fn new() -> Arc<Self> {
        let prefs = load_prefs();
        Arc::new(Self {
            usage: Mutex::new(load_usage()),
            skin_tone: Mutex::new(prefs.skin_tone),
        })
    }

    pub fn set_skin_tone(&self, tone: &str) {
        let norm = normalize_tone_id(tone);
        if let Ok(mut g) = self.skin_tone.lock() {
            *g = norm.clone();
        }
        save_prefs(&EmojiPrefs { skin_tone: norm });
    }

    pub fn skin_tone(&self) -> String {
        self.skin_tone
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn record_recent(&self, ch: &str) {
        let s = ch.trim();
        if s.is_empty() {
            return;
        }
        let key = strip_skin_tone(s);
        if let Ok(mut g) = self.usage.lock() {
            *g.entry(key).or_insert(0) += 1;
            save_usage(&g);
        }
    }

    fn recent_sorted(&self, all: &[EmojiItem], tone: &str) -> Vec<RecentEmoji> {
        let usage = self.usage.lock().map(|g| g.clone()).unwrap_or_default();
        if usage.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<RecentEmoji> = usage
            .into_iter()
            .filter(|(_, c)| *c > 0)
            .map(|(ch, count)| {
                let kw = all
                    .iter()
                    .find(|e| e.ch == ch)
                    .map(|e| e.kw.clone())
                    .unwrap_or_default();
                let display_ch = apply_skin_tone(&ch, tone);
                RecentEmoji {
                    ch: display_ch,
                    kw,
                    count,
                }
            })
            .collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.ch.cmp(&b.ch)));
        out.truncate(MAX_RECENT);
        out
    }

    pub fn search(&self, raw_query: &str, raw_category: &str) -> EmojiSearchResult {
        let q = raw_query.trim().to_lowercase();
        let cat = {
            let c = raw_category.trim().to_lowercase();
            if c.is_empty() { "all".to_string() } else { c }
        };
        let all = catalog();
        let tone = self.skin_tone();
        let recent = self.recent_sorted(all, &tone);
        let usage_map = self.usage.lock().map(|g| g.clone()).unwrap_or_default();

        let tokens: Vec<&str> = q.split_whitespace().filter(|t| !t.is_empty()).collect();

        let mut scored: Vec<(usize, u32, usize, &EmojiItem)> = Vec::new();
        for (idx_all, item) in all.iter().enumerate() {
            if cat != "all" && item.cat != cat {
                continue;
            }
            if tokens.is_empty() {
                scored.push((0, 0, idx_all, item));
                continue;
            }
            let mut matched = item.ch == q;
            let mut score = 2usize;
            if matched {
                score = 0;
            } else {
                matched = true;
                for tok in &tokens {
                    if let Some(pos) = item.kw.find(tok) {
                        let boundary_before = pos == 0 || item.kw.as_bytes()[pos - 1] == b' ';
                        let after = pos + tok.len();
                        let boundary_after =
                            after == item.kw.len() || item.kw.as_bytes()[after] == b' ';
                        if boundary_before && boundary_after {
                            score = score.min(0);
                        } else if boundary_before {
                            score = score.min(1);
                        }
                    } else {
                        matched = false;
                        break;
                    }
                }
            }
            if matched {
                let uses = usage_map.get(&item.ch).copied().unwrap_or(0);
                scored.push((score, u32::MAX - uses, idx_all, item));
            }
        }

        if !tokens.is_empty() {
            scored.sort_by_key(|(s, inv_u, idx_all, _)| (*s, *inv_u, *idx_all));
        }

        let total = scored.len();
        let items = scored
            .into_iter()
            .take(MAX_RESULTS)
            .map(|(_, _, _, e)| EmojiItem {
                ch: apply_skin_tone(&e.ch, &tone),
                kw: e.kw.clone(),
                cat: e.cat,
            })
            .collect();

        EmojiSearchResult {
            query: raw_query.trim().to_string(),
            category: cat,
            recent,
            items,
            total,
            has_wtype: has_wtype(),
            skin_tone: tone,
        }
    }
}
