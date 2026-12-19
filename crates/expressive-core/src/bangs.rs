use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};

/// Built-in starter bangs available immediately offline before the 13k+ catalog loads.
pub const STARTER_BANGS: &[(&str, &str, &str)] = &[
    ("yt", "YouTube", "https://www.youtube.com/results?search_query={{{s}}}"),
    ("gh", "GitHub", "https://github.com/search?q={{{s}}}"),
    ("g", "Google", "https://www.google.com/search?q={{{s}}}"),
    ("gi", "Google Images", "https://www.google.com/search?tbm=isch&q={{{s}}}"),
    ("maps", "Google Maps", "https://www.google.com/maps/search/{{{s}}}"),
    ("tr", "Google Translate", "https://translate.google.com/?sl=auto&tl=en&text={{{s}}}"),
    ("w", "Wikipedia", "https://en.wikipedia.org/w/index.php?search={{{s}}}"),
    ("r", "Reddit", "https://www.reddit.com/search/?q={{{s}}}"),
    ("aw", "Arch Wiki", "https://wiki.archlinux.org/index.php?search={{{s}}}"),
    ("aur", "Arch AUR", "https://aur.archlinux.org/packages?K={{{s}}}"),
    ("mdn", "MDN Web Docs", "https://developer.mozilla.org/en-US/search?q={{{s}}}"),
    ("npm", "npm", "https://www.npmjs.com/search?q={{{s}}}"),
    ("pypi", "PyPI", "https://pypi.org/search/?q={{{s}}}"),
    ("crates", "crates.io", "https://crates.io/search?q={{{s}}}"),
    ("so", "Stack Overflow", "https://stackoverflow.com/search?q={{{s}}}"),
    ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q={{{s}}}"),
    ("imdb", "IMDb", "https://www.imdb.com/find/?q={{{s}}}"),
    ("wa", "WolframAlpha", "https://www.wolframalpha.com/input?i={{{s}}}"),
    ("amz", "Amazon", "https://www.amazon.com/s?k={{{s}}}"),
    ("sp", "Spotify", "https://open.spotify.com/search/{{{s}}}"),
    ("tw", "Twitch", "https://www.twitch.tv/search?term={{{s}}}"),
    ("nix", "NixOS Packages", "https://search.nixos.org/packages?query={{{s}}}"),
    ("proton", "ProtonDB", "https://www.protondb.com/search?q={{{s}}}"),
    ("steam", "Steam", "https://store.steampowered.com/search/?term={{{s}}}"),
];

#[derive(Debug, Clone)]
pub struct BangEntry {
    pub trigger: String,
    pub name: String,
    pub url_template: String,
}

#[derive(Debug, Clone)]
pub struct ParsedBang {
    pub trigger: String,
    pub query: String,
    pub entry: Option<BangEntry>,
    pub at_start: bool,
}

pub struct BangCatalog {
    map: RwLock<HashMap<String, (String, String)>>,
}

impl BangCatalog {
    pub fn cache_path() -> PathBuf {
        dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("expressive-shell")
            .join("bangs.json")
    }

    /// Create catalog pre-populated with starter bangs + cached `~/.cache/expressive-shell/bangs.json`
    /// and schedule a non-blocking `reqwest` background refresh if missing or >14 days old.
    pub fn spawn(rt: &tokio::runtime::Handle) -> Arc<Self> {
        let mut initial: HashMap<String, (String, String)> = HashMap::new();
        // Load cached catalog first if present
        let cache = Self::cache_path();
        if let Ok(raw) = std::fs::read_to_string(&cache)
            && let Ok(parsed) = serde_json::from_str::<HashMap<String, Vec<String>>>(&raw)
        {
            for (k, v) in parsed {
                if v.len() >= 2 {
                    initial.insert(k.to_lowercase(), (v[0].clone(), v[1].clone()));
                }
            }
        }
        // Starter bangs always take precedence
        for &(t, name, url) in STARTER_BANGS {
            initial.insert(t.to_string(), (name.to_string(), url.to_string()));
        }

        let catalog = Arc::new(Self {
            map: RwLock::new(initial),
        });

        let needs_fetch = match std::fs::metadata(&cache) {
            Ok(meta) => {
                let fresh = meta
                    .modified()
                    .ok()
                    .and_then(|m| SystemTime::now().duration_since(m).ok())
                    .is_some_and(|age| age < Duration::from_secs(14 * 86_400));
                !(fresh && meta.len() > 10_000)
            }
            Err(_) => true,
        };

        if needs_fetch {
            let cat_c = Arc::clone(&catalog);
            rt.spawn(async move {
                tokio::time::sleep(Duration::from_secs(4)).await;
                if let Err(err) = refresh_bang_cache(&cat_c, &cache).await {
                    tracing::debug!("Bang catalog refresh skipped: {err}");
                }
            });
        }

        catalog
    }

    pub fn lookup(&self, trigger: &str) -> Option<BangEntry> {
        let key = trigger.trim().to_lowercase();
        if key.is_empty() {
            return None;
        }
        let guard = self.map.read().ok()?;
        let (name, url) = guard.get(&key)?;
        Some(BangEntry {
            trigger: key,
            name: name.clone(),
            url_template: url.clone(),
        })
    }

    /// Parse Helium-style leading (`!yt lofi`) or trailing (`lofi !yt`) bangs.
    pub fn parse(&self, raw: &str) -> Option<ParsedBang> {
        let s = raw.trim();
        if s.is_empty() || !s.contains('!') {
            return None;
        }
        if let Some(rest) = s.strip_prefix('!') {
            let mut split = rest.splitn(2, |c: char| c.is_whitespace());
            let trig = split.next().unwrap_or("").trim();
            if !trig.is_empty()
                && trig
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                let query = split.next().unwrap_or("").trim().to_string();
                let trigger = trig.to_lowercase();
                let entry = self.lookup(&trigger);
                return Some(ParsedBang {
                    trigger,
                    query,
                    entry,
                    at_start: true,
                });
            }
        }
        // Trailing bang: `query... !trigger`
        if let Some((left, right)) = s.rsplit_once(|c: char| c.is_whitespace())
            && let Some(trig) = right.strip_prefix('!')
            && !trig.is_empty()
            && trig
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            let trigger = trig.to_lowercase();
            if let Some(entry) = self.lookup(&trigger) {
                return Some(ParsedBang {
                    trigger,
                    query: left.trim().to_string(),
                    entry: Some(entry),
                    at_start: false,
                });
            }
        }
        None
    }

    pub fn suggest(&self, prefix: &str, limit: usize) -> Vec<BangEntry> {
        let p = prefix.trim().to_lowercase();
        let mut out = Vec::with_capacity(limit);
        let mut seen = std::collections::HashSet::new();

        for &(t, name, url) in STARTER_BANGS {
            if out.len() >= limit {
                return out;
            }
            if p.is_empty() || t.starts_with(&p) || name.to_lowercase().contains(&p) {
                seen.insert(t.to_string());
                out.push(BangEntry {
                    trigger: t.to_string(),
                    name: name.to_string(),
                    url_template: url.to_string(),
                });
            }
        }
        if out.len() >= limit {
            return out;
        }
        if let Ok(guard) = self.map.read() {
            let mut matches: Vec<(&String, &(String, String))> = guard
                .iter()
                .filter(|(k, _)| !seen.contains(*k) && (p.is_empty() || k.starts_with(&p)))
                .collect();
            matches.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(b.0)));
            for (k, (name, url)) in matches.into_iter().take(limit - out.len()) {
                out.push(BangEntry {
                    trigger: k.clone(),
                    name: name.clone(),
                    url_template: url.clone(),
                });
            }
        }
        out
    }

    pub fn resolve_url(entry: &BangEntry, query: &str) -> String {
        let q = query.trim();
        if !q.is_empty() {
            return entry.url_template.replace("{{{s}}}", &url_encode(q));
        }
        // Empty query -> site homepage (Helium behavior)
        if let Some(scheme_end) = entry.url_template.find("://") {
            let after_scheme = &entry.url_template[scheme_end + 3..];
            if let Some(slash) = after_scheme.find('/') {
                return entry.url_template[..scheme_end + 3 + slash].to_string();
            }
        }
        entry.url_template.replace("{{{s}}}", "")
    }
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

async fn refresh_bang_cache(catalog: &Arc<BangCatalog>, cache_path: &PathBuf) -> anyhow::Result<()> {
    #[derive(serde::Deserialize)]
    struct DdgBang {
        t: String,
        #[serde(default)]
        s: String,
        u: String,
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("ExpressiveShell/2.0")
        .build()?;
    let data: Vec<DdgBang> = client
        .get("https://duckduckgo.com/bang.js")
        .send()
        .await?
        .json()
        .await?;

    let mut compact: HashMap<String, Vec<String>> = HashMap::with_capacity(data.len());
    for b in data {
        if !b.t.is_empty() && !b.u.is_empty() {
            let name = if b.s.is_empty() { b.t.clone() } else { b.s };
            compact.insert(b.t.to_lowercase(), vec![name, b.u]);
        }
    }
    if let Some(parent) = cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = cache_path.with_extension("json.tmp");
    let serialized = serde_json::to_string(&compact)?;
    std::fs::write(&tmp, serialized)?;
    std::fs::rename(&tmp, cache_path)?;

    if let Ok(mut guard) = catalog.map.write() {
        for (k, v) in compact {
            if v.len() >= 2 {
                guard.insert(k, (v[0].clone(), v[1].clone()));
            }
        }
        for &(t, name, url) in STARTER_BANGS {
            guard.insert(t.to_string(), (name.to_string(), url.to_string()));
        }
    }
    Ok(())
}

// =============================================================================
// Fuzzy Search + Category Helpers (ported cleanly from LauncherHelpers.js)
// =============================================================================

#[derive(Debug, Clone)]
pub struct FuzzyMatch {
    pub score: f64,
    pub indices: Vec<usize>,
}

pub fn fuzzy_score(text: &str, query: &str) -> FuzzyMatch {
    let t_chars: Vec<char> = text.to_lowercase().chars().collect();
    let q_chars: Vec<char> = query.to_lowercase().chars().collect();
    if q_chars.is_empty() || t_chars.is_empty() {
        return FuzzyMatch {
            score: 0.0,
            indices: Vec::new(),
        };
    }

    // Exact prefix match
    if t_chars.starts_with(&q_chars) {
        return FuzzyMatch {
            score: 120.0 + (q_chars.len() as f64 / t_chars.len() as f64) * 30.0,
            indices: (0..q_chars.len()).collect(),
        };
    }

    // Contiguous substring match
    if let Some(pos) = t_chars
        .windows(q_chars.len())
        .position(|w| w == q_chars.as_slice())
    {
        let boundary = if pos == 0 || matches!(t_chars[pos - 1], ' ' | '-' | '_' | '.') {
            25.0
        } else {
            0.0
        };
        return FuzzyMatch {
            score: 85.0 + boundary - (pos as f64) * 0.5,
            indices: (pos..pos + q_chars.len()).collect(),
        };
    }

    // Subsequence fuzzy match
    let mut qi = 0usize;
    let mut score = 0.0;
    let mut last_idx: isize = -2;
    let mut indices = Vec::with_capacity(q_chars.len());
    for (ti, &tc) in t_chars.iter().enumerate() {
        if qi < q_chars.len() && tc == q_chars[qi] {
            indices.push(ti);
            score += 10.0;
            if ti as isize == last_idx + 1 {
                score += 8.0;
            }
            if ti == 0 || matches!(t_chars[ti - 1], ' ' | '-' | '_' | '.') {
                score += 12.0;
            }
            last_idx = ti as isize;
            qi += 1;
        }
    }
    if qi < q_chars.len() {
        return FuzzyMatch {
            score: 0.0,
            indices: Vec::new(),
        };
    }
    FuzzyMatch {
        score: score - ((t_chars.len() - q_chars.len()) as f64) * 0.15,
        indices,
    }
}

pub fn category_for_categories(cats: &[String]) -> &'static str {
    let has = |targets: &[&str]| {
        cats.iter()
            .any(|c| targets.iter().any(|t| c.eq_ignore_ascii_case(t)))
    };
    if has(&[
        "network",
        "webbrowser",
        "email",
        "chat",
        "instantmessaging",
        "p2p",
        "ircclient",
    ]) {
        "Internet"
    } else if has(&[
        "development",
        "ide",
        "building",
        "debugger",
        "revisioncontrol",
        "webdevelopment",
    ]) {
        "Dev"
    } else if has(&[
        "audiovideo",
        "audio",
        "video",
        "music",
        "player",
        "recorder",
        "tv",
    ]) {
        "Media"
    } else if has(&[
        "game",
        "arcade",
        "actiongame",
        "adventuregame",
        "simulation",
        "strategygame",
    ]) {
        "Games"
    } else if has(&[
        "graphics",
        "2dgraphics",
        "3dgraphics",
        "photography",
        "rastergraphics",
        "vectorgraphics",
    ]) {
        "Graphics"
    } else if has(&[
        "office",
        "wordprocessor",
        "spreadsheet",
        "presentation",
        "calendar",
        "finance",
    ]) {
        "Office"
    } else if has(&[
        "system",
        "settings",
        "utility",
        "terminalemulator",
        "filemanager",
        "monitor",
        "packagemanager",
    ]) {
        "System"
    } else {
        "Other"
    }
}

// =============================================================================
// Safe Native Inline Math Evaluator (+, -, *, /, %, ^, (), sqrt, sin, cos, tan, log, abs, pi, e)
// =============================================================================

#[derive(Debug, Clone)]
enum Tok {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    LParen,
    RParen,
    Comma,
}

fn tokenize_math(s: &str) -> Option<Vec<Tok>> {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            let mut dots = 0;
            while i < bytes.len() && ((bytes[i] as char).is_ascii_digit() || bytes[i] == b'.') {
                if bytes[i] == b'.' {
                    dots += 1;
                    if dots > 1 {
                        return None;
                    }
                }
                i += 1;
            }
            let num: f64 = s[start..i].parse().ok()?;
            out.push(Tok::Num(num));
            continue;
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i] as char).is_ascii_alphanumeric() {
                i += 1;
            }
            out.push(Tok::Ident(s[start..i].to_lowercase()));
            continue;
        }
        match c {
            '+' => out.push(Tok::Plus),
            '-' => out.push(Tok::Minus),
            '*' => out.push(Tok::Star),
            '/' => out.push(Tok::Slash),
            '%' => out.push(Tok::Percent),
            '^' => out.push(Tok::Caret),
            '(' => out.push(Tok::LParen),
            ')' => out.push(Tok::RParen),
            ',' => out.push(Tok::Comma),
            _ => return None,
        }
        i += 1;
    }
    Some(out)
}

struct MathParser<'a> {
    toks: &'a [Tok],
    pos: usize,
}

impl<'a> MathParser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn parse_expr(&mut self) -> Option<f64> {
        let mut lhs = self.parse_term()?;
        while let Some(t) = self.peek() {
            match t {
                Tok::Plus => {
                    self.pos += 1;
                    lhs += self.parse_term()?;
                }
                Tok::Minus => {
                    self.pos += 1;
                    lhs -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut lhs = self.parse_power()?;
        while let Some(t) = self.peek() {
            match t {
                Tok::Star => {
                    self.pos += 1;
                    lhs *= self.parse_power()?;
                }
                Tok::Slash => {
                    self.pos += 1;
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return None;
                    }
                    lhs /= rhs;
                }
                Tok::Percent => {
                    self.pos += 1;
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return None;
                    }
                    lhs %= rhs;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Tok::Caret)) {
            self.pos += 1;
            let exp = self.parse_power()?;
            return Some(base.powf(exp));
        }
        Some(base)
    }

    fn parse_unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Tok::Plus) => {
                self.pos += 1;
                self.parse_unary()
            }
            Some(Tok::Minus) => {
                self.pos += 1;
                Some(-self.parse_unary()?)
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<f64> {
        match self.peek()?.clone() {
            Tok::Num(n) => {
                self.pos += 1;
                Some(n)
            }
            Tok::LParen => {
                self.pos += 1;
                let v = self.parse_expr()?;
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    return None;
                }
                self.pos += 1;
                Some(v)
            }
            Tok::Ident(name) => {
                self.pos += 1;
                if name == "pi" {
                    return Some(std::f64::consts::PI);
                }
                if name == "e" {
                    return Some(std::f64::consts::E);
                }
                if !matches!(self.peek(), Some(Tok::LParen)) {
                    return None;
                }
                self.pos += 1;
                let mut args = Vec::new();
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    loop {
                        args.push(self.parse_expr()?);
                        if matches!(self.peek(), Some(Tok::Comma)) {
                            self.pos += 1;
                        } else {
                            break;
                        }
                    }
                }
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    return None;
                }
                self.pos += 1;
                match (name.as_str(), args.as_slice()) {
                    ("sqrt", [a]) => Some(a.sqrt()),
                    ("abs", [a]) => Some(a.abs()),
                    ("round", [a]) => Some(a.round()),
                    ("floor", [a]) => Some(a.floor()),
                    ("ceil", [a]) => Some(a.ceil()),
                    ("sin", [a]) => Some(a.sin()),
                    ("cos", [a]) => Some(a.cos()),
                    ("tan", [a]) => Some(a.tan()),
                    ("log", [a]) => Some(a.ln()),
                    ("log10", [a]) => Some(a.log10()),
                    ("min", [a, b]) => Some(a.min(*b)),
                    ("max", [a, b]) => Some(a.max(*b)),
                    ("pow", [a, b]) => Some(a.powf(*b)),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

pub fn eval_math(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let explicit = trimmed.starts_with('=');
    let s = trimmed.strip_prefix('=').unwrap_or(trimmed).trim();
    if s.is_empty() || !s.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    if !explicit
        && !s
            .chars()
            .any(|c| matches!(c, '+' | '-' | '*' | '/' | '^' | '%' | '(' | ')'))
    {
        return None;
    }
    let toks = tokenize_math(s)?;
    if toks.is_empty() {
        return None;
    }
    let mut parser = MathParser { toks: &toks, pos: 0 };
    let val = parser.parse_expr()?;
    if parser.pos != toks.len() || !val.is_finite() {
        return None;
    }
    if val.fract().abs() < 1e-12 && val.abs() < 1e15 {
        Some(format!("{}", val.round() as i64))
    } else {
        // Trim trailing zeros cleanly
        let s = format!("{val:.10}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        Some(trimmed.to_string())
    }
}
