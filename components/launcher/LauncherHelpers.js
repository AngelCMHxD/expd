.pragma library

// =========================================================================
// Safe Inline Calculator (supports +, -, *, /, %, ^, (), sqrt, sin, cos, tan, log, abs, pi, e)
// =========================================================================
function evalMath(raw) {
    let s = String(raw || "").trim();
    if (s.startsWith("=")) s = s.slice(1).trim();
    if (s.length === 0) return null;
    // Must contain at least one digit and one operator/function/paren (avoid triggering on plain numbers or words)
    if (!/[0-9]/.test(s)) return null;
    if (!raw.trim().startsWith("=") && !/[+\-*/^%()]/.test(s)) return null;

    // Whitelist characters only
    if (!/^[0-9a-zA-Z+\-*/^%().,\s]+$/.test(s)) return null;

    // Replace constants & functions with Math.* equivalents
    const replaced = s
        .replace(/\^/g, "**")
        .replace(/\bpi\b/gi, "Math.PI")
        .replace(/\be\b/g, "Math.E")
        .replace(/\b(sqrt|abs|round|floor|ceil|sin|cos|tan|log|log10|min|max|pow)\b/gi, m => "Math." + m.toLowerCase());

    // Fast-path: exact arbitrary-precision BigInt for pure integer expressions (+, -, *, ^, ())
    if (/^[0-9+\-*^()\s]+$/.test(s)) {
        try {
            const bigExpr = s.replace(/\^/g, "**").replace(/\b(\d+)\b/g, "$1n");
            const bigVal = Function("\"use strict\"; return (" + bigExpr + ");")();
            if (typeof bigVal === "bigint") return bigVal.toString();
        } catch (e) {}
    }

    // Reject any remaining bare identifiers that aren't Math.*
    const stripped = replaced.replace(/Math\.(PI|E|sqrt|abs|round|floor|ceil|sin|cos|tan|log|log10|min|max|pow)/g, "");
    if (/[a-zA-Z_]/.test(stripped)) return null;

    try {
        const val = Function("\"use strict\"; return (" + replaced + ");")();
        if (typeof val !== "number" || !isFinite(val)) return null;
        // Format cleanly without overflowing MAX_SAFE_INTEGER
        if (Number.isInteger(val) && Math.abs(val) <= Number.MAX_SAFE_INTEGER) {
            return String(val);
        }
        return String(Number(val.toPrecision(12)));
    } catch (e) {
        return null;
    }
}

// =========================================================================
// Fuzzy Search + Rich-Text Match Highlighting
// =========================================================================
function escapeHtml(str) {
    return String(str || "")
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;");
}

function fuzzyScore(text, q) {
    const t = String(text || "").toLowerCase();
    if (!q || !t) return { score: 0, indices: [] };
    // Exact prefix match gets highest score
    if (t.startsWith(q)) {
        const idx = [];
        for (let i = 0; i < q.length; i++) idx.push(i);
        return { score: 120 + (q.length / t.length) * 30, indices: idx };
    }
    // Contiguous substring match
    const subPos = t.indexOf(q);
    if (subPos !== -1) {
        const idx = [];
        for (let i = 0; i < q.length; i++) idx.push(subPos + i);
        const wordBoundary = (subPos === 0 || /[\s\-_.]/.test(t[subPos - 1])) ? 25 : 0;
        return { score: 85 + wordBoundary - subPos * 0.5, indices: idx };
    }
    // Subsequence fuzzy match
    let qi = 0;
    let score = 0;
    let lastIdx = -2;
    const indices = [];
    for (let ti = 0; ti < t.length && qi < q.length; ti++) {
        if (t[ti] === q[qi]) {
            indices.push(ti);
            score += 10;
            if (ti === lastIdx + 1) score += 8; // consecutive bonus
            if (ti === 0 || /[\s\-_.]/.test(t[ti - 1])) score += 12; // word start bonus
            lastIdx = ti;
            qi++;
        }
    }
    if (qi < q.length) return { score: 0, indices: [] };
    return { score: score - (t.length - q.length) * 0.15, indices: indices };
}

function highlightMatches(text, indices, hlColor) {
    const s = String(text || "");
    if (!indices || indices.length === 0) return escapeHtml(s);
    const set = new Set(indices);
    let out = "";
    for (let i = 0; i < s.length; i++) {
        const ch = escapeHtml(s[i]);
        if (set.has(i)) out += "<b><font color=\"" + hlColor + "\">" + ch + "</font></b>";
        else out += ch;
    }
    return out;
}

// =========================================================================
// Category Classification
// =========================================================================
function categoryForApp(app) {
    const cats = (app.categories || []).map(c => String(c).toLowerCase());
    const has = list => cats.some(c => list.includes(c));
    if (has(["network", "webbrowser", "email", "chat", "instantmessaging", "p2p", "ircclient"])) return "Internet";
    if (has(["development", "ide", "building", "debugger", "revisioncontrol", "webdevelopment"])) return "Dev";
    if (has(["audiovideo", "audio", "video", "music", "player", "recorder", "tv"])) return "Media";
    if (has(["game", "arcade", "actiongame", "adventuregame", "simulation", "strategygame"])) return "Games";
    if (has(["graphics", "2dgraphics", "3dgraphics", "photography", "rastergraphics", "vectorgraphics"])) return "Graphics";
    if (has(["office", "wordprocessor", "spreadsheet", "presentation", "calendar", "finance"])) return "Office";
    if (has(["system", "settings", "utility", "terminalemulator", "filemanager", "monitor", "packagemanager"])) return "System";
    return "Other";
}
