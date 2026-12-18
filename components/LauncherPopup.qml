import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "../theme"
import "../services"
import "launcher"
import "launcher/LauncherHelpers.js" as Helpers

// Adaptive Expressive Hub + Spotlight/Raycast Hybrid App Launcher
PanelWindow {
    id: launcherWin

    required property var modelData
    screen: modelData

    readonly property bool isOpen: ShellState.activeOverlay === "launcher" && Umbriel.isOverlayOutput(modelData)
    property bool windowVisible: false
    property bool morphStart: false
    property bool morphBehaviorsEnabled: false
    property int morphSlideDir: 1
    visible: windowVisible

    Timer {
        id: morphOutTimer
        interval: 45
        onTriggered: {
            if (!launcherWin.isOpen) {
                launcherWin.windowVisible = false;
                card.state = "closed";
            }
        }
    }

    Timer {
        id: openTrigger
        interval: 25
        onTriggered: {
            const wasMorph = launcherWin.morphStart;
            launcherWin.morphBehaviorsEnabled = true;
            launcherWin.morphStart = false;
            card.state = "open";
            if (wasMorph) launcherSlideAnim.restart();
            ShellState.reportOverlayGeometry("launcher", 680, 540, 0);
            searchBar.input.forceActiveFocus();
        }
    }

    Timer {
        id: closeHideTimer
        interval: 160
        onTriggered: {
            if (!launcherWin.isOpen) launcherWin.windowVisible = false;
        }
    }

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    margins {
        top: 34
        bottom: ShellState.dockMode === "off" ? 0 : (ShellState.dockMode === "popup" ? 74 : 54)
    }

    exclusiveZone: 0
    color: "transparent"

    WlrLayershell.namespace: "expressive-launcher"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: isOpen ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    property bool nativeDragRunning: false
    property bool dragExitedCard: false
    property bool cancelDropHovered: false
    readonly property bool isDraggingOut: nativeDragRunning && DragState.active && DragState.kind === "launcher-app"

    Item {
        id: cancelPillMaskZone
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: ShellState.dockMode === "off" ? 14 : 8
        width: 64
        height: 64
    }
    Region { id: cardDragMask; item: card }
    Region { id: cancelPillMask; item: cancelPillMaskZone }
    mask: isDraggingOut ? (dragExitedCard ? cancelPillMask : cardDragMask) : null

    Timer {
        id: dragExitFallbackTimer
        interval: 120
        onTriggered: {
            if (launcherWin.isDraggingOut && !launcherWin.dragExitedCard && !cardDropArea.containsDrag) {
                launcherWin.dragExitedCard = true;
            }
        }
    }

    Item {
        id: appDragProxy
        width: 52
        height: 52
        opacity: 0
        Drag.dragType: Drag.None
        Drag.supportedActions: Qt.CopyAction | Qt.LinkAction
        Drag.hotSpot: Qt.point(26, 26)
        Drag.onDragStarted: {
            launcherWin.dragExitedCard = false;
            launcherWin.cancelDropHovered = false;
            launcherWin.nativeDragRunning = true;
            dragExitFallbackTimer.restart();
        }
        Drag.onDragFinished: {
            dragExitFallbackTimer.stop();
            launcherWin.nativeDragRunning = false;
            launcherWin.cancelDropHovered = false;
        }
    }

    Item {
        width: 0
        height: 0
        clip: true

        Rectangle {
            id: appDragBadge
            width: 52
            height: 52
            radius: 14
            color: Theme.glassSurfaceHigh
            border.width: 1.5
            border.color: Theme.primary
            property string iconSource: ""
            property string appName: ""

            Image {
                id: appDragImg
                anchors.centerIn: parent
                width: 34
                height: 34
                visible: appDragBadge.iconSource.length > 0 && status !== Image.Error && !(status === Image.Ready && (implicitWidth <= 0 || implicitHeight <= 0))
                sourceSize.width: 68
                sourceSize.height: 68
                smooth: true
                mipmap: true
                source: appDragBadge.iconSource
            }

            Text {
                anchors.centerIn: parent
                visible: appDragBadge.iconSource.length === 0 || appDragImg.status === Image.Error || (appDragImg.status === Image.Ready && (appDragImg.implicitWidth <= 0 || appDragImg.implicitHeight <= 0))
                text: Umbriel.initialForName(appDragBadge.appName)
                color: Theme.primary
                font.family: Theme.fontSans
                font.pixelSize: 20
                font.weight: Font.Bold
            }
        }
    }

    function beginAppDrag(appId, appName, appIcon) {
        if (!appId || DragState.active) return;
        const resolvedIcon = appIcon || Umbriel.iconForAppId(appId, false);
        appDragBadge.iconSource = resolvedIcon;
        appDragBadge.appName = appName || appId;

        function launchNativeDrag(imgUrl) {
            if (DragState.active) return;
            appDragProxy.Drag.mimeData = {
                "application/x-expressive-app": String(appId),
                "text/plain": String(appId)
            };
            appDragProxy.Drag.imageSource = imgUrl || "";
            DragState.startAppDrag("launcher-app", appId, appName || appId, resolvedIcon);
            appDragProxy.Drag.active = true;
            appDragProxy.Drag.startDrag(Qt.CopyAction | Qt.LinkAction);
            appDragProxy.Drag.active = false;
            dragExitFallbackTimer.stop();
            launcherWin.nativeDragRunning = false;
            launcherWin.cancelDropHovered = false;
            const dropped = DragState.droppedInternally;
            DragState.endDrag();
            if (dropped) {
                // Keep dragExitedCard true while closing so the compact pill dismisses cleanly without flashing full-size
                ShellState.closeOverlay();
            } else {
                launcherWin.dragExitedCard = false;
            }
        }

        if (!appDragBadge.grabToImage(result => {
            launchNativeDrag(result ? result.url : "");
        }, Qt.size(52, 52))) {
            launchNativeDrag("");
        }
    }

    // =========================================================================
    // State
    // =========================================================================
    property string query: ""
    readonly property string trimmedQuery: query.trim()
    readonly property bool isSearchMode: trimmedQuery.length > 0
    readonly property string queryMode: {
        if (trimmedQuery.startsWith("!") || Bangs.parse(trimmedQuery) !== null) return "bang";
        if (trimmedQuery.startsWith("=")) return "calc";
        if (trimmedQuery.startsWith(">")) return "run";
        if (trimmedQuery.startsWith("?")) return "web";
        if (evalMath(trimmedQuery) !== null) return "calc";
        return "search";
    }

    property string activeCategory: "All"
    property bool listViewMode: false
    property int selectedIdx: 0
    property real lastMouseX: -1
    property real lastMouseY: -1
    property var appLookup: ({})
    property var availableCategories: ["All", "Pinned"]

    // Browse mode model (incremental ListModel for smooth GridView/ListView transitions)
    ListModel { id: appModel }

    // Search/Command mode unified ranked results
    ListModel { id: searchModel }

    // =========================================================================
    // Built-in Quick Shell & System Commands
    // =========================================================================
    readonly property var systemCommands: [
        { id: "cmd:settings",    name: "Shell Settings",     desc: "Open Expressive Shell settings",           icon: "󰒓", keywords: "settings config preferences" },
        { id: "cmd:customize",   name: "Customize Bar",      desc: "Customize top bar, dock & controls",       icon: "󰕮", keywords: "customize bar dock layout" },
        { id: "cmd:wallpapers",  name: "Wallpapers",         desc: "Open wallpaper picker & theme generator",  icon: "󰸉", keywords: "wallpaper background theme" },
        { id: "cmd:sysmon",      name: "System Monitor",     desc: "View CPU, RAM, disk & processes",          icon: "󰘚", keywords: "system monitor cpu ram htop" },
        { id: "cmd:screenshot",  name: "Screenshot",         desc: "Capture region, window or full screen",    icon: "󰄀", keywords: "screenshot capture snip" },
        { id: "cmd:record",      name: "Screen Record",      desc: "Record a screen region to MP4 or GIF",     icon: "󰑊", keywords: "record video screen capture wf-recorder gif" },
        { id: "cmd:clipboard",   name: "Clipboard History",  desc: "Browse & paste recent clipboard items",    icon: "󰅌", keywords: "clipboard paste history" },
        { id: "cmd:emoji",       name: "Emoji Picker",       desc: "Search and copy emojis",                   icon: "󰞅", keywords: "emoji smiley unicode" },
        { id: "cmd:dnd",         name: "Toggle Do Not Disturb", desc: "Mute or unmute notification popups",    icon: "󰂛", keywords: "dnd notifications mute quiet" },
        { id: "cmd:update",      name: "Check for Updates",  desc: "Check Expressive Shell repo for updates",  icon: "󰚰", keywords: "update upgrade pull git" },
        { id: "cmd:reload",      name: "Reload Shell",       desc: "Restart Quickshell to refresh config",     icon: "󰑓", keywords: "reload restart quickshell" },
        { id: "cmd:lock",        name: "Lock Screen",        desc: "Lock the current session",                 icon: "󰌾", keywords: "lock screen session" },
        { id: "cmd:suspend",     name: "Suspend / Sleep",    desc: "Put the computer to sleep",                icon: "󰤄", keywords: "sleep suspend hibernate" },
        { id: "cmd:reboot",      name: "Reboot",             desc: "Restart the computer",                     icon: "󰜉", keywords: "reboot restart system" },
        { id: "cmd:poweroff",    name: "Power Off",          desc: "Shut down the computer",                   icon: "󰐥", keywords: "shutdown poweroff turn off" }
    ]

    function executeSystemCommand(cmdId) {
        switch (cmdId) {
        case "cmd:settings":
            ShellState.openQuickSettingsPage("settings", modelData.name);
            break;
        case "cmd:customize":
            ShellState.openQuickSettingsPage("customize", modelData.name);
            break;
        case "cmd:wallpapers":
            ShellState.toggleOverlay("wallpapers", modelData.name);
            break;
        case "cmd:sysmon":
            ShellState.openQuickSettingsPage("sysmon", modelData.name);
            break;
        case "cmd:screenshot":
            ShellState.toggleOverlay("screenshot", modelData.name);
            break;
        case "cmd:record":
            ShellState.toggleOverlay("record", modelData.name);
            break;
        case "cmd:clipboard":
            ShellState.toggleOverlay("clipboard", modelData.name);
            break;
        case "cmd:emoji":
            ShellState.toggleOverlay("emoji", modelData.name);
            break;
        case "cmd:dnd":
            ShellState.closeOverlay();
            ShellState.dnd = !ShellState.dnd;
            break;
        case "cmd:update":
            ShellState.closeOverlay();
            UpdateChecker.requestCheck(true);
            break;
        case "cmd:reload":
            ShellState.closeOverlay();
            Quickshell.execDetached(["sh", "-c", "pkill -x qs 2>/dev/null; pkill -x quickshell 2>/dev/null; sleep 0.2; exec qs"]);
            break;
        case "cmd:lock":
            ShellState.closeOverlay();
            SystemStatus.lockSession();
            break;
        case "cmd:suspend":
            ShellState.closeOverlay();
            SystemStatus.suspendSystem();
            break;
        case "cmd:reboot":
            ShellState.closeOverlay();
            SystemStatus.rebootSystem();
            break;
        case "cmd:session":
            ShellState.toggleOverlay("session", modelData.name);
            break;
        case "cmd:poweroff":
            ShellState.closeOverlay();
            SystemStatus.poweroffSystem();
            break;
        }
    }

    function evalMath(raw) { return Helpers.evalMath(raw); }
    function escapeHtml(str) { return Helpers.escapeHtml(str); }
    function fuzzyScore(text, q) { return Helpers.fuzzyScore(text, q); }
    function highlightMatches(text, indices) { return Helpers.highlightMatches(text, indices, String(Theme.primary)); }
    function categoryForApp(app) { return Helpers.categoryForApp(app); }

    // =========================================================================
    // Fresh Desktop Entry Metadata (bypasses stale DesktopEntries cache)
    // =========================================================================
    property var desktopMetaOverrides: ({})

    Process {
        id: desktopMetaProc
        command: ["python3", Quickshell.shellPath("scripts/read-desktop-meta.py")]
        stdout: StdioCollector {
            onStreamFinished: {
                const raw = (this.text || "").trim();
                if (!raw) return;
                try {
                    const parsed = JSON.parse(raw);
                    if (parsed && typeof parsed === "object") {
                        launcherWin.desktopMetaOverrides = parsed;
                        launcherWin.syncAll();
                    }
                } catch (e) {}
            }
        }
    }

    function refreshDesktopMeta() {
        if (!desktopMetaProc.running) {
            desktopMetaProc.running = true;
        }
    }

    function appNameFor(app) {
        const meta = app && desktopMetaOverrides ? desktopMetaOverrides[app.id] : null;
        return (meta && meta.name) ? meta.name : (app.name || app.id);
    }

    function appCommentFor(app) {
        const meta = app && desktopMetaOverrides ? desktopMetaOverrides[app.id] : null;
        if (meta && meta.comment !== undefined) return meta.comment;
        return app.comment || "";
    }

    function appGenericNameFor(app) {
        const meta = app && desktopMetaOverrides ? desktopMetaOverrides[app.id] : null;
        if (meta && meta.genericName !== undefined) return meta.genericName;
        return app.genericName || "";
    }

    function appDescFor(app) {
        return appCommentFor(app) || appGenericNameFor(app) || "";
    }

    // =========================================================================
    // Browse Mode Model Sync
    // =========================================================================
    function computeBrowseApps() {
        const all = DesktopEntries.applications.values || [];
        const items = [];
        const lookup = {};
        const catCounts = {};

        for (let i = 0; i < all.length; i++) {
            const app = all[i];
            if (!app || app.noDisplay) continue;
            lookup[app.id] = app;
            const cat = categoryForApp(app);
            catCounts[cat] = (catCounts[cat] || 0) + 1;

            if (activeCategory === "Pinned" && !ShellState.isAppPinned(app.id)) continue;
            if (activeCategory === "Frequent" && ShellState.appLaunchCount(app.id) <= 0) continue;
            if (activeCategory !== "All" && activeCategory !== "Pinned" && activeCategory !== "Frequent" && cat !== activeCategory) continue;

            items.push(app);
        }

        // Update available categories list
        const order = ["Internet", "Dev", "Media", "System", "Office", "Graphics", "Games", "Other"];
        const nextCats = ["All", "Pinned"];
        const hasFrequent = all.some(a => a && !a.noDisplay && ShellState.appLaunchCount(a.id) > 0);
        if (hasFrequent) nextCats.push("Frequent");
        for (const c of order) {
            if (catCounts[c] > 0) nextCats.push(c);
        }
        availableCategories = nextCats;

        items.sort((a, b) => {
            if (activeCategory === "Frequent" || ShellState.launcherSortByUsage) {
                const ca = ShellState.appLaunchCount(a.id);
                const cb = ShellState.appLaunchCount(b.id);
                if (ca !== cb) return cb - ca;
            }
            return appNameFor(a).localeCompare(appNameFor(b));
        });

        appLookup = lookup;
        return items;
    }

    function syncBrowseApps() {
        const next = computeBrowseApps();
        const nextIds = new Set(next.map(a => a.id));

        for (let i = appModel.count - 1; i >= 0; i--) {
            if (!nextIds.has(appModel.get(i).appId)) {
                appModel.remove(i);
            }
        }

        for (let targetIdx = 0; targetIdx < next.length; targetIdx++) {
            const app = next[targetIdx];
            const iconPath = Umbriel.iconForDesktopEntry(app);
            const name = appNameFor(app);
            const desc = appDescFor(app);
            const cat = categoryForApp(app);

            let curIdx = -1;
            for (let j = targetIdx; j < appModel.count; j++) {
                if (appModel.get(j).appId === app.id) {
                    curIdx = j;
                    break;
                }
            }

            if (curIdx === -1) {
                appModel.insert(targetIdx, {
                    appId: app.id,
                    appName: name,
                    appIcon: iconPath,
                    appDesc: desc,
                    appCat: cat
                });
            } else {
                if (curIdx !== targetIdx) appModel.move(curIdx, targetIdx, 1);
                appModel.setProperty(targetIdx, "appName", name);
                appModel.setProperty(targetIdx, "appIcon", iconPath);
                appModel.setProperty(targetIdx, "appDesc", desc);
                appModel.setProperty(targetIdx, "appCat", cat);
            }
        }
    }

    // =========================================================================
    // Search & Command Mode Sync (incremental diff so only new/removed items animate)
    // =========================================================================
    function _diffKey(kind, itemId) {
        // Singleton dynamic rows update in-place instead of remove+insert blinking while typing
        if (kind === "calc" || kind === "web" || kind === "run" || kind === "run_term" || kind === "bang_open") return kind;
        return kind + ":" + itemId;
    }

    function applySearchModelDiff(nextList) {
        const nextMap = {};
        for (let i = 0; i < nextList.length; i++) {
            const key = _diffKey(nextList[i].kind, nextList[i].itemId);
            nextList[i]._key = key;
            nextMap[key] = true;
        }

        // 1. Remove items no longer in results
        for (let i = searchModel.count - 1; i >= 0; i--) {
            const row = searchModel.get(i);
            const k = _diffKey(row.kind, row.itemId);
            if (!nextMap[k]) searchModel.remove(i);
        }

        // 2. Insert new items, move reordered items, update text/value in-place
        for (let targetIdx = 0; targetIdx < nextList.length; targetIdx++) {
            const item = nextList[targetIdx];
            let curIdx = -1;
            for (let j = targetIdx; j < searchModel.count; j++) {
                const row = searchModel.get(j);
                if (_diffKey(row.kind, row.itemId) === item._key) {
                    curIdx = j;
                    break;
                }
            }
            if (curIdx === -1) {
                searchModel.insert(targetIdx, {
                    kind: item.kind,
                    itemId: item.itemId,
                    titleHtml: item.titleHtml,
                    subtitle: item.subtitle,
                    badge: item.badge,
                    iconSource: item.iconSource,
                    iconGlyph: item.iconGlyph
                });
            } else {
                if (curIdx !== targetIdx) searchModel.move(curIdx, targetIdx, 1);
                searchModel.setProperty(targetIdx, "itemId", item.itemId);
                searchModel.setProperty(targetIdx, "titleHtml", item.titleHtml);
                searchModel.setProperty(targetIdx, "subtitle", item.subtitle);
                searchModel.setProperty(targetIdx, "badge", item.badge);
                searchModel.setProperty(targetIdx, "iconSource", item.iconSource);
                searchModel.setProperty(targetIdx, "iconGlyph", item.iconGlyph);
            }
        }
    }

    function syncSearchResults() {
        const raw = trimmedQuery;
        if (raw.length === 0) {
            searchModel.clear();
            return;
        }

        const nextList = [];
        const q = raw.toLowerCase();

        // 0. Helium-style local !bangs (`!yt lofi`, `lofi !yt`, or `!` autocomplete)
        if (raw === "!") {
            const sugs = Bangs.suggest("", 12);
            for (let i = 0; i < sugs.length; i++) {
                const s = sugs[i];
                nextList.push({
                    kind: "bang_fill",
                    itemId: "!" + s.trigger + " ",
                    titleHtml: "<b>!" + escapeHtml(s.trigger) + "</b>  —  " + escapeHtml(s.name),
                    subtitle: "Press Enter to search " + s.name,
                    badge: "BANG",
                    iconSource: "",
                    iconGlyph: "󱐋"
                });
            }
            applySearchModelDiff(nextList);
            return;
        }
        const bangParsed = Bangs.parse(raw);
        if (bangParsed !== null) {
            if (bangParsed.entry) {
                const siteName = bangParsed.entry[0];
                const url = Bangs.resolveUrl(bangParsed.entry, bangParsed.query);
                nextList.push({
                    kind: "bang_open",
                    itemId: url,
                    titleHtml: bangParsed.query.length > 0
                        ? ("Search <b>" + escapeHtml(siteName) + "</b> for <b>" + escapeHtml(bangParsed.query) + "</b>")
                        : ("Open <b>" + escapeHtml(siteName) + "</b>"),
                    subtitle: url,
                    badge: "!" + bangParsed.trigger.toUpperCase(),
                    iconSource: "",
                    iconGlyph: "󱐋"
                });
            }
            if (bangParsed.position === "start" && bangParsed.query.length === 0) {
                const sugs = Bangs.suggest(bangParsed.trigger, 12);
                for (let i = 0; i < sugs.length; i++) {
                    const s = sugs[i];
                    if (bangParsed.entry && s.trigger === bangParsed.trigger) continue;
                    nextList.push({
                        kind: "bang_fill",
                        itemId: "!" + s.trigger + " ",
                        titleHtml: "<b>!" + escapeHtml(s.trigger) + "</b>  —  " + escapeHtml(s.name),
                        subtitle: "Press Enter to search " + s.name,
                        badge: "BANG",
                        iconSource: "",
                        iconGlyph: "󱐋"
                    });
                }
            }
            if (nextList.length > 0) {
                applySearchModelDiff(nextList);
                return;
            }
        }

        // 1. Run shell command mode (`> cmd`)
        if (raw.startsWith(">")) {
            const cmd = raw.slice(1).trim();
            if (cmd.length > 0) {
                nextList.push({
                    kind: "run",
                    itemId: cmd,
                    titleHtml: "Run <b>" + escapeHtml(cmd) + "</b>",
                    subtitle: "Execute command in background shell",
                    badge: "RUN",
                    iconSource: "",
                    iconGlyph: "󰆍"
                });
                nextList.push({
                    kind: "run_term",
                    itemId: cmd,
                    titleHtml: "Run in terminal: <b>" + escapeHtml(cmd) + "</b>",
                    subtitle: "Open in terminal window",
                    badge: "TERM",
                    iconSource: "",
                    iconGlyph: "󰞷"
                });
            }
            applySearchModelDiff(nextList);
            return;
        }

        // 2. Web search mode (`? query`)
        if (raw.startsWith("?")) {
            const term = raw.slice(1).trim();
            if (term.length > 0) {
                nextList.push({
                    kind: "web",
                    itemId: term,
                    titleHtml: "Search web for <b>" + escapeHtml(term) + "</b>",
                    subtitle: "Open in default browser",
                    badge: "WEB",
                    iconSource: "",
                    iconGlyph: "󰖟"
                });
            }
            applySearchModelDiff(nextList);
            return;
        }

        // 3. Inline Calculator (`= expr` or auto-detected math)
        const mathAns = evalMath(raw);
        if (raw.startsWith("=")) {
            const expr = raw.slice(1).trim();
            nextList.push({
                kind: "calc",
                itemId: mathAns !== null ? mathAns : "",
                titleHtml: mathAns !== null ? ("<b>" + escapeHtml(mathAns) + "</b>") : "<b>…</b>",
                subtitle: mathAns !== null
                    ? (expr + "  ·  Press Enter to copy result")
                    : (expr.length > 0 ? (expr + "  ·  Keep typing…") : "Type a math expression (e.g. = 42 * 1.15)"),
                badge: "CALC",
                iconSource: "",
                iconGlyph: "󰪚"
            });
            applySearchModelDiff(nextList);
            return;
        }
        if (mathAns !== null) {
            nextList.push({
                kind: "calc",
                itemId: mathAns,
                titleHtml: "<b>" + escapeHtml(mathAns) + "</b>",
                subtitle: raw + "  ·  Press Enter to copy result",
                badge: "CALC",
                iconSource: "",
                iconGlyph: "󰪚"
            });
        }

        const scored = [];

        // 4. Match System / Shell Commands
        for (let i = 0; i < systemCommands.length; i++) {
            const c = systemCommands[i];
            const mName = fuzzyScore(c.name, q);
            const mKw = fuzzyScore(c.keywords, q);
            const best = Math.max(mName.score, mKw.score * 0.85);
            if (best > 0) {
                scored.push({
                    score: best + 5,
                    kind: "cmd",
                    itemId: c.id,
                    titleHtml: mName.score > 0 ? highlightMatches(c.name, mName.indices) : escapeHtml(c.name),
                    subtitle: c.desc,
                    badge: "ACTION",
                    iconSource: "",
                    iconGlyph: c.icon
                });
            }
        }

        // 5. Fuzzy-match Apps
        const all = DesktopEntries.applications.values || [];
        const lookup = {};
        for (let i = 0; i < all.length; i++) {
            const app = all[i];
            if (!app || app.noDisplay) continue;
            lookup[app.id] = app;

            const name = appNameFor(app);
            const mName = fuzzyScore(name, q);
            const mGen = fuzzyScore(appGenericNameFor(app), q);
            const mCom = fuzzyScore(appCommentFor(app), q);
            const mId = fuzzyScore(app.id || "", q);
            const best = Math.max(mName.score, mGen.score * 0.8, mCom.score * 0.65, mId.score * 0.75);
            if (best <= 0) continue;

            const usageBoost = ShellState.launcherSortByUsage ? Math.min(20, ShellState.appLaunchCount(app.id) * 2) : 0;
            const iconPath = Umbriel.iconForDesktopEntry(app);
            scored.push({
                score: best + usageBoost,
                kind: "app",
                itemId: app.id,
                titleHtml: mName.score > 0 ? highlightMatches(name, mName.indices) : escapeHtml(name),
                subtitle: appDescFor(app) || app.id,
                badge: categoryForApp(app).toUpperCase(),
                iconSource: iconPath,
                iconGlyph: Umbriel.initialForName(name)
            });
        }
        appLookup = lookup;

        scored.sort((a, b) => b.score - a.score);
        const limit = Math.min(scored.length, 40);
        for (let i = 0; i < limit; i++) {
            nextList.push(scored[i]);
        }

        // 6. Web search fallback at bottom
        nextList.push({
            kind: "web",
            itemId: raw,
            titleHtml: "Search web for <b>" + escapeHtml(raw) + "</b>",
            subtitle: "Open in default browser",
            badge: "WEB",
            iconSource: "",
            iconGlyph: "󰖟"
        });

        applySearchModelDiff(nextList);
    }

    function syncAll() {
        if (isSearchMode) syncSearchResults();
        else syncBrowseApps();
    }

    Component.onCompleted: {
        syncBrowseApps();
        refreshDesktopMeta();
    }

    Connections {
        target: DesktopEntries.applications
        function onValuesChanged() {
            launcherWin.syncAll();
            launcherWin.refreshDesktopMeta();
        }
    }

    Connections {
        target: ShellState
        function onLauncherSortByUsageChanged() { launcherWin.syncAll(); }
        function onPinnedAppsChanged() { if (!launcherWin.isSearchMode) launcherWin.syncBrowseApps(); }
    }

    onActiveCategoryChanged: {
        selectedIdx = 0;
        appGrid.contentY = 0;
        browseList.contentY = 0;
        syncBrowseApps();
    }

    onIsOpenChanged: {
        if (isOpen) {
            closeHideTimer.stop();
            morphOutTimer.stop();
            dragExitedCard = false;
            cancelDropHovered = false;
            nativeDragRunning = false;
            if (query !== "") {
                query = "";
                searchBar.input.text = "";
            }
            activeCategory = "All";
            syncBrowseApps();
            refreshDesktopMeta();
            selectedIdx = 0;
            lastMouseX = -1;
            lastMouseY = -1;
            appGrid.contentY = 0;
            browseList.contentY = 0;
            searchResults.list.contentY = 0;
            const doMorph = ShellState.overlaysShareRegion(ShellState.previousOverlay, "launcher")
                && ShellState.morphFromW > 40 && ShellState.morphFromH > 40;
            morphBehaviorsEnabled = false;
            morphStart = doMorph;
            if (doMorph) {
                morphSlideDir = ShellState.overlaySlideDir(ShellState.previousOverlay, "launcher");
                launcherContentCol.opacity = 0.0;
            } else {
                launcherContentCol.opacity = 1.0;
                launcherContentSlide.x = 0;
            }
            card.state = doMorph ? "morph" : "closed";
            windowVisible = true;
            if (doMorph) morphBehaviorsEnabled = true;
            openTrigger.restart();
        } else {
            openTrigger.stop();
            if (ShellState.overlaysShareRegion("launcher", ShellState.activeOverlay)) {
                morphOutTimer.restart();
            } else {
                card.state = "closed";
                closeHideTimer.restart();
            }
        }
    }

    Timer {
        id: syncDebounceTimer
        interval: 35
        repeat: false
        onTriggered: launcherWin.syncAll()
    }

    onQueryChanged: {
        selectedIdx = 0;
        searchResults.list.contentY = 0;
        // Populate immediately on first character so the mode-switch animation never stalls mid-flight
        if (isSearchMode && searchModel.count === 0) {
            syncDebounceTimer.stop();
            syncSearchResults();
        } else {
            syncDebounceTimer.restart();
        }
    }

    // =========================================================================
    // Activation / Launch Helpers
    // =========================================================================
    function launchById(appId) {
        const app = appLookup[appId];
        if (app) ShellState.recordAppLaunch(appId);
        ShellState.closeOverlay();
        if (app) ShellState.launchDesktopEntry(app);
    }

    function activateSearchItem(idx) {
        if (idx < 0 || idx >= searchModel.count) return;
        const item = searchModel.get(idx);
        if (item.kind === "app") {
            launchById(item.itemId);
        } else if (item.kind === "cmd") {
            executeSystemCommand(item.itemId);
        } else if (item.kind === "calc") {
            if (!item.itemId) return;
            Quickshell.execDetached(["sh", "-c", "printf '%s' \"$1\" | wl-copy", "sh", item.itemId]);
            Quickshell.execDetached(["notify-send", "-a", "Expressive Shell", "-i", "accessories-calculator", "Copied result", item.itemId]);
            ShellState.closeOverlay();
        } else if (item.kind === "run") {
            ShellState.closeOverlay();
            Quickshell.execDetached(["sh", "-c", item.itemId]);
        } else if (item.kind === "run_term") {
            ShellState.closeOverlay();
            Quickshell.execDetached(["sh", "-c", "for t in foot kitty alacritty ghostty wezterm konsole gnome-terminal; do command -v $t >/dev/null 2>&1 && exec $t -e sh -c \"$1; echo; read -p 'Press Enter to close...' _\"; done", "sh", item.itemId]);
        } else if (item.kind === "bang_open") {
            ShellState.closeOverlay();
            Quickshell.execDetached(["xdg-open", item.itemId]);
        } else if (item.kind === "bang_fill") {
            searchBar.input.text = item.itemId;
            searchBar.input.cursorPosition = searchBar.input.text.length;
            searchBar.input.forceActiveFocus();
        } else if (item.kind === "web") {
            ShellState.closeOverlay();
            Quickshell.execDetached(["xdg-open", "https://www.google.com/search?q=" + encodeURIComponent(item.itemId)]);
        }
    }

    function launchSelected() {
        if (isSearchMode) {
            activateSearchItem(selectedIdx);
        } else {
            if (appModel.count === 0) return;
            const idx = Math.max(0, Math.min(selectedIdx, appModel.count - 1));
            launchById(appModel.get(idx).appId);
        }
    }

    function ensureSelectedVisible() {
        if (isSearchMode) {
            const firstIsCalc = searchModel.count > 0 && searchModel.get(0).kind === "calc";
            const rowTop = selectedIdx <= 0 ? 0 : ((firstIsCalc ? 62 : 54) + (selectedIdx - 1) * 54);
            const rowH = (selectedIdx === 0 && firstIsCalc) ? 58 : 50;
            const rowBottom = rowTop + rowH;
            const maxScroll = Math.max(0, searchResults.list.contentHeight - searchResults.list.height);
            let nextY = searchResults.list.contentY;
            if (rowBottom > nextY + searchResults.list.height) {
                nextY = Math.min(maxScroll, rowBottom - searchResults.list.height);
            } else if (rowTop < nextY) {
                nextY = Math.max(0, rowTop);
            }
            if (Math.abs(nextY - searchResults.list.contentY) > 0.5) {
                searchResults.scrollToY(nextY);
            }
        } else if (listViewMode) {
            browseList.positionViewAtIndex(selectedIdx, ListView.Contain);
        } else {
            appGrid.positionViewAtIndex(selectedIdx, GridView.Contain);
        }
    }

    // Click outside to close
    MouseArea {
        anchors.fill: parent
        onClicked: ShellState.closeOverlay()
    }

    // =========================================================================
    // Main Floating M3E Card
    // =========================================================================
    Rectangle {
        id: card
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: ShellState.dockMode === "off" ? 18 : 12
        width: launcherWin.dragExitedCard ? 56 : (launcherWin.morphStart ? ShellState.morphFromW : 680)
        height: launcherWin.dragExitedCard ? 56 : (launcherWin.morphStart ? ShellState.morphFromH : 540)
        radius: launcherWin.dragExitedCard ? 28 : Theme.radiusExtraLarge
        color: launcherWin.dragExitedCard
            ? (launcherWin.cancelDropHovered ? Theme.error : Theme.glassSurfaceHigh)
            : Theme.glassSurface
        border.width: launcherWin.dragExitedCard ? 1.5 : 1
        border.color: launcherWin.dragExitedCard
            ? (launcherWin.cancelDropHovered ? Theme.error : Theme.alpha(Theme.error, 0.55))
            : Theme.glassBorder
        clip: true

        Behavior on width {
            enabled: launcherWin.morphBehaviorsEnabled || launcherWin.isDraggingOut
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }
        Behavior on height {
            enabled: launcherWin.morphBehaviorsEnabled || launcherWin.isDraggingOut
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }
        Behavior on radius { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
        Behavior on color { ColorAnimation { duration: Motion.fast } }
        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

        MouseArea { anchors.fill: parent }

        // Blocks drops behind the launcher while dragging inside the card;
        // once the cursor exits the card, minimizes into the compact "X" cancel pill.
        DropArea {
            id: cardDropArea
            anchors.fill: parent
            z: 100
            enabled: launcherWin.isDraggingOut && !launcherWin.dragExitedCard
            onEntered: drag => {
                dragExitFallbackTimer.stop();
                drag.accepted = true;
            }
            onPositionChanged: drag => {
                drag.accepted = true;
            }
            onExited: {
                if (launcherWin.isDraggingOut) {
                    launcherWin.dragExitedCard = true;
                }
            }
            onDropped: drop => {
                drop.accept(Qt.IgnoreAction);
            }
        }

        // Compact "X" cancel drop target once the launcher has minimized
        DropArea {
            id: cancelDropArea
            anchors.fill: parent
            z: 101
            enabled: launcherWin.isDraggingOut && launcherWin.dragExitedCard
            onEntered: drag => {
                launcherWin.cancelDropHovered = true;
                drag.accepted = true;
            }
            onPositionChanged: drag => {
                drag.accepted = true;
            }
            onExited: {
                launcherWin.cancelDropHovered = false;
            }
            onDropped: drop => {
                launcherWin.cancelDropHovered = false;
                drop.accept(Qt.IgnoreAction);
            }
        }

        // Centered "X" glyph shown while minimized to the cancel pill
        Text {
            anchors.centerIn: parent
            z: 10
            visible: opacity > 0.01
            opacity: launcherWin.dragExitedCard ? 1.0 : 0.0
            text: "󰅖"
            color: launcherWin.cancelDropHovered ? Theme.fgError : Theme.error
            font.family: Theme.fontMono
            font.pixelSize: 22
            scale: launcherWin.cancelDropHovered ? 1.15 : 1.0
            Behavior on opacity { NumberAnimation { duration: 110; easing.type: Easing.OutQuad } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
        }

        transformOrigin: Item.Bottom
        state: "closed"
        opacity: 0.0
        scale: 0.88
        transform: Translate { id: cardTranslate; y: 16 }

        states: [
            State {
                name: "morph"
                PropertyChanges { target: card; opacity: 1.0; scale: 1.0 }
                PropertyChanges { target: cardTranslate; y: 0 }
            },
            State {
                name: "open"
                PropertyChanges { target: card; opacity: 1.0; scale: launcherWin.dragExitedCard ? (launcherWin.cancelDropHovered ? 1.16 : 1.0) : 1.0 }
                PropertyChanges { target: cardTranslate; y: 0 }
            },
            State {
                name: "closed"
                PropertyChanges { target: card; opacity: 0.0; scale: 0.88 }
                PropertyChanges { target: cardTranslate; y: 16 }
            }
        ]

        transitions: [
            Transition {
                from: "closed"; to: "open"
                ParallelAnimation {
                    NumberAnimation { target: card; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                    SpringAnimation { target: card; property: "scale"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                    SpringAnimation { target: cardTranslate; property: "y"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                }
            },
            Transition {
                from: "open"; to: "closed"
                SequentialAnimation {
                    ParallelAnimation {
                        NumberAnimation { target: card; property: "opacity"; duration: 120; easing.type: Easing.OutQuad }
                        NumberAnimation { target: card; property: "scale"; duration: 130; easing.type: Easing.InCubic }
                        NumberAnimation { target: cardTranslate; property: "y"; duration: 130; easing.type: Easing.InCubic }
                    }
                    ScriptAction {
                        script: { if (!launcherWin.isOpen) launcherWin.windowVisible = false; }
                    }
                }
            }
        ]

        ParallelAnimation {
            id: launcherSlideAnim
            NumberAnimation { target: launcherContentSlide; property: "x"; from: launcherWin.morphSlideDir * 28; to: 0; duration: 210; easing.type: Easing.OutCubic }
            NumberAnimation { target: launcherContentCol; property: "opacity"; from: 0.0; to: 1.0; duration: 170; easing.type: Easing.OutQuad }
        }

        ColumnLayout {
            id: launcherContentCol
            anchors.fill: parent
            anchors.margins: 18
            spacing: 12
            visible: !launcherWin.dragExitedCard
            transform: Translate { id: launcherContentSlide; x: 0 }


            LauncherSearchBar {
                id: searchBar
                launcher: launcherWin
                appsModel: appModel
                resultsModel: searchModel
            }

            LauncherCategoryBar {
                launcher: launcherWin
            }

            // =================================================================
            // Main Content Area (Browse Grid / Browse List / Spotlight Search)
            // =================================================================
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                LauncherBrowseGrid {
                    id: appGrid
                    launcher: launcherWin
                    appsModel: appModel
                }

                LauncherBrowseList {
                    id: browseList
                    launcher: launcherWin
                    appsModel: appModel
                }

                LauncherSearchResults {
                    id: searchResults
                    launcher: launcherWin
                    resultsModel: searchModel
                }

                // Empty state
                Text {
                    anchors.centerIn: parent
                    visible: (!launcherWin.isSearchMode && appModel.count === 0) || (launcherWin.isSearchMode && searchModel.count === 0)
                    text: launcherWin.isSearchMode ? "No matching results" : ("No apps in " + launcherWin.activeCategory)
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                }
            }

            LauncherFooter {
                launcher: launcherWin
            }
        }
    }
}
