.pragma library

function escapeHtml(str) {
    return String(str || "")
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;");
}

function fuzzyScore(text, q) {
    const t = String(text || "").toLowerCase();
    const n = String(q || "").toLowerCase();
    if (!n || !t) return { score: 0, indices: [] };

    // Prefix match
    if (t.startsWith(n)) {
        const idx = [];
        for (let i = 0; i < n.length; i++) idx.push(i);
        return { score: 120 + (n.length / t.length) * 30, indices: idx };
    }

    // Contiguous substring match
    const subPos = t.indexOf(n);
    if (subPos !== -1) {
        const idx = [];
        for (let i = 0; i < n.length; i++) idx.push(subPos + i);
        const wordBoundary = (subPos === 0 || /[\s\-_.]/.test(t[subPos - 1])) ? 25 : 0;
        return { score: 85 + wordBoundary - subPos * 0.5, indices: idx };
    }

    // Subsequence fuzzy match
    let qi = 0;
    let score = 0;
    let lastIdx = -2;
    const indices = [];
    for (let ti = 0; ti < t.length && qi < n.length; ti++) {
        if (t[ti] === n[qi]) {
            indices.push(ti);
            score += 10;
            if (ti === lastIdx + 1) score += 8;
            if (ti === 0 || /[\s\-_.]/.test(t[ti - 1])) score += 12;
            lastIdx = ti;
            qi++;
        }
    }
    if (qi < n.length) return { score: 0, indices: [] };
    return { score: score - (t.length - n.length) * 0.15, indices: indices };
}

function highlightMatches(text, indices, hlColor) {
    const s = String(text || "");
    if (!indices || indices.length === 0) return escapeHtml(s);
    const lookup = {};
    for (let i = 0; i < indices.length; i++) lookup[indices[i]] = true;
    let out = "";
    for (let i = 0; i < s.length; i++) {
        const ch = escapeHtml(s[i]);
        if (lookup[i]) out += "<b><font color=\"" + hlColor + "\">" + ch + "</font></b>";
        else out += ch;
    }
    return out;
}
