import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import ".."
import "../../theme"
import "LauncherHelpers.js" as Helpers

// Adaptive Expressive Hub + Spotlight/Raycast Hybrid App Launcher (with v1 animations).
Item {
    id: launcher

    property bool active: false
    signal requestClose()
    signal requestOpenOverlay(string name)
    signal requestOpenSettings(string tab)
    signal requestCapture(string mode)
    signal requestAppMenu(string appId, bool pinned, var wins, real anchorX)

    property string query: ""
    readonly property bool isFileMode: query.startsWith(" ")
    readonly property string fileQuery: isFileMode ? query.slice(1).trim() : ""
    readonly property string trimmedQuery: query.trim()
    readonly property bool isSearchMode: isFileMode || trimmedQuery.length > 0
    property string activeCategory: "All"
    property bool listViewMode: false
    property bool fileQuickLookOpen: true
    property string fileSortBy: "relevance"
    property bool fileSortDesc: true
    readonly property bool wantsWideLayout: isFileMode && fileQuickLookOpen && searchModel.count > 0

    function dispatchFileSearch(fq) {
        fileSearchDebounce.stop();
        Core.dispatch("files.search", {
            query: fq,
            limit: 60,
            sortBy: launcher.fileSortBy,
            sortDesc: launcher.fileSortDesc
        });
    }

    property string _pendingFileQuery: ""
    Timer {
        id: fileSearchDebounce
        interval: 45
        repeat: false
        onTriggered: {
            if (launcher.isFileMode) {
                Core.dispatch("files.search", {
                    query: launcher._pendingFileQuery,
                    limit: 60,
                    sortBy: launcher.fileSortBy,
                    sortDesc: launcher.fileSortDesc
                });
            }
        }
    }
    property var fileSearchMeta: ({ totalMatches: 0, indexedCount: 0, indexing: false })
    property var quickLookPreview: null
    property string lastPreviewPath: ""
    property int selectedIdx: 0
    property real lastMouseX: -1
    property real lastMouseY: -1
    property var availableCategories: ["All", "Pinned"]

    // Latest Rust bang evaluation payload
    property var evalResult: ({ math: null, bang: null, suggestions: [] })

    readonly property bool hasRustMath: Boolean(
        evalResult && String(evalResult.query || "").trim() === trimmedQuery
        && evalResult.math !== null && evalResult.math !== undefined && String(evalResult.math).length > 0
    )
    readonly property string queryMode: {
        if (isFileMode) return "files";
        if (trimmedQuery.startsWith("!") || (evalResult && evalResult.bang && evalResult.bang.entry)) return "bang";
        if (trimmedQuery.startsWith("=") || hasRustMath) return "calc";
        if (trimmedQuery.startsWith(">")) return "run";
        if (trimmedQuery.startsWith("?")) return "web";
        return "search";
    }

    readonly property var pinnedList: (Core.config && Core.config.pinnedApps)
        ? Core.config.pinnedApps : []
    readonly property var launchCounts: (Core.config && Core.config.launchCounts)
        ? Core.config.launchCounts : ({})
    readonly property bool sortByUsage: Boolean(Core.config && Core.config.sortByUsage)

    readonly property var systemCommands: [
        { id: "cmd:settings", name: "Shell Settings", desc: "Open expd settings window", icon: "󰒓", keywords: "settings config preferences appearance dock" },
        { id: "cmd:screenshot", name: "Screenshot", desc: "Capture region or fullscreen screenshot", icon: "󰄀", keywords: "screenshot capture snip image" },
        { id: "cmd:record", name: "Screen Record", desc: "Record a screen region to MP4", icon: "󰑊", keywords: "record video screen capture wf-recorder" },
        { id: "cmd:colorpicker", name: "Color Picker", desc: "Pick a pixel color hex from screen", icon: "󰈊", keywords: "color picker hex pipette eyedropper" },
        { id: "cmd:wallpapers", name: "Wallpapers", desc: "Browse wallpapers & theme palette", icon: "󰸉", keywords: "wallpaper background theme" },
        { id: "cmd:session", name: "Power & Session", desc: "Lock, suspend, reboot or shut down", icon: "󰐥", keywords: "power session shutdown logout" },
        { id: "cmd:dnd", name: "Toggle Do Not Disturb", desc: "Mute or unmute notification toasts", icon: "󰂛", keywords: "dnd notifications mute quiet" },
        { id: "cmd:dock", name: "Cycle Dock Mode", desc: "Switch between popup, always, and off", icon: "󰕮", keywords: "dock taskbar panel mode" },
        { id: "cmd:qs", name: "Quick Settings", desc: "Open controls, Wi-Fi, Bluetooth & audio", icon: "󰒓", keywords: "settings quick controls wifi bluetooth audio" },
        { id: "cmd:notifications", name: "Notifications", desc: "Open notification center", icon: "󰂚", keywords: "notifications alerts history" },
        { id: "cmd:media", name: "Media Player", desc: "Open media controls & visualizer", icon: "󰝚", keywords: "media music player audio" },
        { id: "cmd:calendar", name: "Calendar", desc: "Open calendar & agenda", icon: "󰃭", keywords: "calendar date agenda schedule" },
        { id: "cmd:lock", name: "Lock Screen", desc: "Lock the current session", icon: "󰌾", keywords: "lock screen session" },
        { id: "cmd:suspend", name: "Suspend / Sleep", desc: "Put the computer to sleep", icon: "󰤄", keywords: "sleep suspend hibernate" },
        { id: "cmd:reboot", name: "Reboot", desc: "Restart the computer", icon: "󰜉", keywords: "reboot restart system" },
        { id: "cmd:poweroff", name: "Power Off", desc: "Shut down the computer", icon: "󰐥", keywords: "shutdown poweroff turn off" },
        { id: "cmd:pkg-install", name: "Install Package", desc: "Install apps from Repos, AUR, or Flatpak", icon: "󰏖", keywords: "install package pacman paru aur flatpak apps store tienda instalar" },
        { id: "cmd:pkg-remove", name: "Remove Package", desc: "Uninstall installed packages and Flatpak apps", icon: "󰆴", keywords: "remove uninstall add or remove programs packages pacman flatpak desinstalar" }
    ]

    ListModel { id: appModel }
    ListModel { id: searchModel }

    function focusSearch() {
        searchInput.forceActiveFocus();
        searchInput.selectAll();
    }

    function isPinned(appId) {
        const list = pinnedList;
        if (!list) return false;
        for (let i = 0; i < list.length; i++) {
            if (String(list[i]) === String(appId)) return true;
        }
        return false;
    }

    function rebuildCategories() {
        const apps = Core.apps || [];
        const seen = {};
        const cats = ["All", "Pinned"];
        for (let i = 0; i < apps.length; i++) {
            const c = apps[i].category;
            if (c && c.length > 0 && c !== "All" && c !== "Pinned" && !seen[c]) {
                seen[c] = true;
                cats.push(c);
            }
        }
        availableCategories = cats;
    }

    function syncAppModel(next) {
        const keep = {};
        for (let i = 0; i < next.length; i++) keep[next[i].appId] = true;
        for (let i = appModel.count - 1; i >= 0; i--) {
            if (!keep[appModel.get(i).appId]) appModel.remove(i);
        }
        for (let target = 0; target < next.length; target++) {
            const r = next[target];
            let cur = -1;
            for (let j = target; j < appModel.count; j++) {
                if (appModel.get(j).appId === r.appId) { cur = j; break; }
            }
            if (cur === -1) {
                appModel.insert(target, r);
            } else {
                if (cur !== target) appModel.move(cur, target, 1);
                const ex = appModel.get(target);
                if (ex.appName !== r.appName) appModel.setProperty(target, "appName", r.appName);
                if (ex.appDesc !== r.appDesc) appModel.setProperty(target, "appDesc", r.appDesc);
                if (ex.appCat !== r.appCat) appModel.setProperty(target, "appCat", r.appCat);
                if (ex.pinned !== r.pinned) appModel.setProperty(target, "pinned", r.pinned);
                if (ex.count !== r.count) appModel.setProperty(target, "count", r.count);
            }
        }
    }

    function rebuildBrowseModel() {
        const apps = Core.apps || [];
        const filtered = [];
        for (let i = 0; i < apps.length; i++) {
            const a = apps[i];
            const id = String(a.id || "");
            if (activeCategory === "Pinned" && !isPinned(id)) continue;
            if (activeCategory !== "All" && activeCategory !== "Pinned" && a.category !== activeCategory) continue;
            filtered.push({
                appId: id,
                appName: String(a.name || id),
                appDesc: String(a.genericName || a.comment || ""),
                appCat: String(a.category || ""),
                pinned: isPinned(id),
                count: Number(launchCounts[id] || 0)
            });
        }
        filtered.sort((a, b) => {
            if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
            if (sortByUsage && a.count !== b.count) return b.count - a.count;
            return a.appName.localeCompare(b.appName);
        });
        syncAppModel(filtered);
        if (selectedIdx >= appModel.count) selectedIdx = Math.max(0, appModel.count - 1);
    }

    function searchRowKey(row, q) {
        const k = String(row.kind || "app");
        // Keep inline calc/shell/web/bang rows anchored as their arguments change
        if (k === "calc") return "calc:__inline__";
        if (k === "shell") return "shell:__cmd__";
        if (k === "url" && row.badge === "WEB") return "web:__query__";
        if (k === "url" && row.badge === "BANG") return "bang:" + String(row.itemId || "__fallback__");
        return k + ":" + String(row.itemId || "");
    }

    function syncSearchModel(next) {
        const keep = {};
        for (let i = 0; i < next.length; i++) keep[next[i].rowKey] = true;
        for (let i = searchModel.count - 1; i >= 0; i--) {
            const row = searchModel.get(i);
            const rk = row.rowKey || (row.kind + ":" + row.itemId);
            if (!keep[rk]) searchModel.remove(i);
        }
        for (let target = 0; target < next.length; target++) {
            const r = next[target];
            let cur = -1;
            for (let j = target; j < searchModel.count; j++) {
                const row = searchModel.get(j);
                const rk = row.rowKey || (row.kind + ":" + row.itemId);
                if (rk === r.rowKey) { cur = j; break; }
            }
            if (cur === -1) {
                searchModel.insert(target, r);
            } else {
                if (cur !== target) searchModel.move(cur, target, 1);
                const ex = searchModel.get(target);
                if (ex.kind !== r.kind) searchModel.setProperty(target, "kind", r.kind);
                if (ex.itemId !== r.itemId) searchModel.setProperty(target, "itemId", r.itemId);
                if (ex.titleHtml !== r.titleHtml) searchModel.setProperty(target, "titleHtml", r.titleHtml);
                if (ex.subtitle !== r.subtitle) searchModel.setProperty(target, "subtitle", r.subtitle);
                if (ex.badge !== r.badge) searchModel.setProperty(target, "badge", r.badge);
                if (ex.iconGlyph !== r.iconGlyph) searchModel.setProperty(target, "iconGlyph", r.iconGlyph);
                if (ex.value !== r.value) searchModel.setProperty(target, "value", r.value);
                if (ex.url !== r.url) searchModel.setProperty(target, "url", r.url);
                if (ex.pinned !== r.pinned) searchModel.setProperty(target, "pinned", r.pinned);
            }
        }
    }

    function normalizeSearchRow(row, q) {
        const out = {
            kind: String(row.kind || "app"),
            itemId: String(row.itemId || ""),
            titleHtml: String(row.titleHtml || ""),
            subtitle: String(row.subtitle || ""),
            badge: String(row.badge || ""),
            iconGlyph: String(row.iconGlyph || ""),
            value: String(row.value || ""),
            url: String(row.url || ""),
            pinned: Boolean(row.pinned),
            rowKey: ""
        };
        out.rowKey = searchRowKey(out, q);
        return out;
    }

    function rebuildSearchModel(rawOverride) {
        const q = String(rawOverride !== undefined ? rawOverride : query).trim();
        if (q.length === 0) {
            searchModel.clear();
            return;
        }

        let ev = (evalResult && String(evalResult.query || "").trim() === q) ? evalResult : null;
        if (!ev && q.startsWith("!") && evalResult && evalResult.bang && evalResult.bang.entry) {
            const firstTok = q.slice(1).split(/\s+/)[0].toLowerCase();
            if (firstTok.length > 0 && firstTok === String(evalResult.bang.trigger || "").toLowerCase()) {
                ev = evalResult;
            }
        }

        const next = [];
        const hlCol = String(Theme.primary);

        // 1. Shell command mode (> cmd)
        if (q.startsWith(">")) {
            const cmd = q.slice(1).trim();
            next.push(normalizeSearchRow({
                kind: "shell",
                itemId: cmd,
                titleHtml: Helpers.escapeHtml(cmd.length > 0 ? ("Run: " + cmd) : "Type a shell command…"),
                subtitle: "Enter to run · Shift+Enter to run in terminal",
                badge: "RUN",
                iconGlyph: "󰆍",
                value: cmd
            }, q));
            syncSearchModel(next);
            selectedIdx = 0;
            return;
        }

        // 2. Web search mode (? query)
        if (q.startsWith("?")) {
            const term = q.slice(1).trim();
            const url = term.length > 0 ? ("https://duckduckgo.com/?q=" + encodeURIComponent(term)) : "";
            next.push(normalizeSearchRow({
                kind: "url",
                itemId: url,
                titleHtml: Helpers.escapeHtml(term.length > 0 ? ("Search web for \"" + term + "\"") : "Type a web search query…"),
                subtitle: "Opens in default browser",
                badge: "WEB",
                iconGlyph: "󰖟",
                value: term,
                url: url
            }, q));
            syncSearchModel(next);
            selectedIdx = 0;
            return;
        }

        // 3. Inline Calculator (evaluated in Rust with exact arbitrary-precision integers)
        const calcVal = (ev && ev.math !== null && ev.math !== undefined && String(ev.math).length > 0)
            ? String(ev.math) : null;
        if (calcVal !== null) {
            next.push(normalizeSearchRow({
                kind: "calc",
                itemId: calcVal,
                titleHtml: Helpers.escapeHtml(calcVal),
                subtitle: "Press Enter to copy result",
                badge: "CALC",
                iconGlyph: "󰃬",
                value: calcVal
            }, q));
        }

        // 4. Bang result & suggestions (from Rust BangCatalog)
        if (ev && ev.bang && ev.bang.entry) {
            const entry = ev.bang.entry;
            const trig = String(ev.bang.trigger || "");
            const bq = String(ev.bang.query || "");
            next.push(normalizeSearchRow({
                kind: "url",
                itemId: trig,
                titleHtml: Helpers.escapeHtml(String(entry.name || ("!" + trig))),
                subtitle: "!" + trig + (bq.length > 0 ? (" · " + bq) : " · Opens in browser"),
                badge: "BANG",
                iconGlyph: "󰖟",
                value: bq,
                url: String(entry.url || "")
            }, q));
        }
        if (ev && ev.suggestions && ev.suggestions.length > 0) {
            const sugs = ev.suggestions;
            for (let i = 0; i < sugs.length; i++) {
                const s = sugs[i];
                const trig = String(s.trigger || "");
                next.push(normalizeSearchRow({
                    kind: "bangSuggest",
                    itemId: trig,
                    titleHtml: Helpers.escapeHtml("!" + trig),
                    subtitle: String(s.name || ""),
                    badge: "BANG",
                    iconGlyph: "󰘖",
                    value: "!" + trig + " "
                }, q));
            }
        }

        // 5. Fallback web search row if user typed a bang that isn't resolved yet
        if (q.startsWith("!") && !(ev && ev.bang && ev.bang.entry) && !(ev && ev.suggestions && ev.suggestions.length > 0)) {
            next.push(normalizeSearchRow({
                kind: "url",
                itemId: "__fallback__",
                titleHtml: Helpers.escapeHtml("Bang search: " + q),
                subtitle: "Press Enter to open via DuckDuckGo",
                badge: "BANG",
                iconGlyph: "󰖟",
                value: q,
                url: "https://duckduckgo.com/?q=" + encodeURIComponent(q)
            }, q));
        }

        // 6. Ranked apps + built-in shell commands (supports 1-letter searches cleanly)
        const ranked = [];
        const apps = Core.apps || [];
        for (let i = 0; i < apps.length; i++) {
            const a = apps[i];
            const id = String(a.id || "");
            const name = String(a.name || id);
            const r1 = Helpers.fuzzyScore(name, q);
            const r2 = Helpers.fuzzyScore(a.genericName || "", q);
            const r3 = Helpers.fuzzyScore(id, q);
            const best = Math.max(r1.score, r2.score * 0.7, r3.score * 0.5);
            if (best > 0) {
                const bonus = (isPinned(id) ? 35 : 0) + Math.min(40, Number(launchCounts[id] || 0) * 3);
                ranked.push({
                    score: best + bonus,
                    kind: "app",
                    itemId: id,
                    titleHtml: Helpers.highlightMatches(name, r1.indices, hlCol),
                    subtitle: String(a.genericName || a.comment || a.category || ""),
                    badge: isPinned(id) ? "PIN" : "APP",
                    iconGlyph: "",
                    value: "",
                    url: "",
                    pinned: isPinned(id)
                });
            }
        }
        for (let i = 0; i < systemCommands.length; i++) {
            const c = systemCommands[i];
            const r1 = Helpers.fuzzyScore(c.name, q);
            const r2 = Helpers.fuzzyScore(c.keywords, q);
            const best = Math.max(r1.score, r2.score * 0.85);
            if (best > 0) {
                ranked.push({
                    score: best + 10,
                    kind: "cmd",
                    itemId: c.id,
                    titleHtml: Helpers.highlightMatches(c.name, r1.indices, hlCol),
                    subtitle: c.desc,
                    badge: "CMD",
                    iconGlyph: c.icon,
                    value: "",
                    url: "",
                    pinned: false
                });
            }
        }
        ranked.sort((a, b) => b.score - a.score);
        const cap = Math.min(ranked.length, 40);
        for (let i = 0; i < cap; i++) {
            next.push(normalizeSearchRow(ranked[i], q));
        }

        // If user typed a query with no calc/bang/web match and no commands match, offer web search at the bottom
        if (!q.startsWith("=") && !q.startsWith("!") && calcVal === null && ranked.length === 0) {
            next.push(normalizeSearchRow({
                kind: "url",
                itemId: "https://duckduckgo.com/?q=" + encodeURIComponent(q),
                titleHtml: Helpers.escapeHtml("Search web for \"" + q + "\""),
                subtitle: "Opens in default browser",
                badge: "WEB",
                iconGlyph: "󰖟",
                value: q,
                url: "https://duckduckgo.com/?q=" + encodeURIComponent(q)
            }, q));
        }

        syncSearchModel(next);
        selectedIdx = 0;
    }

    function executeSystemCommand(cid) {
        if (cid === "cmd:settings") requestOpenSettings("general");
        else if (cid === "cmd:screenshot") requestCapture("screenshot");
        else if (cid === "cmd:record") requestCapture("record");
        else if (cid === "cmd:colorpicker") requestCapture("colorpicker");
        else if (cid === "cmd:wallpapers") requestOpenOverlay("wallpapers");
        else if (cid === "cmd:session") requestOpenOverlay("session");
        else if (cid === "cmd:qs") requestOpenOverlay("qs");
        else if (cid === "cmd:notifications") requestOpenOverlay("notifications");
        else if (cid === "cmd:media") requestOpenOverlay("media");
        else if (cid === "cmd:calendar") requestOpenOverlay("calendar");
        else if (cid === "cmd:dnd") {
            const cur = Boolean(Core.notifications && Core.notifications.dnd);
            Core.dispatch("notifications.setDnd", { dnd: !cur });
            requestClose();
        } else if (cid === "cmd:dock") {
            const cur = (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup";
            const next = cur === "popup" ? "always" : (cur === "always" ? "off" : "popup");
            Core.dispatch("dock.setMode", { mode: next });
            requestClose();
        } else if (cid === "cmd:lock") {
            requestClose();
            Core.dispatch("session.lock", {});
        } else if (cid === "cmd:suspend") {
            requestClose();
            Core.dispatch("session.suspend", {});
        } else if (cid === "cmd:reboot") {
            requestClose();
            Core.dispatch("session.reboot", {});
        } else if (cid === "cmd:poweroff") {
            requestClose();
            Core.dispatch("session.poweroff", {});
        } else if (cid === "cmd:pkg-install") {
            requestClose();
            Core.dispatch("launcher.runTerminal", { cmd: "expd-pkg-install" });
        } else if (cid === "cmd:pkg-remove") {
            requestClose();
            Core.dispatch("launcher.runTerminal", { cmd: "expd-pkg-remove" });
        }
    }

    function executeRow(row, shiftHeld) {
        if (!row) return;
        Core.playSound("tileClick", 0);
        const kind = row.kind || "app";
        if (kind === "app") {
            const id = row.itemId || row.appId;
            requestClose();
            Core.dispatch("launcher.launch", { appId: id });
        } else if (kind === "shell") {
            if (!row.value) return;
            requestClose();
            if (shiftHeld) Core.dispatch("launcher.runTerminal", { cmd: row.value });
            else Core.dispatch("launcher.runShell", { cmd: row.value });
        } else if (kind === "url") {
            if (!row.url) return;
            requestClose();
            Core.dispatch("launcher.openUrl", { url: row.url });
        } else if (kind === "bangSuggest") {
            searchInput.text = row.value;
            searchInput.cursorPosition = searchInput.text.length;
            searchInput.forceActiveFocus();
        } else if (kind === "calc") {
            Core.dispatch("clipboard.copyText", { text: String(row.value) });
            requestClose();
        } else if (kind === "cmd") {
            executeSystemCommand(row.itemId);
        } else if (kind === "file") {
            if (!row.itemId) return;
            requestClose();
            if (shiftHeld) Core.dispatch("files.openFolder", { path: row.itemId });
            else Core.dispatch("files.open", { path: row.itemId });
        }
    }

    function requestSelectedFilePreview() {
        if (!isFileMode || !fileQuickLookOpen || searchModel.count === 0) {
            return;
        }
        const idx = Math.max(0, Math.min(searchModel.count - 1, selectedIdx));
        const row = searchModel.get(idx);
        if (row && row.kind === "file" && row.itemId && row.itemId !== lastPreviewPath) {
            lastPreviewPath = row.itemId;
            Core.dispatch("files.preview", { path: row.itemId });
        }
    }

    onSelectedIdxChanged: {
        if (isFileMode && fileQuickLookOpen) {
            requestSelectedFilePreview();
        }
    }

    function activateSelected(shiftHeld) {
        if (isSearchMode) {
            if (searchModel.count > 0 && selectedIdx >= 0 && selectedIdx < searchModel.count) {
                executeRow(searchModel.get(selectedIdx), shiftHeld);
            }
        } else if (appModel.count > 0 && selectedIdx >= 0 && selectedIdx < appModel.count) {
            executeRow(appModel.get(selectedIdx), shiftHeld);
        }
    }

    function openAppContextMenu(item, appId) {
        const pt = item.mapToItem(null, item.width / 2, 0);
        requestAppMenu(appId, isPinned(appId), [], pt.x);
    }

    function ensureSearchVisible(idx) {
        if (idx < 0 || idx >= searchModel.count) return;
        const firstIsCalc = searchModel.count > 0 && searchModel.get(0).kind === "calc";
        const itemY = idx <= 0 ? 0 : (firstIsCalc ? 62 : 54) + (idx - 1) * 54;
        const itemH = (idx === 0 && firstIsCalc) ? 58 : 50;
        const viewTop = searchList.contentY;
        const viewBot = viewTop + searchList.height;
        let nextY = viewTop;
        if (itemY < viewTop) nextY = itemY;
        else if (itemY + itemH > viewBot) nextY = itemY + itemH - searchList.height;
        if (nextY !== viewTop) {
            searchScrollAnim.stop();
            searchScrollAnim.to = Math.max(0, nextY);
            searchScrollAnim.start();
        }
    }

    onQueryChanged: {
        // Compute fileMode/fq directly from `query` because dependent readonly
        // bindings (`isFileMode`, `fileQuery`) may not have re-evaluated yet
        // synchronously inside `onQueryChanged`.
        const raw = String(query || "");
        const fileMode = raw.startsWith(" ");
        if (fileMode) {
            const fq = raw.slice(1).trim();
            evalResult = { query: "", math: null, bang: null, suggestions: [] };
            if (fq.length === 0) {
                dispatchFileSearch("");
                searchModel.clear();
                quickLookPreview = null;
                lastPreviewPath = "";
                selectedIdx = 0;
            } else {
                _pendingFileQuery = fq;
                fileSearchDebounce.restart();
            }
            return;
        }
        fileSearchDebounce.stop();
        quickLookPreview = null;
        lastPreviewPath = "";
        const q = raw.trim();
        if (q.length > 0 && !q.startsWith(">") && !q.startsWith("?")) {
            Core.dispatch("launcher.evalBangOrMath", { query: q });
        } else {
            evalResult = { query: "", math: null, bang: null, suggestions: [] };
        }
        rebuildSearchModel(q);
    }

    onActiveCategoryChanged: {
        selectedIdx = 0;
        rebuildBrowseModel();
    }

    onActiveChanged: {
        if (active) {
            lastMouseX = -1;
            lastMouseY = -1;
            rebuildCategories();
            rebuildBrowseModel();
            Qt.callLater(focusSearch);
        } else {
            quickLookPane.stopMedia();
        }
    }

    Connections {
        target: Core
        function onAppsChanged() {
            launcher.rebuildCategories();
            launcher.rebuildBrowseModel();
            if (launcher.isSearchMode && !launcher.isFileMode) launcher.rebuildSearchModel();
        }
        function onConfigChanged() {
            launcher.rebuildBrowseModel();
            if (launcher.isSearchMode && !launcher.isFileMode) launcher.rebuildSearchModel();
        }
        function onLauncherEvalReady(ev) {
            if (!ev || launcher.isFileMode) return;
            const eq = String(ev.query || "").trim();
            if (eq === String(launcher.query || "").trim()) {
                launcher.evalResult = ev;
                launcher.rebuildSearchModel(eq);
            }
        }
        function onFileSearchReady(res) {
            if (!res) return;
            const raw = String(launcher.query || "");
            if (!raw.startsWith(" ")) return;
            const curFq = raw.slice(1).trim();
            const rq = String(res.query || "").trim();
            if (rq !== curFq) return;
            launcher.fileSearchMeta = {
                totalMatches: Number(res.totalMatches || 0),
                indexedCount: Number(res.indexedCount || 0),
                indexing: Boolean(res.indexing)
            };
            const list = res.items || [];
            const next = [];
            for (let i = 0; i < list.length; i++) {
                const it = list[i];
                const ext = String(it.ext || "").toUpperCase();
                const metaParts = [String(it.parent || "")];
                const sz = String(it.sizeText || "");
                const mod = String(it.modified || "");
                if (!it.isDir && sz.length > 0) metaParts.push(sz);
                if (mod.length > 0) metaParts.push(mod);
                next.push(launcher.normalizeSearchRow({
                    kind: "file",
                    itemId: String(it.path || ""),
                    titleHtml: Helpers.escapeHtml(String(it.name || "")),
                    subtitle: metaParts.join("  ·  "),
                    badge: it.isDir ? "DIR" : (ext.length > 0 ? ext : "FILE"),
                    iconGlyph: String(it.icon || "󰈔"),
                    value: String(it.kind || "file"),
                    url: String(it.path || ""),
                    pinned: false
                }, rq));
            }
            launcher.syncSearchModel(next);
            launcher.selectedIdx = 0;
            launcher.lastPreviewPath = "";
            if (next.length > 0 && launcher.fileQuickLookOpen) {
                launcher.requestSelectedFilePreview();
            } else {
                launcher.quickLookPreview = null;
            }
        }
        function onFilePreviewReady(prev) {
            if (!prev || !launcher.isFileMode) return;
            if (String(prev.path || "") === launcher.lastPreviewPath) {
                launcher.quickLookPreview = prev;
            }
        }
    }

    Component.onCompleted: {
        rebuildCategories();
        rebuildBrowseModel();
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 18
        spacing: 12

        // ── Search Bar ──
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 46
            radius: 23
            color: Theme.surfaceContainerHigh
            border.width: searchInput.activeFocus ? 1.5 : 1
            border.color: searchInput.activeFocus ? Theme.primary : Theme.outlineVariant

            Behavior on border.color { ColorAnimation { duration: Motion.fast } }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 12
                spacing: 10

                // Mode badge pill (!bang / =calc / >run / ?web)
                Rectangle {
                    visible: launcher.queryMode !== "search"
                    Layout.preferredHeight: 24
                    Layout.preferredWidth: modeTxt.implicitWidth + 14
                    radius: 12
                    color: Theme.primaryContainer

                    Text {
                        id: modeTxt
                        anchors.centerIn: parent
                        text: {
                            if (launcher.queryMode === "files") return "EVERYTHING";
                            if (launcher.queryMode === "bang") return "BANG";
                            if (launcher.queryMode === "calc") return "CALC";
                            if (launcher.queryMode === "run") return "RUN";
                            if (launcher.queryMode === "web") return "WEB";
                            return "";
                        }
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.Bold
                    }
                }

                Text {
                    visible: launcher.queryMode === "search"
                    text: "󰍉"
                    color: searchInput.activeFocus ? Theme.primary : Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }

                TextInput {
                    id: searchInput
                    Layout.fillWidth: true
                    color: Theme.fgSurface
                    selectionColor: Theme.primaryContainer
                    selectedTextColor: Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 14
                    verticalAlignment: TextInput.AlignVCenter
                    clip: true
                    onTextChanged: launcher.query = text

                    Text {
                        anchors.fill: parent
                        verticalAlignment: Text.AlignVCenter
                        visible: searchInput.text.length === 0
                        text: "Search apps, Space for Everything, !bangs, =math, >cmd…"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                    }

                    Keys.onEscapePressed: {
                        if (launcher.query.length > 0) {
                            searchInput.text = "";
                        } else {
                            launcher.requestClose();
                        }
                    }
                    Keys.onReturnPressed: event => launcher.activateSelected((event.modifiers & Qt.ShiftModifier) !== 0)
                    Keys.onEnterPressed: event => launcher.activateSelected((event.modifiers & Qt.ShiftModifier) !== 0)
                    Keys.onTabPressed: event => {
                        event.accepted = true;
                        if (launcher.isFileMode) {
                            launcher.fileQuickLookOpen = !launcher.fileQuickLookOpen;
                            if (launcher.fileQuickLookOpen) {
                                launcher.lastPreviewPath = "";
                                launcher.requestSelectedFilePreview();
                            } else {
                                quickLookPane.stopMedia();
                            }
                        } else if (!launcher.isSearchMode) {
                            launcher.listViewMode = !launcher.listViewMode;
                        }
                    }
                    Keys.onPressed: event => {
                        if (launcher.isFileMode && event.key === Qt.Key_Space && (event.modifiers & Qt.ControlModifier)) {
                            event.accepted = true;
                            if (!launcher.fileQuickLookOpen) {
                                launcher.fileQuickLookOpen = true;
                                launcher.lastPreviewPath = "";
                                launcher.requestSelectedFilePreview();
                            } else {
                                quickLookPane.togglePlay();
                            }
                        }
                    }
                    Keys.onDownPressed: {
                        if (launcher.isSearchMode) {
                            const max = searchModel.count - 1;
                            if (max >= 0) {
                                launcher.selectedIdx = Math.min(max, launcher.selectedIdx + 1);
                                launcher.ensureSearchVisible(launcher.selectedIdx);
                            }
                        } else if (launcher.listViewMode) {
                            const max = appModel.count - 1;
                            if (max >= 0) {
                                launcher.selectedIdx = Math.min(max, launcher.selectedIdx + 1);
                                browseList.positionViewAtIndex(launcher.selectedIdx, ListView.Contain);
                            }
                        } else if (appModel.count > 0) {
                            const cols = Math.max(1, Math.floor(browseGrid.width / browseGrid.cellWidth));
                            launcher.selectedIdx = Math.min(appModel.count - 1, launcher.selectedIdx + cols);
                            browseGrid.positionViewAtIndex(launcher.selectedIdx, GridView.Contain);
                        }
                    }
                    Keys.onUpPressed: {
                        if (launcher.isSearchMode) {
                            launcher.selectedIdx = Math.max(0, launcher.selectedIdx - 1);
                            launcher.ensureSearchVisible(launcher.selectedIdx);
                        } else if (launcher.listViewMode) {
                            launcher.selectedIdx = Math.max(0, launcher.selectedIdx - 1);
                            browseList.positionViewAtIndex(launcher.selectedIdx, ListView.Contain);
                        } else {
                            const cols = Math.max(1, Math.floor(browseGrid.width / browseGrid.cellWidth));
                            launcher.selectedIdx = Math.max(0, launcher.selectedIdx - cols);
                            browseGrid.positionViewAtIndex(launcher.selectedIdx, GridView.Contain);
                        }
                    }
                    Keys.onLeftPressed: event => {
                        if (!launcher.isSearchMode && !launcher.listViewMode && searchInput.text.length === 0) {
                            launcher.selectedIdx = Math.max(0, launcher.selectedIdx - 1);
                            browseGrid.positionViewAtIndex(launcher.selectedIdx, GridView.Contain);
                            event.accepted = true;
                        } else {
                            // QML pre-accepts Keys.onLeftPressed before running it;
                            // explicitly release so TextInput moves the caret.
                            event.accepted = false;
                        }
                    }
                    Keys.onRightPressed: event => {
                        if (!launcher.isSearchMode && !launcher.listViewMode && searchInput.text.length === 0) {
                            if (appModel.count > 0) {
                                launcher.selectedIdx = Math.min(appModel.count - 1, launcher.selectedIdx + 1);
                                browseGrid.positionViewAtIndex(launcher.selectedIdx, GridView.Contain);
                            }
                            event.accepted = true;
                        } else {
                            event.accepted = false;
                        }
                    }
                }

                // Clear button
                Rectangle {
                    visible: searchInput.text.length > 0
                    Layout.preferredWidth: 26
                    Layout.preferredHeight: 26
                    radius: 13
                    color: clrM.containsMouse ? Theme.surfaceContainerHighest : "transparent"

                    VectorIcon {
                        anchors.centerIn: parent
                        name: "close"
                        iconSize: 13
                        color: Theme.fgSurfaceVariant
                    }

                    MouseArea {
                        id: clrM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            searchInput.text = "";
                            searchInput.forceActiveFocus();
                        }
                    }
                }
            }
        }

        // ── Search Everything Sort Bar ──
        RowLayout {
            visible: launcher.isFileMode
            Layout.fillWidth: true
            spacing: 6

            Text {
                text: "Sort:"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }

            Repeater {
                model: [
                    { id: "relevance", label: "Relevance" },
                    { id: "modified", label: "Date modified" },
                    { id: "size", label: "Size" },
                    { id: "name", label: "Name" }
                ]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: launcher.fileSortBy === modelData.id
                    Layout.preferredHeight: 24
                    Layout.preferredWidth: sortLbl.implicitWidth + 16
                    radius: 12
                    color: sel
                        ? Theme.primaryContainer
                        : (sortM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    Text {
                        id: sortLbl
                        anchors.centerIn: parent
                        text: modelData.label
                        color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: sel ? Font.DemiBold : Font.Medium
                    }
                    MouseArea {
                        id: sortM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (launcher.fileSortBy === modelData.id) {
                                launcher.fileSortDesc = !launcher.fileSortDesc;
                            } else {
                                launcher.fileSortBy = modelData.id;
                                launcher.fileSortDesc = (modelData.id !== "name");
                            }
                            launcher.dispatchFileSearch(launcher.fileQuery);
                        }
                    }
                }
            }

            Rectangle {
                Layout.preferredHeight: 24
                Layout.preferredWidth: 28
                radius: 12
                color: dirM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text {
                    anchors.centerIn: parent
                    text: launcher.fileSortDesc ? "↓" : "↑"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Bold
                }
                MouseArea {
                    id: dirM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        launcher.fileSortDesc = !launcher.fileSortDesc;
                        launcher.dispatchFileSearch(launcher.fileQuery);
                    }
                }
            }

            Item { Layout.fillWidth: true }

            Text {
                visible: launcher.fileQuery.length > 0 && launcher.fileSearchMeta.totalMatches > 0
                text: launcher.fileSearchMeta.totalMatches.toLocaleString() + " matches"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 10
            }
        }

        // ── Animated Category Filter Pills (collapses smoothly when searching) ──
        Flickable {
            id: catBar
            readonly property bool shown: !launcher.isSearchMode
            opacity: shown ? 1.0 : 0.0
            enabled: shown
            Layout.fillWidth: true
            Layout.preferredHeight: shown ? 30 : 0
            Layout.bottomMargin: shown ? 0 : -12
            contentWidth: catRow.implicitWidth
            contentHeight: 30
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            Behavior on Layout.preferredHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            Behavior on Layout.bottomMargin { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

            Row {
                id: catRow
                spacing: 6
                height: 30

                Repeater {
                    model: launcher.availableCategories
                    delegate: Rectangle {
                        id: catChip
                        required property string modelData
                        readonly property bool sel: launcher.activeCategory === modelData
                        height: 28
                        width: catLbl.implicitWidth + 22
                        radius: 14
                        anchors.verticalCenter: parent.verticalCenter
                        color: sel
                            ? Theme.primaryContainer
                            : (catM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        border.width: sel ? 1 : 0
                        border.color: Theme.alpha(Theme.primary, 0.4)
                        scale: catM.pressed ? 0.94 : 1.0

                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Text {
                            id: catLbl
                            anchors.centerIn: parent
                            text: catChip.modelData
                            color: catChip.sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: catChip.sel ? Font.DemiBold : Font.Medium
                        }

                        MouseArea {
                            id: catM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("tileClick", 0);
                                launcher.activeCategory = catChip.modelData;
                                searchInput.forceActiveFocus();
                            }
                        }
                    }
                }
            }
        }

        // ── Main Content Area (3 dedicated animated views) ──
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            // 1. Browse Grid (with standalone gliding selection highlight, hover spring, marquee)
            GridView {
                id: browseGrid
                readonly property bool shown: !launcher.isSearchMode && !launcher.listViewMode
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                anchors.fill: parent
                anchors.rightMargin: 6
                clip: true
                cellWidth: Math.floor(width / 6)
                cellHeight: 88
                model: appModel
                boundsBehavior: Flickable.StopAtBounds

                Behavior on opacity { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }

                add: Transition {
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: 130; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "scale"; from: 0.72; to: 1.0; duration: 180; easing.type: Easing.OutBack; easing.overshoot: 1.25 }
                    }
                }
                remove: Transition {
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; to: 0.0; duration: 90; easing.type: Easing.InCubic }
                        NumberAnimation { property: "scale"; to: 0.72; duration: 90; easing.type: Easing.InCubic }
                    }
                }
                move: Transition {
                    ParallelAnimation {
                        NumberAnimation { properties: "x,y"; duration: 160; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "opacity"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "scale"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
                    }
                }
                displaced: Transition {
                    ParallelAnimation {
                        NumberAnimation { properties: "x,y"; duration: 160; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "opacity"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "scale"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
                    }
                }

                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AsNeeded
                    width: 5
                    contentItem: Rectangle { implicitWidth: 5; radius: 3; color: Theme.primary; opacity: 0.75 }
                    background: Item {}
                }

                // Standalone gliding selection highlight
                Rectangle {
                    id: gridHighlight
                    z: -1
                    readonly property bool active: browseGrid.shown && appModel.count > 0 && launcher.selectedIdx >= 0 && launcher.selectedIdx < appModel.count
                    visible: opacity > 0.01
                    opacity: active ? 1.0 : 0.0
                    property real animX: (launcher.selectedIdx % 6) * browseGrid.cellWidth + 4
                    property real animY: Math.floor(launcher.selectedIdx / 6) * browseGrid.cellHeight + 4
                    Behavior on animX { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                    Behavior on animY { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                    Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }

                    x: animX
                    y: animY - browseGrid.contentY
                    width: Math.max(0, browseGrid.cellWidth - 8)
                    height: browseGrid.cellHeight - 8
                    radius: Theme.radiusMedium
                    color: Theme.alpha(Theme.primaryContainer, 0.85)
                }

                delegate: Item {
                    id: appCell
                    required property string appId
                    required property string appName
                    required property bool pinned
                    required property int index
                    readonly property bool isSelected: index === launcher.selectedIdx

                    width: browseGrid.cellWidth
                    height: browseGrid.cellHeight

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 4
                        radius: Theme.radiusMedium
                        color: (!appCell.isSelected && cellMouse.containsMouse)
                            ? Theme.alpha(Theme.surfaceContainerHigh, 0.8)
                            : Theme.alpha(Theme.surfaceContainerHigh, 0.0)
                        scale: cellMouse.pressed ? 0.92 : (cellMouse.containsMouse ? 1.05 : 1.0)
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Rectangle {
                            visible: appCell.pinned
                            anchors.top: parent.top
                            anchors.right: parent.right
                            anchors.margins: 6
                            width: 5
                            height: 5
                            radius: 2.5
                            color: appCell.isSelected ? Theme.fgPrimaryContainer : Theme.primary
                        }

                        Column {
                            anchors.centerIn: parent
                            width: parent.width - 8
                            spacing: 6

                            AppIcon {
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: 42
                                height: 42
                                appId: appCell.appId
                                fallbackName: appCell.appName
                                selected: appCell.isSelected
                                badgeRadius: 12
                                fontPixelSize: 19
                            }

                            Item {
                                id: labelClip
                                width: parent.width
                                height: nameText.implicitHeight
                                clip: true

                                readonly property bool isTruncated: nameText.implicitWidth > width + 1
                                readonly property real overflow: isTruncated ? (Math.max(nameText.implicitWidth, nameText.paintedWidth) - width + 6) : 0
                                readonly property bool shouldMarquee: isTruncated && (appCell.isSelected || cellMouse.containsMouse)

                                onShouldMarqueeChanged: {
                                    if (!shouldMarquee) {
                                        marqueeAnim.stop();
                                        nameText.x = 0;
                                    }
                                }

                                Text {
                                    id: nameText
                                    x: 0
                                    width: labelClip.shouldMarquee ? implicitWidth : labelClip.width
                                    horizontalAlignment: labelClip.shouldMarquee ? Text.AlignLeft : Text.AlignHCenter
                                    elide: labelClip.shouldMarquee ? Text.ElideNone : Text.ElideRight
                                    text: appCell.appName
                                    color: appCell.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    font.weight: appCell.isSelected ? Font.DemiBold : Font.Normal
                                }

                                SequentialAnimation {
                                    id: marqueeAnim
                                    running: labelClip.shouldMarquee
                                    loops: Animation.Infinite
                                    PauseAnimation { duration: 350 }
                                    NumberAnimation { target: nameText; property: "x"; to: -labelClip.overflow; duration: Math.max(800, labelClip.overflow * 28); easing.type: Easing.InOutSine }
                                    PauseAnimation { duration: 700 }
                                    NumberAnimation { target: nameText; property: "x"; to: 0; duration: Math.max(600, labelClip.overflow * 20); easing.type: Easing.InOutSine }
                                    PauseAnimation { duration: 400 }
                                }
                            }
                        }
                    }

                    MouseArea {
                        id: cellMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        acceptedButtons: Qt.LeftButton | Qt.RightButton

                        onEntered: Core.playSound("hover", 0)
                        onPositionChanged: mouse => {
                            const pt = mapToItem(null, mouse.x, mouse.y);
                            if (launcher.lastMouseX < 0) { launcher.lastMouseX = pt.x; launcher.lastMouseY = pt.y; return; }
                            if (Math.abs(pt.x - launcher.lastMouseX) > 1.5 || Math.abs(pt.y - launcher.lastMouseY) > 1.5) {
                                launcher.lastMouseX = pt.x;
                                launcher.lastMouseY = pt.y;
                                launcher.selectedIdx = appCell.index;
                            }
                        }
                        onClicked: mouse => {
                            if (mouse.button === Qt.RightButton) {
                                launcher.openAppContextMenu(appCell, appCell.appId);
                            } else {
                                launcher.executeRow({ kind: "app", itemId: appCell.appId }, false);
                            }
                        }
                    }
                }
            }

            // 2. Browse List (dedicated ListView)
            ListView {
                id: browseList
                readonly property bool shown: !launcher.isSearchMode && launcher.listViewMode
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                anchors.fill: parent
                anchors.rightMargin: 6
                clip: true
                spacing: 4
                model: appModel
                boundsBehavior: Flickable.StopAtBounds

                Behavior on opacity { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }

                displaced: Transition {
                    NumberAnimation { properties: "x,y"; duration: 140; easing.type: Easing.OutCubic }
                }

                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AsNeeded
                    width: 5
                    contentItem: Rectangle { implicitWidth: 5; radius: 3; color: Theme.primary; opacity: 0.75 }
                    background: Item {}
                }

                delegate: Rectangle {
                    id: bRow
                    required property string appId
                    required property string appName
                    required property string appDesc
                    required property string appCat
                    required property int index
                    readonly property bool isSelected: index === launcher.selectedIdx

                    width: browseList.width - 8
                    height: 48
                    radius: Theme.radiusMedium
                    color: isSelected
                        ? Theme.alpha(Theme.primaryContainer, 0.85)
                        : (bRowM.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.8) : Theme.alpha(Theme.surfaceContainerHigh, 0.0))
                    scale: bRowM.pressed ? 0.97 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 12

                        AppIcon {
                            Layout.preferredWidth: 30
                            Layout.preferredHeight: 30
                            appId: bRow.appId
                            fallbackName: bRow.appName
                            selected: bRow.isSelected
                            badgeRadius: 9
                            fontPixelSize: 14
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: bRow.appName
                                color: bRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 13
                                font.weight: Font.DemiBold
                            }
                            Text {
                                Layout.fillWidth: true
                                visible: bRow.appDesc.length > 0
                                elide: Text.ElideRight
                                text: bRow.appDesc
                                color: bRow.isSelected ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                            }
                        }

                        Rectangle {
                            visible: bRow.appCat.length > 0
                            Layout.preferredHeight: 20
                            Layout.preferredWidth: bCatTxt.implicitWidth + 12
                            radius: 10
                            color: Theme.alpha(Theme.surfaceContainerHighest, 0.8)
                            Text {
                                id: bCatTxt
                                anchors.centerIn: parent
                                text: bRow.appCat
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                        }
                    }

                    MouseArea {
                        id: bRowM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        acceptedButtons: Qt.LeftButton | Qt.RightButton

                        onEntered: Core.playSound("hover", 0)
                        onPositionChanged: mouse => {
                            const pt = mapToItem(null, mouse.x, mouse.y);
                            if (launcher.lastMouseX < 0) { launcher.lastMouseX = pt.x; launcher.lastMouseY = pt.y; return; }
                            if (Math.abs(pt.x - launcher.lastMouseX) > 1.5 || Math.abs(pt.y - launcher.lastMouseY) > 1.5) {
                                launcher.lastMouseX = pt.x;
                                launcher.lastMouseY = pt.y;
                                launcher.selectedIdx = bRow.index;
                            }
                        }
                        onClicked: mouse => {
                            if (mouse.button === Qt.RightButton) {
                                launcher.openAppContextMenu(bRow, bRow.appId);
                            } else {
                                launcher.executeRow({ kind: "app", itemId: bRow.appId }, false);
                            }
                        }
                    }
                }
            }

            // 3. Dedicated Search Results View (slide-up, gliding highlight, per-digit calc animation)
            Item {
                id: searchResultsWrap
                readonly property bool shown: launcher.isSearchMode
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                anchors.fill: parent
                anchors.rightMargin: 6
                clip: true

                transform: Translate {
                    y: searchResultsWrap.shown ? 0 : 14
                    Behavior on y { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
                }
                Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }

                // Standalone gliding selection highlight
                Rectangle {
                    id: searchHighlight
                    readonly property bool active: searchModel.count > 0 && launcher.selectedIdx >= 0 && launcher.selectedIdx < searchModel.count
                    visible: opacity > 0.01
                    opacity: active ? 1.0 : 0.0
                    scale: active ? 1.0 : 0.94
                    readonly property bool firstIsCalc: searchModel.count > 0 && searchModel.get(0).kind === "calc"
                    property real animY: {
                        if (launcher.selectedIdx <= 0) return 0;
                        return (firstIsCalc ? 62 : 54) + (launcher.selectedIdx - 1) * 54;
                    }
                    Behavior on animY { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                    Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
                    Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.005 } }

                    x: 0
                    y: animY - searchList.contentY
                    width: searchList.width - 8
                    height: (launcher.selectedIdx === 0 && firstIsCalc) ? 58 : 50
                    radius: Theme.radiusMedium
                    color: Theme.alpha(Theme.primaryContainer, 0.9)
                }

                NumberAnimation {
                    id: searchScrollAnim
                    target: searchList
                    property: "contentY"
                    duration: 150
                    easing.type: Easing.OutCubic
                }

                ListView {
                    id: searchList
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    anchors.left: parent.left
                    width: launcher.wantsWideLayout ? Math.max(260, parent.width - 372) : parent.width
                    spacing: 4
                    model: searchModel
                    currentIndex: -1
                    highlightFollowsCurrentItem: false
                    boundsBehavior: Flickable.StopAtBounds

                    add: Transition {
                        ParallelAnimation {
                            NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: 140; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "scale"; from: 0.90; to: 1.0; duration: 200; easing.type: Easing.OutBack; easing.overshoot: 1.15 }
                            NumberAnimation { property: "x"; from: -10; to: 0; duration: 180; easing.type: Easing.OutCubic }
                        }
                    }
                    remove: Transition {
                        ParallelAnimation {
                            NumberAnimation { property: "opacity"; to: 0.0; duration: 100; easing.type: Easing.InCubic }
                            NumberAnimation { property: "scale"; to: 0.92; duration: 100; easing.type: Easing.InCubic }
                        }
                    }
                    move: Transition {
                        ParallelAnimation {
                            NumberAnimation { properties: "y"; duration: 200; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "x"; to: 0; duration: 160; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "opacity"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "scale"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
                        }
                    }
                    displaced: Transition {
                        ParallelAnimation {
                            NumberAnimation { properties: "y"; duration: 200; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "x"; to: 0; duration: 160; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "opacity"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "scale"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
                        }
                    }

                    ScrollBar.vertical: ScrollBar {
                        policy: ScrollBar.AsNeeded
                        width: 5
                        contentItem: Rectangle { implicitWidth: 5; radius: 3; color: Theme.primary; opacity: 0.75 }
                        background: Item {}
                    }

                    delegate: Rectangle {
                        id: sRow
                        required property string kind
                        required property string itemId
                        required property string titleHtml
                        required property string subtitle
                        required property string badge
                        required property string iconGlyph
                        required property string value
                        required property string url
                        required property bool pinned
                        required property int index
                        readonly property bool isSelected: index === launcher.selectedIdx
                        readonly property bool isCalc: kind === "calc"

                        width: searchList.width - 8
                        height: isCalc ? 58 : 50
                        radius: Theme.radiusMedium
                        color: isSelected
                            ? "transparent"
                            : (isCalc
                                ? Theme.alpha(Theme.surfaceContainerHigh, 0.9)
                                : (sRowM.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent"))
                        border.width: isCalc ? 1 : 0
                        border.color: Theme.alpha(Theme.primary, 0.35)
                        scale: sRowM.pressed ? 0.97 : 1.0
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 12

                            AppIcon {
                                Layout.preferredWidth: 32
                                Layout.preferredHeight: 32
                                appId: sRow.kind === "app" ? sRow.itemId : ""
                                fallbackName: sRow.kind === "app" ? String(sRow.titleHtml || "").replace(/<[^>]*>/g, "") : ""
                                glyph: sRow.iconGlyph
                                useMonoGlyph: sRow.kind !== "app"
                                selected: sRow.isSelected
                                badgeRadius: 10
                                fontPixelSize: sRow.kind === "app" ? 15 : 16
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 1

                                // Per-digit animated calculator display
                                Row {
                                    id: calcDigitsRow
                                    visible: sRow.isCalc
                                    Layout.fillWidth: true
                                    spacing: 0
                                    readonly property string displayStr: sRow.itemId.length > 0 ? sRow.itemId : "…"

                                    move: Transition {
                                        NumberAnimation { properties: "x"; duration: 160; easing.type: Easing.OutCubic }
                                    }

                                    ListModel { id: digitModel }

                                    function syncDigits(str) {
                                        const next = String(str || "…");
                                        let cur = "";
                                        for (let i = 0; i < digitModel.count; i++) cur += digitModel.get(i).ch;
                                        if (cur === next) return;

                                        let pre = 0;
                                        const minLen = Math.min(cur.length, next.length);
                                        while (pre < minLen && cur.charAt(pre) === next.charAt(pre)) pre++;

                                        let suf = 0;
                                        while (suf < (minLen - pre)
                                            && cur.charAt(cur.length - 1 - suf) === next.charAt(next.length - 1 - suf)) {
                                            suf++;
                                        }

                                        const oldMidLen = cur.length - pre - suf;
                                        const newMidLen = next.length - pre - suf;
                                        const sharedMid = Math.min(oldMidLen, newMidLen);

                                        for (let i = 0; i < sharedMid; i++) {
                                            digitModel.setProperty(pre + i, "ch", next.charAt(pre + i));
                                        }
                                        if (oldMidLen > newMidLen) {
                                            digitModel.remove(pre + sharedMid, oldMidLen - newMidLen);
                                        }
                                        for (let i = sharedMid; i < newMidLen; i++) {
                                            digitModel.insert(pre + i, { ch: next.charAt(pre + i) });
                                        }
                                    }

                                    onDisplayStrChanged: syncDigits(displayStr)
                                    Component.onCompleted: syncDigits(displayStr)

                                    Repeater {
                                        model: digitModel
                                        delegate: Text {
                                            id: digitTxt
                                            required property string ch
                                            property bool initialized: false

                                            text: ch
                                            color: sRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                            font.family: Theme.fontSans
                                            font.pixelSize: 16
                                            font.weight: Font.Bold
                                            transformOrigin: Item.Center
                                            transform: Translate { id: digitSlide; y: 0 }
                                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                                            onChChanged: { if (initialized) digitTickAnim.restart(); }
                                            Component.onCompleted: {
                                                initialized = true;
                                                digitTickAnim.restart();
                                            }

                                            ParallelAnimation {
                                                id: digitTickAnim
                                                NumberAnimation { target: digitSlide; property: "y"; from: 6; to: 0; duration: 150; easing.type: Easing.OutCubic }
                                                NumberAnimation { target: digitTxt; property: "opacity"; from: 0.25; to: 1.0; duration: 140; easing.type: Easing.OutCubic }
                                                SpringAnimation { target: digitTxt; property: "scale"; from: 0.82; to: 1.0; spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.005 }
                                            }
                                        }
                                    }
                                }

                                Text {
                                    visible: !sRow.isCalc
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    textFormat: Text.RichText
                                    text: sRow.titleHtml
                                    color: sRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 13
                                    font.weight: Font.Medium
                                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    visible: sRow.subtitle.length > 0
                                    elide: Text.ElideRight
                                    text: sRow.subtitle
                                    color: sRow.isSelected ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                                }
                            }

                            Rectangle {
                                Layout.preferredHeight: 20
                                Layout.preferredWidth: sBadgeTxt.implicitWidth + 12
                                radius: 10
                                color: sRow.isSelected ? Theme.alpha(Theme.primary, 0.22) : Theme.alpha(Theme.surfaceContainerHighest, 0.85)
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Text {
                                    id: sBadgeTxt
                                    anchors.centerIn: parent
                                    text: sRow.badge
                                    color: sRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 10
                                    font.weight: Font.Bold
                                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                                }
                            }
                        }

                        MouseArea {
                            id: sRowM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            acceptedButtons: Qt.LeftButton | Qt.RightButton

                            onEntered: Core.playSound("hover", 0)
                            onPositionChanged: mouse => {
                                const pt = mapToItem(null, mouse.x, mouse.y);
                                if (launcher.lastMouseX < 0) { launcher.lastMouseX = pt.x; launcher.lastMouseY = pt.y; return; }
                                if (Math.abs(pt.x - launcher.lastMouseX) > 1.5 || Math.abs(pt.y - launcher.lastMouseY) > 1.5) {
                                    launcher.lastMouseX = pt.x;
                                    launcher.lastMouseY = pt.y;
                                    launcher.selectedIdx = sRow.index;
                                }
                            }
                            onClicked: mouse => {
                                if (mouse.button === Qt.RightButton && sRow.kind === "app") {
                                    launcher.openAppContextMenu(sRow, sRow.itemId);
                                } else {
                                    launcher.executeRow({
                                        kind: sRow.kind,
                                        itemId: sRow.itemId,
                                        value: sRow.value,
                                        url: sRow.url
                                    }, (mouse.modifiers & Qt.ShiftModifier) !== 0);
                                }
                            }
                        }
                    }
                }

                QuickLookPane {
                    id: quickLookPane
                    visible: launcher.wantsWideLayout
                    active: launcher.active && launcher.wantsWideLayout
                    preview: launcher.quickLookPreview
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    anchors.right: parent.right
                    width: 360
                    onOpenFile: p => {
                        launcher.requestClose();
                        Core.dispatch("files.open", { path: p });
                    }
                    onOpenFolder: p => {
                        launcher.requestClose();
                        Core.dispatch("files.openFolder", { path: p });
                    }
                    onCopyPath: p => {
                        Core.dispatch("clipboard.copyText", { text: p });
                    }
                }
            }

            // Empty state
            Text {
                anchors.centerIn: parent
                horizontalAlignment: Text.AlignHCenter
                visible: (launcher.isSearchMode ? searchModel.count : appModel.count) === 0
                text: {
                    if (launcher.isFileMode) {
                        const cnt = Number(launcher.fileSearchMeta.indexedCount || 0);
                        const cntStr = cnt.toLocaleString();
                        if (launcher.fileQuery.length === 0) {
                            if (launcher.fileSearchMeta.indexing) {
                                return cnt > 0
                                    ? ("Search Everything  ·  " + cntStr + " files ready (refreshing index…)\nType filenames or wildcards (e.g. *.mp4, invoice*2025)")
                                    : "Search Everything  ·  Indexing files…\nYou can start typing as soon as results appear";
                            }
                            return "Search Everything  ·  " + cntStr + " files indexed\nType filenames or wildcards (e.g. *.mp4, invoice*2025)";
                        }
                        if (launcher.fileSearchMeta.indexing) {
                            return "No matches yet · still indexing (" + cntStr + " files scanned so far)";
                        }
                        return "No matching files";
                    }
                    return launcher.isSearchMode ? "No matching apps or commands" : "No apps in this category";
                }
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 13
            }
        }

        // ── Animated Rounded Footer Bar ──
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 32
            radius: 12
            color: Theme.alpha(Theme.surfaceContainerHigh, 0.6)

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 8
                spacing: 12

                Item {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 16
                    clip: true

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.verticalCenterOffset: launcher.isSearchMode ? 0 : 6
                        opacity: launcher.isSearchMode ? 1.0 : 0.0
                        text: launcher.isFileMode
                            ? ("↵ Open   ·   Shift+↵ Folder   ·   Tab " + (launcher.fileQuickLookOpen ? "Compact" : "QuickLook") + "   ·   Ctrl+Space Play")
                            : "↵ Run / Open   ·   ↑↓ Navigate   ·   Esc Clear"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                        Behavior on anchors.verticalCenterOffset { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.verticalCenterOffset: launcher.isSearchMode ? -6 : 0
                        opacity: launcher.isSearchMode ? 0.0 : 1.0
                        text: "↵ Launch   ·   Tab " + (launcher.listViewMode ? "Grid" : "List") + "   ·   Right-click Menu"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                        Behavior on anchors.verticalCenterOffset { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
                    }
                }

                // Quick action buttons with popSpring hover
                Row {
                    spacing: 4
                    Repeater {
                        model: [
                            { iconName: "wallpaper", cmd: "cmd:wallpapers" },
                            { iconName: "settings", cmd: "cmd:settings" },
                            { iconName: "lock", cmd: "cmd:lock" },
                            { iconName: "power", cmd: "cmd:session" }
                        ]
                        delegate: Rectangle {
                            required property var modelData
                            width: 24
                            height: 24
                            radius: 12
                            color: qActM.containsMouse ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0)
                            scale: qActM.pressed ? 0.86 : (qActM.containsMouse ? 1.12 : 1.0)
                            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                            VectorIcon {
                                anchors.centerIn: parent
                                name: modelData.iconName
                                iconSize: 13
                                color: Theme.fgSurfaceVariant
                            }
                            MouseArea {
                                id: qActM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: Core.playSound("hover", 0)
                                onClicked: {
                                    Core.playSound("tileClick", 0);
                                    launcher.executeSystemCommand(modelData.cmd);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
