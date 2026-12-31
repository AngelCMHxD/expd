import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import "../theme"
import "settings"
import "plugins"

// Resizable in-process lazy Settings Window (created on demand by Shell.qml,
// destroyed + Core.trimHeap() on close so idle RAM stays near baseline).
Window {
    id: win

    property string activeTab: "general"
    property string searchQuery: ""
    readonly property bool searching: searchQuery.trim().length > 0
    signal closedDone()
    signal requestOpenOverlay(string name)
    signal requestOpenQsPage(string page)
    signal requestCapture(string mode)

    title: "expd Settings"
    width: 820
    height: 580
    minimumWidth: 640
    minimumHeight: 460
    color: Theme.surface
    visible: true

    property bool _closedEmitted: false

    function emitClosedOnce() {
        if (_closedEmitted) return;
        _closedEmitted = true;
        win.closedDone();
    }

    onClosing: close => {
        close.accepted = false;
        win.emitClosedOnce();
    }

    onSceneGraphError: (error, message) => {
        console.warn("SettingsWindow: scene graph error (" + error + "):", message);
        Qt.callLater(() => win.emitClosedOnce());
    }

    Component.onCompleted: Qt.callLater(() => {
        win.validateActiveTab();
        win.ensureActiveTabVisible();
    })
    onTabsChanged: Qt.callLater(() => {
        win.validateActiveTab();
        win.ensureActiveTabVisible();
    })

    readonly property bool hasCompositor: Boolean(Core.compositor && Core.compositor.available)
    readonly property bool hasDisplays: Boolean(Core.displays && Core.displays.available) || hasCompositor
    readonly property bool compositorHandlesDisplays: {
        if (!hasCompositor) return false;
        const caps = (Core.compositor && Core.compositor.capabilities) ? Core.compositor.capabilities : null;
        if (!caps || !caps.subTabs) return true;
        for (let i = 0; i < caps.subTabs.length; i++) {
            if (String(caps.subTabs[i]) === "outputs") return true;
        }
        return false;
    }
    readonly property string compositorLabel: (Core.compositor && Core.compositor.compositorName) ? String(Core.compositor.compositorName) : "Compositor"
    readonly property bool hideDisabledTabs: String((Core.config && Core.config.disabledSidebarMode) || "dim") === "hide"

    function isTabFeatureEnabled(tabId) {
        const c = Core.config || ({});
        switch (tabId) {
            case "bar": return c.featureTopBar !== false;
            case "dock": return String(c.dockMode || "popup") !== "off";
            case "wallpapers": return c.featureWallpapers !== false;
            case "templates": return c.featureTemplates !== false;
            case "nightLight": return (Core.nightLight && Core.nightLight.enabled !== undefined) ? Boolean(Core.nightLight.enabled) : Boolean(c.nightLightEnabled);
            case "sounds": return Boolean(c.soundsEnabled);
            case "screenshots": return c.featureScreenshots !== false;
            case "power": return c.featurePower !== false;
            case "plugins": return c.featurePlugins !== false;
            default: return true;
        }
    }

    readonly property var coreTabs: [
        { id: "general",    label: "General",    icon: "settings",  group: "core" },
        { id: "appearance", label: "Appearance", icon: "palette",   group: "core" },
        { id: "features",   label: "Features",   icon: "customize", group: "core" },
        { id: "system",     label: "System",     icon: "sysmon",    group: "core" }
    ]

    readonly property var featureTabs: [
        { id: "bar",         label: "Top Bar",     icon: "topBar",     group: "feature" },
        { id: "dock",        label: "Dock",        icon: "dock",       group: "feature" },
        { id: "wallpapers",  label: "Wallpapers",  icon: "wallpaper",  group: "feature" },
        { id: "templates",   label: "Templates",   icon: "template",   group: "feature" },
        { id: "nightLight",  label: "Night Light", icon: "moon",       group: "feature" },
        { id: "sounds",      label: "Sounds",      icon: "sounds",     group: "feature" },
        { id: "screenshots", label: "Screenshots", icon: "screenshot", group: "feature" },
        { id: "power",       label: "Power",       icon: "bolt",       group: "feature" },
        { id: "plugins",     label: "Plugins",     icon: "plugin",     group: "feature" }
    ]

    readonly property var tabs: {
        const list = coreTabs.slice();
        for (let i = 0; i < featureTabs.length; i++) {
            const ft = featureTabs[i];
            if (!hideDisabledTabs || isTabFeatureEnabled(ft.id)) {
                list.push(ft);
            }
        }
        return list;
    }

    readonly property int navRowStride: 44
    readonly property int navDividerH: 13
    readonly property int firstFeatureIdx: {
        for (let i = 0; i < tabs.length; i++) {
            if (tabs[i].group === "feature") return i;
        }
        return -1;
    }

    function navTabY(idx) {
        if (idx < 0) return 0;
        let y = idx * navRowStride;
        if (firstFeatureIdx >= 0 && idx >= firstFeatureIdx) {
            y += navDividerH;
        }
        return y;
    }

    readonly property var shellTabFallbackKeys: ({
        general:     "general clock 24 hour time launcher usage typography ui font mono font startup",
        appearance:  "appearance dark light mode theme polarity material 3 palette colors scheme visualizer spectrum fft bars media font icon cursor pointer size",
        features:    "features modules toggle enable disable sidebar dimmed hidden top bar dock wallpapers templates night light sounds screenshots power plugins desktop widgets notifications clipboard emoji osd google calendar",
        bar:         "bar top bar floating height position margin spacing opacity radius border clock seconds date format strftime workspaces empty scratchpads scroll media artist width play visualizer status network bluetooth audio volume battery percentage notifications bell badge tray icon size keyboard layout calendar event action hyperlink button",
        dock:        "dock taskbar mode auto hide popup always visible tooltips pinned apps game mode exclude suppress fullscreen borderless",
        wallpapers:  "wallpapers wallpaper background image picker folder awww transitions",
        templates:   "templates noctalia themes apps chromium kitty hyprland colors",
        nightLight:  "night light temperature kelvin warmth blue light schedule sunset gamma",
        sounds:      "sounds shell audio dsp procedural tactile expressive minimal mechanical click keyboard mouse glide wood roughness texture scroll wheel ratchet crown detent clicky evdev fullscreen dnd mute custom packs hover pitch volume",
        screenshots: "screenshots screenshot screen capture record video region format directory copy instant release window snap hover",
        power:       "power profile battery threshold idle timeout dim lock suspend sleep experimental session",
        displays:    "displays monitors screens resolution refresh rate hz scale transform rotation vrr adaptive sync arrangement layout outputs",
        system:      "system dependencies install optional awww wf-recorder goa gnome online accounts memory pss rss ram sysmon monitor diagnostics restart reload shell"
    })

    function collectSearchText(item) {
        if (!item) return "";
        const parts = [];
        function walk(node, depth) {
            if (!node || depth > 7) return;
            if (typeof node.title === "string" && node.title) parts.push(node.title);
            if (typeof node.label === "string" && node.label) parts.push(node.label);
            if (typeof node.subtitle === "string" && node.subtitle) parts.push(node.subtitle);
            if (typeof node.text === "string" && node.text && node.text.length > 1) parts.push(node.text);
            if (node.options && node.options.length !== undefined) {
                for (let j = 0; j < node.options.length; j++) {
                    const o = node.options[j];
                    if (typeof o === "string") parts.push(o);
                    else if (o && o.label) parts.push(o.label);
                }
            }
            const kids = node.children;
            if (kids && kids.length !== undefined) {
                for (let i = 0; i < kids.length; i++) walk(kids[i], depth + 1);
            }
        }
        walk(item, 0);
        return parts.join(" ");
    }

    function tabItemForId(tabId) {
        switch (tabId) {
            case "general": return tabGeneral;
            case "appearance": return tabAppearance;
            case "features": return tabFeatures;
            case "bar": return tabBar;
            case "dock": return tabDock;
            case "wallpapers": return tabWallpapers;
            case "templates": return tabTemplates;
            case "nightLight": return tabNightLight;
            case "sounds": return tabSounds;
            case "screenshots": return tabScreenshots;
            case "power": return tabPower;
            case "displays": return tabDisplays;
            case "plugins": return tabPlugins;
            case "system": return tabSystem;
            default: return null;
        }
    }

    property var _hiddenNodes: []
    property var _fadeTargets: []
    property var _highlightedTexts: []
    property var _matchedTabIds: []
    property int _searchMatchCount: 0

    function _escapeHtml(s) {
        return String(s || "")
            .replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;");
    }

    function _fuzzySubseqIndices(text, token) {
        const s = String(text || "");
        const low = s.toLowerCase();
        const tok = String(token || "").toLowerCase();
        if (!tok) return [];
        const direct = low.indexOf(tok);
        if (direct !== -1) {
            const idxs = [];
            for (let i = 0; i < tok.length; i++) idxs.push(direct + i);
            return idxs;
        }
        if (tok.length < 2) return null;
        const idxs = [];
        let ti = 0;
        for (let si = 0; si < low.length && ti < tok.length; si++) {
            if (low[si] === tok[ti]) {
                idxs.push(si);
                ti++;
            }
        }
        if (ti < tok.length) return null;
        const span = idxs[idxs.length - 1] - idxs[0] + 1;
        if (span > Math.max(10, tok.length * 4 + 4)) return null;
        return idxs;
    }

    function _highlightString(raw, tokens) {
        const s = String(raw || "");
        if (!s || !tokens || tokens.length === 0) return null;
        const marked = new Array(s.length);
        for (let i = 0; i < s.length; i++) marked[i] = false;
        let anyHit = false;
        for (let t = 0; t < tokens.length; t++) {
            const idxs = _fuzzySubseqIndices(s, tokens[t]);
            if (idxs) {
                anyHit = true;
                for (let k = 0; k < idxs.length; k++) marked[idxs[k]] = true;
            }
        }
        if (!anyHit) return null;
        const colorHex = Theme.primary.toString();
        let out = "";
        let i = 0;
        while (i < s.length) {
            if (marked[i]) {
                let j = i;
                while (j < s.length && marked[j]) j++;
                out += "<font color=\"" + colorHex + "\"><b>" + _escapeHtml(s.slice(i, j)) + "</b></font>";
                i = j;
            } else {
                let j = i;
                while (j < s.length && !marked[j]) j++;
                out += _escapeHtml(s.slice(i, j));
                i = j;
            }
        }
        return out;
    }

    function _restoreHighlightedTexts() {
        for (let i = 0; i < _highlightedTexts.length; i++) {
            const entry = _highlightedTexts[i];
            if (entry && entry.node) {
                entry.node.text = entry.text;
                entry.node.textFormat = entry.fmt;
            }
        }
        _highlightedTexts = [];
    }

    function _highlightNodeTexts(rootNode, tokens) {
        function walk(node, depth) {
            if (!node || depth > 7) return;
            if (typeof node.text === "string" && node.text.length > 1 && node.textFormat !== undefined && (!node.children || node.children.length === 0)) {
                const orig = node.text;
                const html = _highlightString(orig, tokens);
                if (html !== null) {
                    _highlightedTexts.push({ node: node, text: orig, fmt: node.textFormat });
                    node.textFormat = Text.StyledText;
                    node.text = html;
                }
            }
            const kids = node.children;
            if (kids && kids.length !== undefined) {
                for (let i = 0; i < kids.length; i++) walk(kids[i], depth + 1);
            }
        }
        walk(rootNode, 0);
    }

    Timer {
        id: fadeSweepTimer
        interval: 16
        repeat: true
        onTriggered: {
            const list = win._fadeTargets;
            const next = [];
            for (let i = 0; i < list.length; i++) {
                const entry = list[i];
                const node = entry.node;
                if (!node) continue;
                if (entry.show) {
                    const op = node.opacity + 0.16;
                    if (op >= 1.0) {
                        node.opacity = 1.0;
                    } else {
                        node.opacity = op;
                        next.push(entry);
                    }
                } else {
                    const op = node.opacity - 0.18;
                    if (op <= 0.0) {
                        node.visible = false;
                        node.opacity = 1.0;
                    } else {
                        node.opacity = op;
                        next.push(entry);
                    }
                }
            }
            win._fadeTargets = next;
            if (next.length === 0) {
                fadeSweepTimer.stop();
            }
        }
    }

    function _stopNodeAnim(node) {
        const next = [];
        for (let i = 0; i < _fadeTargets.length; i++) {
            if (_fadeTargets[i].node !== node) next.push(_fadeTargets[i]);
        }
        _fadeTargets = next;
    }

    function _fadeNode(node, show) {
        if (!node) return;
        _stopNodeAnim(node);
        const idx = _hiddenNodes.indexOf(node);
        const isHidden = idx !== -1;

        if (show) {
            if (isHidden) _hiddenNodes.splice(idx, 1);
            if (node.visible && node.opacity >= 0.99 && !isHidden) return;
            node.visible = true;
            if (node.opacity >= 0.99) node.opacity = 0.0;
            _fadeTargets.push({ node: node, show: true });
            if (!fadeSweepTimer.running) fadeSweepTimer.start();
        } else {
            if (isHidden) {
                if (node.visible) {
                    node.visible = false;
                    node.opacity = 1.0;
                }
                return;
            }
            _hiddenNodes.push(node);
            if (!node.visible) {
                node.visible = false;
                node.opacity = 1.0;
                return;
            }
            _fadeTargets.push({ node: node, show: false });
            if (!fadeSweepTimer.running) fadeSweepTimer.start();
        }
    }

    function _allShellTabs() {
        return [
            { id: "general",     item: tabGeneral },
            { id: "appearance",  item: tabAppearance },
            { id: "features",    item: tabFeatures },
            { id: "bar",         item: tabBar },
            { id: "dock",        item: tabDock },
            { id: "wallpapers",  item: tabWallpapers },
            { id: "templates",   item: tabTemplates },
            { id: "nightLight",  item: tabNightLight },
            { id: "sounds",      item: tabSounds },
            { id: "screenshots", item: tabScreenshots },
            { id: "power",       item: tabPower },
            { id: "displays",    item: tabDisplays },
            { id: "plugins",     item: tabPlugins },
            { id: "system",      item: tabSystem }
        ];
    }

    function _matchesText(text, tokens) {
        const hay = String(text || "");
        for (let i = 0; i < tokens.length; i++) {
            if (tokens[i] && _fuzzySubseqIndices(hay, tokens[i]) === null) return false;
        }
        return true;
    }

    function _restoreSearchVisibility() {
        _restoreHighlightedTexts();
        for (let i = 0; i < _hiddenNodes.length; i++) {
            const node = _hiddenNodes[i];
            if (node) {
                _stopNodeAnim(node);
                node.opacity = 1.0;
                node.visible = true;
            }
        }
        _hiddenNodes = [];
    }

    function _applyShellSearch() {
        _restoreHighlightedTexts();
        const q = searchQuery.trim().toLowerCase();
        if (!q) {
            _restoreSearchVisibility();
            _matchedTabIds = [];
            _searchMatchCount = 0;
            return;
        }
        const tokens = q.split(/\s+/).filter(t => t.length > 0);
        const tabs = _allShellTabs();
        const matchedIds = [];

        for (let t = 0; t < tabs.length; t++) {
            const tabId = tabs[t].id;
            if (hideDisabledTabs && !isTabFeatureEnabled(tabId)) continue;
            const tab = tabs[t].item;
            if (!tab || !tab.children) continue;
            let tabHasMatch = false;

            const kids = tab.children;
            for (let i = 0; i < kids.length; i++) {
                const child = kids[i];
                if (!child) continue;
                if (child.ignoreGlobalSearch) continue;
                // Skip tab's own header (first ColumnLayout)
                if (i === 0 && child.children && child.radius === undefined) continue;

                // Card detection: Rectangle with a ColumnLayout child
                const isCard = (child.radius !== undefined && child.children && child.children.length > 0 && child.children[0].children !== undefined);
                if (isCard) {
                    const col = child.children[0];
                    const rows = col.children || [];
                    let cardHasRowMatch = false;
                    let cardTitle = "";
                    const actualRows = [];
                    const rowStates = [];

                    for (let r = 0; r < rows.length; r++) {
                        const row = rows[r];
                        if (!row) continue;
                        // Hairline divider
                        const isDivider = (row.height !== undefined && row.height <= 2 && row.implicitHeight <= 2 && row.radius === 0 && row.children && row.children.length === 0);
                        if (isDivider) {
                            _fadeNode(row, false);
                            continue;
                        }
                        // Plain Text heading inside card
                        if (typeof row.text === "string" && row.text.length > 0 && (!row.children || row.children.length === 0)) {
                            cardTitle += " " + row.text;
                            continue;
                        }
                        actualRows.push(row);
                        const rowText = collectSearchText(row) + " " + cardTitle;
                        const hit = _matchesText(rowText, tokens);
                        rowStates.push(hit);
                        if (hit) cardHasRowMatch = true;
                    }

                    if (!cardHasRowMatch && actualRows.length > 0 && _matchesText(cardTitle, tokens)) {
                        // Query matched the card title itself -> keep all its rows visible
                        for (let r = 0; r < rowStates.length; r++) rowStates[r] = true;
                        cardHasRowMatch = true;
                    }

                    if (cardHasRowMatch) {
                        tabHasMatch = true;
                        for (let r = 0; r < actualRows.length; r++) {
                            _fadeNode(actualRows[r], rowStates[r]);
                            if (rowStates[r]) _highlightNodeTexts(actualRows[r], tokens);
                        }
                        _fadeNode(child, true);
                    } else {
                        for (let r = 0; r < actualRows.length; r++) {
                            _stopNodeAnim(actualRows[r]);
                            actualRows[r].opacity = 1.0;
                            actualRows[r].visible = true;
                            const hIdx = _hiddenNodes.indexOf(actualRows[r]);
                            if (hIdx !== -1) _hiddenNodes.splice(hIdx, 1);
                        }
                        _fadeNode(child, false);
                    }
                } else {
                    const childHit = _matchesText(collectSearchText(child), tokens);
                    _fadeNode(child, childHit);
                }
            }

            if (tabHasMatch) {
                matchedIds.push(tabs[t].id);
            }
        }
        _matchedTabIds = matchedIds;
        _searchMatchCount = matchedIds.length;
    }

    onSearchingChanged: {
        if (searching && (!Core.templates || !Core.templates.items || Core.templates.items.length === 0)) {
            Core.dispatch("templates.list", {});
        }
        searchPaneAnim.restart();
    }

    Connections {
        target: Core
        function onTemplatesChanged() {
            if (win.searching) Qt.callLater(win._applyShellSearch);
        }
    }

    Timer {
        id: searchDebounceTimer
        interval: 120
        repeat: false
        onTriggered: win._applyShellSearch()
    }

    onSearchQueryChanged: {
        if (!searching) {
            searchDebounceTimer.stop();
            _applyShellSearch();
        } else {
            searchDebounceTimer.restart();
        }
    }

    function tabMatchesQuery(tabId) {
        if (!searching) return false;
        const item = tabItemForId(tabId);
        return item ? item.visible : false;
    }

    readonly property int matchingTabCount: _searchMatchCount

    readonly property int activeTabIndex: {
        for (let i = 0; i < tabs.length; i++) {
            if (tabs[i].id === activeTab) return i;
        }
        return -1;
    }

    function selectTab(tabId) {
        if (sidebarSearchInput && sidebarSearchInput.text.length > 0) {
            sidebarSearchInput.text = "";
            searchQuery = "";
            _restoreSearchVisibility();
        }
        let id = String(tabId || "general");
        const low = id.toLowerCase();
        if (low === "bardock" || low === "bar" || low === "topbar") id = "bar";
        else if (low === "dock" || low === "taskbar") id = "dock";
        else if (low === "nightlight" || low === "night") id = "nightLight";
        else if (low === "sound" || low === "sounds" || low === "audio") id = "sounds";
        else if (low === "screenshot" || low === "screenshots") id = "screenshots";
        else if (low === "template" || low === "templates") id = "templates";
        else if (low === "display" || low === "displays" || low === "monitor" || low === "monitors" || low === "outputs") {
            if (compositorHandlesDisplays) {
                activeTab = "compositor";
                if (compositorTab) compositorTab.switchSubTab("outputs");
                if (pageScroll) pageScroll.contentY = 0;
                Qt.callLater(win.ensureActiveTabVisible);
                pageFade.restart();
                return;
            }
            id = hasDisplays ? "displays" : "general";
        }
        else if (low === "umbriel" || low === "compositor") id = hasCompositor ? "compositor" : "general";
        else if (low === "feature" || low === "features" || low === "modules") id = "features";
        if (id.startsWith("plugin:")) {
            const pid = id.slice(7);
            activeTab = "plugins";
            if (tabPlugins) tabPlugins.openPluginSubTab(pid);
            if (pageScroll) pageScroll.contentY = 0;
            Qt.callLater(win.ensureActiveTabVisible);
            pageFade.restart();
            return;
        }
        if (id === activeTab) return;
        activeTab = id;
        if (pageScroll) {
            pageScroll.contentY = 0;
        }
        Qt.callLater(win.ensureActiveTabVisible);
        pageFade.restart();
    }

    function validateActiveTab() {
        if (activeTab === "compositor") {
            if (!hasCompositor && Core.compositor && Core.compositor.available !== undefined) {
                activeTab = "general";
            }
            return;
        }
        if (activeTab.startsWith("plugin:")) {
            const pid = activeTab.slice(7);
            activeTab = "plugins";
            if (tabPlugins) tabPlugins.openPluginSubTab(pid);
            return;
        }
        for (let i = 0; i < tabs.length; i++) {
            if (tabs[i].id === activeTab) return;
        }
        if (activeTab === "displays") {
            if (compositorHandlesDisplays) {
                activeTab = "compositor";
                return;
            }
            if (Core.displays && Core.displays.available !== undefined
                && Core.compositor && Core.compositor.available !== undefined) {
                activeTab = "general";
            }
            return;
        }
        activeTab = hideDisabledTabs ? "features" : "general";
    }

    function ensureActiveTabVisible() {
        if (!navFlick || navFlick.height <= 0 || activeTabIndex < 0) return;
        const itemY = navTabY(activeTabIndex);
        const itemBottom = itemY + 38;
        const maxY = Math.max(0, navFlick.contentHeight - navFlick.height);
        if (itemY < navFlick.contentY) {
            navFlick.contentY = Math.max(0, itemY);
        } else if (itemBottom > navFlick.contentY + navFlick.height) {
            navFlick.contentY = Math.min(maxY, itemBottom - navFlick.height);
        }
    }

    Item {
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: {
            if (win.searching) {
                sidebarSearchInput.text = "";
                return;
            }
            if (win.activeTab === "compositor" && compositorTab.recordingKeys) return;
            if (win.activeTab === "compositor" && compositorTab.searching) {
                compositorTab.clearSearch();
                return;
            }
            win.emitClosedOnce();
        }

        RowLayout {
            anchors.fill: parent
            spacing: 0

            // ── Left Sidebar ──
            Rectangle {
                Layout.fillHeight: true
                Layout.preferredWidth: 210
                color: Theme.surfaceContainerLow

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 6

                    // App title header
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: 6
                        Layout.bottomMargin: 10
                        spacing: 10

                        Rectangle {
                            Layout.preferredWidth: 32
                            Layout.preferredHeight: 32
                            radius: 10
                            color: Theme.primaryContainer

                            VectorIcon {
                                anchors.centerIn: parent
                                name: "settings"
                                iconSize: 17
                                color: Theme.fgPrimaryContainer
                            }
                        }

                        ColumnLayout {
                            spacing: 0
                            Text {
                                text: "Expressive"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 14
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: "Shell v2"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                        }
                    }

                    // Independent shell settings search (does not touch Umbriel search)
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 34
                        Layout.bottomMargin: 4
                        radius: 17
                        color: Theme.surfaceContainerHigh
                        border.width: sidebarSearchInput.activeFocus ? 1.5 : 1
                        border.color: sidebarSearchInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)
                        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            spacing: 6

                            Text {
                                text: "󰍉"
                                color: sidebarSearchInput.activeFocus ? Theme.primary : Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 12
                            }

                            Item {
                                Layout.fillWidth: true
                                Layout.fillHeight: true

                                Text {
                                    anchors.fill: parent
                                    verticalAlignment: Text.AlignVCenter
                                    visible: sidebarSearchInput.text.length === 0
                                    text: "Search settings…"
                                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.72)
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                }

                                TextInput {
                                    id: sidebarSearchInput
                                    anchors.fill: parent
                                    verticalAlignment: TextInput.AlignVCenter
                                    color: Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    selectByMouse: true
                                    clip: true
                                    onTextChanged: win.searchQuery = text
                                    Keys.onEscapePressed: event => {
                                        if (text.length > 0) {
                                            text = "";
                                            event.accepted = true;
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                readonly property bool shown: sidebarSearchInput.text.length > 0
                                visible: opacity > 0.01
                                opacity: shown ? 1.0 : 0.0
                                scale: shown ? 1.0 : 0.7
                                Layout.preferredWidth: 18
                                Layout.preferredHeight: 18
                                radius: 9
                                color: clrSideM.containsMouse ? Theme.alpha(Theme.fgSurface, 0.14) : "transparent"
                                Behavior on opacity { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
                                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.002 } }
                                Text { anchors.centerIn: parent; text: "×"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
                                MouseArea {
                                    id: clrSideM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onEntered: Core.playSound("hover", 0)
                                    onClicked: {
                                        sidebarSearchInput.text = "";
                                        sidebarSearchInput.forceActiveFocus();
                                    }
                                }
                            }
                        }
                    }

                    // Scrollable sidebar nav items with spring-gliding active pill & M3 scrollbar
                    Flickable {
                        id: navFlick
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: width
                        contentHeight: navListItem.implicitHeight
                        boundsBehavior: Flickable.StopAtBounds
                        flickableDirection: Flickable.VerticalFlick
                        readonly property bool needsScroll: contentHeight > height + 1

                        ScrollBar.vertical: ScrollBar {
                            id: navScrollBar
                            policy: navFlick.needsScroll ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
                            interactive: true
                            hoverEnabled: true
                            minimumSize: 0.14
                            implicitWidth: 8
                            topPadding: 2
                            bottomPadding: 2
                            leftPadding: 1
                            rightPadding: 1

                            background: Rectangle {
                                radius: 4
                                color: (navScrollBar.hovered || navScrollBar.pressed)
                                    ? Theme.alpha(Theme.fgSurfaceVariant, 0.10)
                                    : "transparent"
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                            }

                            contentItem: Rectangle {
                                implicitWidth: 5
                                radius: 3
                                color: navScrollBar.pressed
                                    ? Theme.primary
                                    : (navScrollBar.hovered
                                        ? Theme.alpha(Theme.fgSurfaceVariant, 0.72)
                                        : Theme.alpha(Theme.fgSurfaceVariant, 0.38))
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                            }
                        }

                        Item {
                            id: navListItem
                            width: navFlick.width - (navFlick.needsScroll ? 12 : 0)
                            implicitHeight: win.tabs.length * win.navRowStride - 6 + (win.firstFeatureIdx >= 0 ? win.navDividerH : 0)

                            Rectangle {
                                id: activeNavPill
                                z: 0
                                visible: opacity > 0.01
                                opacity: (win.searching || win.activeTabIndex < 0) ? 0.0 : 1.0
                                scale: (win.searching || win.activeTabIndex < 0) ? 0.94 : 1.0
                                width: parent.width
                                height: 38
                                radius: 19
                                color: Theme.primaryContainer
                                y: win.navTabY(win.activeTabIndex)
                                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.002 } }

                                Behavior on y {
                                    SpringAnimation {
                                        spring: Motion.popSpring
                                        damping: Motion.popDamping
                                        epsilon: 0.4
                                    }
                                }
                            }

                            Column {
                                z: 1
                                anchors.fill: parent
                                spacing: 0

                                Repeater {
                                    model: win.tabs

                                    delegate: Item {
                                        id: navEntry
                                        required property var modelData
                                        required property int index
                                        readonly property bool isFirstFeature: index === win.firstFeatureIdx
                                        readonly property bool selected: !win.searching && win.activeTab === modelData.id
                                        readonly property bool featureOn: win.isTabFeatureEnabled(modelData.id)

                                        width: parent.width
                                        height: (isFirstFeature ? win.navDividerH : 0) + 38 + (index < win.tabs.length - 1 ? 6 : 0)

                                        Rectangle {
                                            visible: navEntry.isFirstFeature
                                            x: 8
                                            y: 6
                                            width: parent.width - 16
                                            height: 1
                                            color: Theme.alpha(Theme.outlineVariant, 0.32)
                                        }

                                        Rectangle {
                                            id: navBtn
                                            y: navEntry.isFirstFeature ? win.navDividerH : 0
                                            width: parent.width
                                            height: 38
                                            radius: 19
                                            color: "transparent"
                                            opacity: navEntry.featureOn ? 1.0 : (navEntry.selected ? 0.88 : 0.45)
                                            scale: navM.pressed ? 0.96 : 1.0

                                            Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                                            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                                            Rectangle {
                                                anchors.fill: parent
                                                radius: parent.radius
                                                visible: !navEntry.selected
                                                color: Theme.alpha(Theme.fgSurface, 0.08)
                                                opacity: navM.containsMouse ? 1.0 : 0.0
                                                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
                                            }

                                            RowLayout {
                                                anchors.fill: parent
                                                anchors.leftMargin: 12
                                                anchors.rightMargin: 12
                                                spacing: 10

                                                VectorIcon {
                                                    name: navEntry.modelData.icon
                                                    iconSize: 16
                                                    color: navEntry.selected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                                }

                                                Text {
                                                    Layout.fillWidth: true
                                                    text: navEntry.modelData.label
                                                    elide: Text.ElideRight
                                                    color: navEntry.selected ? Theme.fgPrimaryContainer : (navEntry.featureOn ? Theme.fgSurface : Theme.fgSurfaceVariant)
                                                    font.family: Theme.fontSans
                                                    font.pixelSize: 12
                                                    font.weight: navEntry.selected ? Font.DemiBold : Font.Medium
                                                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                                                }

                                                Rectangle {
                                                    visible: !navEntry.featureOn
                                                    Layout.preferredWidth: 6
                                                    Layout.preferredHeight: 6
                                                    radius: 3
                                                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.65)
                                                }
                                            }

                                            MouseArea {
                                                id: navM
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                cursorShape: Qt.PointingHandCursor
                                                onEntered: Core.playSound("hover", 0)
                                                onClicked: {
                                                    Core.playSound("settingsButton", 0);
                                                    win.selectTab(navEntry.modelData.id);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Displays footer button when compositor does not expose its own Outputs tab
                    Rectangle {
                        id: displaysFooterBtn
                        visible: win.hasDisplays && !win.compositorHandlesDisplays
                        readonly property bool selected: !win.searching && win.activeTab === "displays"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 36
                        radius: 18
                        color: selected
                            ? Theme.primaryContainer
                            : (dispFooterM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        scale: dispFooterM.pressed ? 0.96 : 1.0
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 8

                            VectorIcon {
                                name: "display"
                                iconSize: 15
                                color: displaysFooterBtn.selected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            }
                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: "Displays"
                                color: displaysFooterBtn.selected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: displaysFooterBtn.selected ? Font.DemiBold : Font.Medium
                            }
                        }

                        MouseArea {
                            id: dispFooterM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("settingsButton", 0);
                                win.selectTab("displays");
                            }
                        }
                    }

                    // Dedicated compositor settings button in bottom-left footer
                    Rectangle {
                        id: compositorFooterBtn
                        visible: win.hasCompositor
                        readonly property bool selected: !win.searching && win.activeTab === "compositor"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 36
                        radius: 18
                        color: selected
                            ? Theme.primaryContainer
                            : (compFooterM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        scale: compFooterM.pressed ? 0.96 : 1.0
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 8

                            VectorIcon {
                                name: win.compositorLabel.toLowerCase().indexOf("umbriel") !== -1 ? "umbriel" : "customize"
                                iconSize: 15
                                color: compositorFooterBtn.selected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            }
                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: win.compositorLabel + " Settings"
                                color: compositorFooterBtn.selected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: compositorFooterBtn.selected ? Font.DemiBold : Font.Medium
                            }
                        }

                        MouseArea {
                            id: compFooterM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("settingsButton", 0);
                                win.selectTab("compositor");
                            }
                        }
                    }

                    // Restart shell pill at bottom of sidebar (ported from v1)
                    Rectangle {
                        id: restartShellBtn
                        Layout.fillWidth: true
                        Layout.preferredHeight: 34
                        radius: 17
                        color: restartShellM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                        scale: restartShellM.pressed ? 0.96 : 1.0
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                        RowLayout {
                            anchors.centerIn: parent
                            spacing: 7

                            VectorIcon {
                                name: "refresh"
                                iconSize: 14
                                color: Theme.fgSurface
                            }
                            Text {
                                text: "Restart shell"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.Medium
                            }
                        }

                        MouseArea {
                            id: restartShellM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Core.restartShell()
                        }
                    }

                    // Live memory pill at bottom of sidebar
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 34
                        radius: 12
                        color: Theme.surfaceContainerHigh

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 6

                            Text {
                                text: "PSS"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                readonly property real pss: (Core.stats && Core.stats.pss !== undefined) ? Number(Core.stats.pss) : 0
                                text: pss > 0 ? (pss.toFixed(1) + " MiB") : "…"
                                color: Theme.primary
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                        }
                    }
                }
            }

            // Hairline divider
            Rectangle {
                Layout.fillHeight: true
                Layout.preferredWidth: 1
                color: Theme.alpha(Theme.outlineVariant, 0.45)
            }

            // ── Right Content Pane ──
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                ParallelAnimation {
                    id: pageFade
                    NumberAnimation { target: pageSlide; property: "y"; from: 10; to: 0; duration: 180; easing.type: Easing.OutCubic }
                    NumberAnimation { target: pageScroll; property: "opacity"; from: 0.25; to: 1.0; duration: 150; easing.type: Easing.OutQuad }
                }

                ParallelAnimation {
                    id: searchPaneAnim
                    NumberAnimation { target: pageSlide; property: "y"; from: 8; to: 0; duration: 190; easing.type: Easing.OutCubic }
                    NumberAnimation { target: pageScroll; property: "opacity"; from: 0.45; to: 1.0; duration: 170; easing.type: Easing.OutCubic }
                }

                Flickable {
                    id: pageScroll
                    anchors.fill: parent
                    clip: true
                    contentWidth: width
                    contentHeight: tabHost.implicitHeight + 48
                    boundsBehavior: Flickable.StopAtBounds
                    flickableDirection: Flickable.VerticalFlick
                    readonly property bool needsScroll: contentHeight > height + 1
                    interactive: !(win.activeTab === "compositor" && compositorTab.draggingMonitor)
                        && !(win.activeTab === "displays" && tabDisplays.draggingMonitor)
                    transform: Translate { id: pageSlide; y: 0 }

                    ScrollBar.vertical: ScrollBar {
                        id: pageScrollBar
                        policy: pageScroll.needsScroll ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
                        interactive: true
                        hoverEnabled: true
                        minimumSize: 0.12
                        implicitWidth: 10
                        topPadding: 8
                        bottomPadding: 8
                        leftPadding: 2
                        rightPadding: 2

                        background: Rectangle {
                            radius: 5
                            color: (pageScrollBar.hovered || pageScrollBar.pressed)
                                ? Theme.alpha(Theme.fgSurfaceVariant, 0.10)
                                : "transparent"
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                        }

                        contentItem: Rectangle {
                            implicitWidth: 6
                            radius: 3
                            color: pageScrollBar.pressed
                                ? Theme.primary
                                : (pageScrollBar.hovered
                                    ? Theme.alpha(Theme.fgSurfaceVariant, 0.78)
                                    : Theme.alpha(Theme.fgSurfaceVariant, 0.44))
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                        }
                    }

                    Item {
                        width: pageScroll.width - 14
                        implicitHeight: tabHost.implicitHeight + 48
                        height: implicitHeight

                        ColumnLayout {
                            id: tabHost
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 24
                            spacing: win.searching ? 28 : 16
                            transform: Translate { id: tabHostSlide; y: 0 }
                            Behavior on spacing { NumberAnimation { duration: 190; easing.type: Easing.OutCubic } }

                            // Header shown on right pane when sidebar search switches to "All" results mode
                            RowLayout {
                                id: allResultsHeader
                                visible: opacity > 0.01 || Layout.preferredHeight > 0.5
                                opacity: win.searching ? 1.0 : 0.0
                                Layout.fillWidth: true
                                Layout.preferredHeight: win.searching ? implicitHeight : 0
                                clip: true
                                spacing: 10
                                Behavior on opacity { NumberAnimation { duration: 170; easing.type: Easing.OutCubic } }
                                Behavior on Layout.preferredHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2
                                    Text {
                                        text: "All results"
                                        color: Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 22
                                        font.weight: Font.DemiBold
                                    }
                                    Text {
                                        text: win.matchingTabCount > 0
                                            ? ("Showing " + win.matchingTabCount + " matching section(s) for \"" + win.searchQuery.trim() + "\"")
                                            : ("No shell settings matching \"" + win.searchQuery.trim() + "\"")
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontSans
                                        font.pixelSize: 12
                                    }
                                }

                                Item { Layout.fillWidth: true }

                                Rectangle {
                                    Layout.preferredWidth: clearAllTxt.implicitWidth + 22
                                    Layout.preferredHeight: 30
                                    radius: 15
                                    color: Theme.surfaceContainerHigh
                                    Text {
                                        id: clearAllTxt
                                        anchors.centerIn: parent
                                        text: "Clear"
                                        color: Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 11
                                        font.weight: Font.Medium
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: {
                                            Core.playSound("settingsButton", 0);
                                            sidebarSearchInput.text = "";
                                        }
                                    }
                                }
                            }

                            GeneralTab {
                                id: tabGeneral
                                visible: win.searching ? (win._matchedTabIds.indexOf("general") !== -1) : (win.activeTab === "general")
                                Layout.fillWidth: true
                            }

                            AppearanceTab {
                                id: tabAppearance
                                visible: win.searching ? (win._matchedTabIds.indexOf("appearance") !== -1) : (win.activeTab === "appearance")
                                Layout.fillWidth: true
                            }

                            FeaturesTab {
                                id: tabFeatures
                                visible: win.searching ? (win._matchedTabIds.indexOf("features") !== -1) : (win.activeTab === "features")
                                Layout.fillWidth: true
                                onOpenTab: tabId => win.selectTab(tabId)
                            }

                            BarTab {
                                id: tabBar
                                visible: win.searching ? (win._matchedTabIds.indexOf("bar") !== -1) : (win.activeTab === "bar")
                                Layout.fillWidth: true
                            }

                            DockTab {
                                id: tabDock
                                visible: win.searching ? (win._matchedTabIds.indexOf("dock") !== -1) : (win.activeTab === "dock")
                                Layout.fillWidth: true
                            }

                            WallpapersTab {
                                id: tabWallpapers
                                visible: win.searching ? (win._matchedTabIds.indexOf("wallpapers") !== -1) : (win.activeTab === "wallpapers")
                                Layout.fillWidth: true
                                onOpenPicker: win.requestOpenOverlay("wallpapers")
                            }

                            TemplatesTab {
                                id: tabTemplates
                                hideDividers: win.searching
                                visible: win.searching ? (win._matchedTabIds.indexOf("templates") !== -1) : (win.activeTab === "templates")
                                Layout.fillWidth: true
                                onOpenWallpapers: win.requestOpenOverlay("wallpapers")
                            }

                            NightLightTab {
                                id: tabNightLight
                                visible: win.searching ? (win._matchedTabIds.indexOf("nightLight") !== -1) : (win.activeTab === "nightLight")
                                Layout.fillWidth: true
                            }

                            SoundsTab {
                                id: tabSounds
                                visible: win.searching ? (win._matchedTabIds.indexOf("sounds") !== -1) : (win.activeTab === "sounds")
                                Layout.fillWidth: true
                            }

                            ScreenshotsTab {
                                id: tabScreenshots
                                visible: win.searching ? (win._matchedTabIds.indexOf("screenshots") !== -1) : (win.activeTab === "screenshots")
                                Layout.fillWidth: true
                                onStartCapture: mode => win.requestCapture(mode)
                                onOpenKeybinds: query => {
                                    win.selectTab("compositor");
                                    compositorTab.clearSearch();
                                    compositorTab.switchSubTab("binds");
                                    compositorTab.setBindQuery(query);
                                }
                            }

                            PowerTab {
                                id: tabPower
                                visible: win.searching ? (win._matchedTabIds.indexOf("power") !== -1) : (win.activeTab === "power")
                                Layout.fillWidth: true
                            }

                            DisplaysTab {
                                id: tabDisplays
                                visible: win.searching ? (win._matchedTabIds.indexOf("displays") !== -1) : (win.activeTab === "displays")
                                Layout.fillWidth: true
                            }

                            PluginsTab {
                                id: tabPlugins
                                visible: win.searching ? (win._matchedTabIds.indexOf("plugins") !== -1) : (win.activeTab === "plugins")
                                Layout.fillWidth: true
                            }

                            CompositorTab {
                                id: compositorTab
                                visible: !win.searching && win.activeTab === "compositor"
                                Layout.fillWidth: true
                            }

                            SystemTab {
                                id: tabSystem
                                visible: win.searching ? (win._matchedTabIds.indexOf("system") !== -1) : (win.activeTab === "system")
                                Layout.fillWidth: true
                                onOpenSysMon: win.requestOpenQsPage("sysmon")
                            }

                            Rectangle {
                                id: emptyShellSearch
                                readonly property bool shown: win.searching && win.matchingTabCount === 0
                                visible: opacity > 0.01
                                opacity: shown ? 1.0 : 0.0
                                scale: shown ? 1.0 : 0.94
                                transform: Translate {
                                    y: emptyShellSearch.shown ? 0 : 8
                                    Behavior on y { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.2 } }
                                }
                                Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.002 } }
                                Layout.fillWidth: true
                                Layout.preferredHeight: shown ? 120 : 0
                                radius: 18
                                color: Theme.surfaceContainerLow
                                border.width: 1
                                border.color: Theme.alpha(Theme.outlineVariant, 0.35)
                                Column {
                                    anchors.centerIn: parent
                                    spacing: 6
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: "󰍉"
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 22
                                    }
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: "No matching settings found"
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontSans
                                        font.pixelSize: 12
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
