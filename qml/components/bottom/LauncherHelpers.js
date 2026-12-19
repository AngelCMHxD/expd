.pragma library

// ── Exact Arbitrary-Precision Integer Arithmetic (QML V4 lacks BigInt) ──
function biStrip(s) {
    s = String(s || "0").replace(/^0+/, "");
    return s.length === 0 ? "0" : s;
}

function biCmpAbs(a, b) {
    a = biStrip(a);
    b = biStrip(b);
    if (a.length !== b.length) return a.length < b.length ? -1 : 1;
    if (a === b) return 0;
    return a < b ? -1 : 1;
}

function biAddAbs(a, b) {
    let i = a.length - 1, j = b.length - 1, carry = 0, out = "";
    while (i >= 0 || j >= 0 || carry > 0) {
        const da = i >= 0 ? a.charCodeAt(i--) - 48 : 0;
        const db = j >= 0 ? b.charCodeAt(j--) - 48 : 0;
        const sum = da + db + carry;
        out = String(sum % 10) + out;
        carry = Math.floor(sum / 10);
    }
    return biStrip(out);
}

function biSubAbs(a, b) {
    // Assumes |a| >= |b|
    let i = a.length - 1, j = b.length - 1, borrow = 0, out = "";
    while (i >= 0) {
        let diff = (a.charCodeAt(i--) - 48) - (j >= 0 ? b.charCodeAt(j--) - 48 : 0) - borrow;
        if (diff < 0) { diff += 10; borrow = 1; } else { borrow = 0; }
        out = String(diff) + out;
    }
    return biStrip(out);
}

function biMulAbs(a, b) {
    a = biStrip(a);
    b = biStrip(b);
    if (a === "0" || b === "0") return "0";
    const res = new Array(a.length + b.length);
    for (let k = 0; k < res.length; k++) res[k] = 0;
    for (let i = a.length - 1; i >= 0; i--) {
        const da = a.charCodeAt(i) - 48;
        for (let j = b.length - 1; j >= 0; j--) {
            const p = da * (b.charCodeAt(j) - 48) + res[i + j + 1];
            res[i + j + 1] = p % 10;
            res[i + j] += Math.floor(p / 10);
        }
    }
    return biStrip(res.join(""));
}

function biNorm(neg, mag) {
    mag = biStrip(mag);
    if (mag === "0") return { neg: false, mag: "0" };
    return { neg: Boolean(neg), mag: mag };
}

function biAdd(x, y) {
    if (x.neg === y.neg) return biNorm(x.neg, biAddAbs(x.mag, y.mag));
    const c = biCmpAbs(x.mag, y.mag);
    if (c === 0) return { neg: false, mag: "0" };
    return c > 0 ? biNorm(x.neg, biSubAbs(x.mag, y.mag)) : biNorm(y.neg, biSubAbs(y.mag, x.mag));
}

function biSub(x, y) {
    return biAdd(x, { neg: !y.neg, mag: y.mag });
}

function biMul(x, y) {
    return biNorm(x.neg !== y.neg, biMulAbs(x.mag, y.mag));
}

function biPow(base, expObj) {
    if (expObj.neg) return null;
    if (expObj.mag.length > 4) return null;
    let e = parseInt(expObj.mag, 10);
    if (!isFinite(e) || e > 256) return null; // avoid huge hangs
    let result = { neg: false, mag: "1" };
    let cur = base;
    while (e > 0) {
        if ((e & 1) === 1) result = biMul(result, cur);
        e = Math.floor(e / 2);
        if (e > 0) cur = biMul(cur, cur);
    }
    return result;
}

function evalBigIntExpr(s) {
    // Recursive descent parser for pure integer +, -, *, ^, ()
    let pos = 0;
    const len = s.length;
    function skipWs() { while (pos < len && s.charCodeAt(pos) <= 32) pos++; }
    function parseExpr() {
        let left = parseTerm();
        if (!left) return null;
        while (true) {
            skipWs();
            if (pos < len && (s[pos] === "+" || s[pos] === "-")) {
                const op = s[pos++];
                const right = parseTerm();
                if (!right) return null;
                left = op === "+" ? biAdd(left, right) : biSub(left, right);
            } else break;
        }
        return left;
    }
    function parseTerm() {
        let left = parsePow();
        if (!left) return null;
        while (true) {
            skipWs();
            if (pos < len && s[pos] === "*") {
                pos++;
                const right = parsePow();
                if (!right) return null;
                left = biMul(left, right);
            } else break;
        }
        return left;
    }
    function parsePow() {
        const base = parseUnary();
        if (!base) return null;
        skipWs();
        if (pos < len && s[pos] === "^") {
            pos++;
            const exp = parsePow();
            if (!exp) return null;
            return biPow(base, exp);
        }
        return base;
    }
    function parseUnary() {
        skipWs();
        if (pos < len && s[pos] === "-") {
            pos++;
            const v = parseUnary();
            return v ? biNorm(!v.neg, v.mag) : null;
        }
        if (pos < len && s[pos] === "+") {
            pos++;
            return parseUnary();
        }
        if (pos < len && s[pos] === "(") {
            pos++;
            const v = parseExpr();
            skipWs();
            if (!v || pos >= len || s[pos] !== ")") return null;
            pos++;
            return v;
        }
        const start = pos;
        while (pos < len && s.charCodeAt(pos) >= 48 && s.charCodeAt(pos) <= 57) pos++;
        if (pos === start) return null;
        return biNorm(false, s.slice(start, pos));
    }
    const out = parseExpr();
    skipWs();
    if (!out || pos !== len) return null;
    return out.neg ? ("-" + out.mag) : out.mag;
}

// Safe Inline Calculator (supports +, -, *, /, %, ^, (), sqrt, sin, cos, tan, log, abs, pi, e)
function evalMath(raw) {
    let s = String(raw || "").trim();
    if (s.startsWith("=")) s = s.slice(1).trim();
    if (s.length === 0) return null;
    if (!/[0-9]/.test(s)) return null;
    if (!String(raw || "").trim().startsWith("=") && !/[+\-*/^%()]/.test(s)) return null;
    if (!/^[0-9a-zA-Z+\-*/^%().,\s]+$/.test(s)) return null;

    // Exact arbitrary-precision fast path for pure integer expressions (+, -, *, ^, ())
    if (/^[0-9+\-*^()\s]+$/.test(s)) {
        const exact = evalBigIntExpr(s);
        if (exact !== null) return exact;
    }

    const replaced = s
        .replace(/\^/g, "**")
        .replace(/\bpi\b/gi, "Math.PI")
        .replace(/\be\b/gi, "Math.E")
        .replace(/\b(sqrt|abs|round|floor|ceil|sin|cos|tan|log|log10|min|max|pow)\b/gi, m => "Math." + m.toLowerCase());

    const stripped = replaced.replace(/Math\.(PI|E|sqrt|abs|round|floor|ceil|sin|cos|tan|log|log10|min|max|pow)/g, "");
    if (/[a-zA-Z_]/.test(stripped)) return null;

    try {
        const val = Function("\"use strict\"; return (" + replaced + ");")();
        if (typeof val !== "number" || !isFinite(val)) return null;
        if (Number.isInteger(val) && Math.abs(val) <= Number.MAX_SAFE_INTEGER) {
            return String(val);
        }
        return String(Number(val.toPrecision(12)));
    } catch (e) {
        return null;
    }
}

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
