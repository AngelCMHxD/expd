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
        .join("expressive-shell")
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
}

impl EmojiHandle {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            usage: Mutex::new(load_usage()),
        })
    }

    pub fn record_recent(&self, ch: &str) {
        let s = ch.trim();
        if s.is_empty() {
            return;
        }
        if let Ok(mut g) = self.usage.lock() {
            *g.entry(s.to_string()).or_insert(0) += 1;
            save_usage(&g);
        }
    }

    fn recent_sorted(&self, all: &[EmojiItem]) -> Vec<RecentEmoji> {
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
                RecentEmoji { ch, kw, count }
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
        let recent = self.recent_sorted(all);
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
            .map(|(_, _, _, e)| e.clone())
            .collect();

        EmojiSearchResult {
            query: raw_query.trim().to_string(),
            category: cat,
            recent,
            items,
            total,
        }
    }
}
