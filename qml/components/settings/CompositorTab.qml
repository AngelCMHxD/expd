import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: root
    spacing: 14

    property string activeSubTab: "layout"
    property string displayedSubTab: "layout"
    property int subTabSlideDir: 1
    property string searchQuery: ""
    readonly property string normalizedQuery: searchQuery.trim().toLowerCase()
    readonly property bool searching: normalizedQuery.length > 0
    property bool searchAnimEnabled: false
    readonly property bool animateSearch: searching || searchAnimEnabled
    property bool hasSearchResults: true
    property int _searchRev: 0
    property bool recordingKeys: false
    property bool draggingMonitor: false
    property string expandedModeOut: ""
    property string statusMsg: ""
    property bool statusIsError: false

    // Keybind editor state
    property string bindQuery: ""
    property bool bindEditorOpen: false
    property string editingOldKey: ""
    property string editingKey: ""
    property string editingAction: ""
    property bool editingRepeat: true
    property bool editingLocked: false
    property bool editingInhibited: false

    // Autostart editor state
    property int editingAutostartIdx: -1

    readonly property var cfg: Core.compositor || ({})
    readonly property var caps: (cfg && cfg.capabilities) ? cfg.capabilities : ({})
    readonly property bool isLabwc: Boolean(caps.isLabwc)
    readonly property bool isUmbriel: caps.isUmbriel !== undefined ? Boolean(caps.isUmbriel) : !isLabwc
    readonly property bool supportsBindFlags: caps.supportsBindFlags !== undefined ? Boolean(caps.supportsBindFlags) : !isLabwc
    readonly property bool supportsXkbEnv: Boolean(caps.supportsXkbEnv)
    readonly property bool supportsDesktopCount: Boolean(caps.supportsDesktopCount)
    readonly property string compName: cfg.compositorName ? String(cfg.compositorName) : "Compositor"
    readonly property string configPath: cfg.configPath ? String(cfg.configPath) : ""
    readonly property var outputsList: (cfg.outputs && cfg.outputs.length !== undefined) ? cfg.outputs : []
    readonly property var keybindsList: (cfg.keybinds && cfg.keybinds.length !== undefined) ? cfg.keybinds : []

    readonly property var allSubTabs: [
        { id: "layout",     label: "Layout" },
        { id: "looks",      label: "Appearance" },
        { id: "effects",    label: "Effects" },
        { id: "overview",   label: "Overview" },
        { id: "input",      label: "Input" },
        { id: "binds",      label: "Keybinds" },
        { id: "outputs",    label: "Displays" },
        { id: "system",     label: "System" }
    ]

    readonly property var subTabs: {
        const allowed = (caps && caps.subTabs && caps.subTabs.length > 0) ? caps.subTabs : null;
        if (!allowed) return allSubTabs;
        const set = {};
        for (let i = 0; i < allowed.length; i++) set[String(allowed[i])] = true;
        return allSubTabs.filter(t => Boolean(set[t.id]));
    }

    function hasSubTab(id) {
        for (let i = 0; i < subTabs.length; i++) {
            if (subTabs[i].id === id) return true;
        }
        return false;
    }

    function ensureValidSubTab() {
        if (subTabs.length > 0 && !hasSubTab(activeSubTab)) {
            activeSubTab = subTabs[0].id;
            displayedSubTab = subTabs[0].id;
        }
    }

    onSubTabsChanged: ensureValidSubTab()

    readonly property var searchSynonyms: ({
        "gap":          ["spacing", "margin", "padding", "gaps"],
        "spacing":      ["gap", "margin", "padding"],
        "margin":       ["gap", "spacing", "padding", "strut"],
        "blur":         ["frost", "frosted", "glass", "acrylic", "transparency"],
        "opacity":      ["transparency", "alpha", "translucent", "dim"],
        "border":       ["outline", "frame", "stroke", "edge"],
        "corner":       ["radius", "round", "rounded", "rounding"],
        "radius":       ["corner", "round", "rounded"],
        "shadow":       ["elevation", "drop", "softness", "offset"],
        "animation":    ["anim", "motion", "speed", "duration", "physics", "transition"],
        "anim":         ["animation", "motion", "speed", "duration"],
        "cursor":       ["pointer", "mouse", "size", "hardware"],
        "mouse":        ["cursor", "pointer", "sensitivity", "accel", "scroll", "focus"],
        "touchpad":     ["trackpad", "tap", "natural", "scroll", "click"],
        "trackpad":     ["touchpad", "tap", "natural", "scroll"],
        "keyboard":     ["repeat", "numlock", "layout", "delay", "rate"],
        "monitor":      ["display", "screen", "output", "mode", "scale", "vrr", "hdr"],
        "display":      ["monitor", "screen", "output", "mode", "scale", "vrr", "hdr"],
        "output":       ["monitor", "display", "screen", "scale", "vrr"],
        "hz":           ["mode", "refresh", "vrr", "fps"],
        "freesync":     ["vrr", "adaptive", "sync"],
        "keybind":      ["shortcut", "hotkey", "bind", "key"],
        "shortcut":     ["keybind", "hotkey", "bind"],
        "autostart":    ["startup", "boot", "launch", "command"],
        "focus":        ["hover", "sloppy", "follows", "raise"],
        "overview":     ["workspace", "hot", "corner", "zoom", "spread"],
        "workspace":    ["window", "empty", "new", "auto", "open"],
        "tiling":       ["layout", "scrolling", "dwindle", "master", "stacking"]
    })

    function escapeHtml(s) {
        return String(s || "")
            .replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;");
    }

    function fuzzySubseqIndices(text, token) {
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
        // Only run subsequence fuzzy match for tokens >= 2 chars to reduce noise
        if (tok.length < 2) return null;
        const idxs = [];
        let ti = 0;
        let maxGap = 0;
        let lastPos = -1;
        for (let si = 0; si < low.length && ti < tok.length; si++) {
            if (low[si] === tok[ti]) {
                if (lastPos !== -1) {
                    const gap = si - lastPos - 1;
                    if (gap > maxGap) maxGap = gap;
                }
                idxs.push(si);
                lastPos = si;
                ti++;
            }
        }
        if (ti < tok.length) return null;
        // Reject wildly scattered matches (span > 4x token length + 4)
        const span = idxs[idxs.length - 1] - idxs[0] + 1;
        if (span > Math.max(10, tok.length * 4 + 4)) return null;
        return idxs;
    }

    function highlightText(raw) {
        const s = String(raw || "");
        if (!searching || !s) return escapeHtml(s);
        const tokens = normalizedQuery.split(/\s+/).filter(t => t.length > 0);
        if (tokens.length === 0) return escapeHtml(s);

        const marked = new Array(s.length);
        for (let i = 0; i < s.length; i++) marked[i] = false;
        let anyHit = false;
        for (let t = 0; t < tokens.length; t++) {
            const idxs = fuzzySubseqIndices(s, tokens[t]);
            if (idxs) {
                anyHit = true;
                for (let k = 0; k < idxs.length; k++) marked[idxs[k]] = true;
            }
        }
        if (!anyHit) return escapeHtml(s);

        const colorHex = Theme.primary.toString();
        let out = "";
        let i = 0;
        while (i < s.length) {
            if (marked[i]) {
                let j = i;
                while (j < s.length && marked[j]) j++;
                out += "<font color=\"" + colorHex + "\"><b>" + escapeHtml(s.slice(i, j)) + "</b></font>";
                i = j;
            } else {
                let j = i;
                while (j < s.length && !marked[j]) j++;
                out += escapeHtml(s.slice(i, j));
                i = j;
            }
        }
        return out;
    }

    function matchesSearch(haystack) {
        if (!searching) return true;
        const text = String(haystack || "").toLowerCase();
        const tokens = normalizedQuery.split(/\s+/);
        for (let i = 0; i < tokens.length; i++) {
            const tok = tokens[i];
            if (!tok) continue;
            if (fuzzySubseqIndices(text, tok) !== null) continue;
            let synHit = false;
            const directSyns = searchSynonyms[tok];
            if (directSyns && directSyns.length !== undefined) {
                for (let j = 0; j < directSyns.length; j++) {
                    if (text.indexOf(directSyns[j]) !== -1) { synHit = true; break; }
                }
            }
            if (!synHit && tok.length >= 3) {
                for (const k in searchSynonyms) {
                    if (k.indexOf(tok) === 0) {
                        const list = searchSynonyms[k];
                        for (let j = 0; j < list.length; j++) {
                            if (text.indexOf(list[j]) !== -1) { synHit = true; break; }
                        }
                        if (synHit) break;
                    }
                }
            }
            if (!synHit) return false;
        }
        return true;
    }

    function collectSearchText(item) {
        if (!item) return "";
        const parts = [];
        function walk(node, depth) {
            if (!node || depth > 5) return;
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

    function groupHasMatch(groupCol) {
        void(root._searchRev);
        if (!groupCol || !groupCol.children) return false;
        for (let i = 0; i < groupCol.children.length; i++) {
            const c = groupCol.children[i];
            if (c && c.isCompCard && c.baseVisible && c.searchMatch) return true;
        }
        return false;
    }

    function refreshSearchStatus() {
        if (!searching) {
            hasSearchResults = true;
            return;
        }
        let any = false;
        const groups = subPageHost.children;
        for (let i = 0; i < groups.length; i++) {
            const g = groups[i];
            if (!g || g === emptyUmbSearch) continue;
            if (groupHasMatch(g)) {
                any = true;
                break;
            }
        }
        hasSearchResults = any;
    }

    Timer {
        id: searchAnimHoldTimer
        interval: 340
        repeat: false
        onTriggered: root.searchAnimEnabled = false
    }

    onNormalizedQueryChanged: {
        searchAnimEnabled = true;
        searchAnimHoldTimer.restart();
        _searchRev += 1;
        Qt.callLater(refreshSearchStatus);
    }

    function clearSearch() {
        umbSearchInput.text = "";
        searchQuery = "";
    }

    function setBindQuery(q) {
        bindQuery = String(q || "");
        if (bindSearch && bindSearch.text !== bindQuery) {
            bindSearch.text = bindQuery;
        }
    }

    function switchSubTab(nextId) {
        if (nextId === activeSubTab) return;
        let oldIdx = 0;
        let newIdx = 0;
        for (let i = 0; i < subTabs.length; i++) {
            if (subTabs[i].id === activeSubTab) oldIdx = i;
            if (subTabs[i].id === nextId) newIdx = i;
        }
        subTabSlideDir = newIdx >= oldIdx ? 1 : -1;
        activeSubTab = nextId;
        subPageSwitchAnim.restart();
    }

    function val(sec, key, fallback) {
        const s = cfg ? cfg[sec] : null;
        return (s && s[key] !== undefined && s[key] !== null) ? s[key] : fallback;
    }

    function sendPatch(payload) {
        statusMsg = "";
        statusIsError = false;
        Core.dispatch("compositor.patch", payload);
    }

    function setKey(section, key, value) {
        sendPatch({ section: section, key: key, value: value });
    }

    function effectOptions(kind) {
        const avail = cfg.available_effects || {};
        const arr = (avail[kind] && avail[kind].length !== undefined) ? avail[kind] : [];
        const out = [{ id: "", label: "None" }];
        for (let i = 0; i < arr.length; i++) {
            out.push({ id: String(arr[i]), label: String(arr[i]) });
        }
        return out;
    }

    function openBindEditor(item) {
        bindEditorOpen = true;
        recordingKeys = false;
        if (item) {
            editingOldKey = String(item.key || "");
            editingKey = String(item.key || "");
            editingAction = String(item.action || "");
            editingRepeat = item.repeat !== undefined ? Boolean(item.repeat) : true;
            editingLocked = Boolean(item.allow_when_locked);
            editingInhibited = Boolean(item.allow_when_inhibited);
        } else {
            editingOldKey = "";
            editingKey = "";
            editingAction = "";
            editingRepeat = true;
            editingLocked = false;
            editingInhibited = false;
        }
        bindKeyRecorder.combo = editingKey;
        bindActionInput.text = editingAction;
    }

    function filteredKeybinds() {
        const q = bindQuery.trim().toLowerCase();
        if (!q) return keybindsList;
        const out = [];
        for (let i = 0; i < keybindsList.length; i++) {
            const b = keybindsList[i];
            const hay = (String(b.key || "") + " " + String(b.action || "")).toLowerCase();
            if (hay.indexOf(q) !== -1) out.push(b);
        }
        return out;
    }

    Timer {
        id: statusClearTimer
        interval: 2600
        onTriggered: {
            if (!root.statusIsError) root.statusMsg = "";
        }
    }

    Connections {
        target: Core
        function onCompositorChanged() {
            const c = Core.compositor || {};
            if (c.ok === false && c.error) {
                root.statusIsError = true;
                root.statusMsg = String(c.error);
                statusClearTimer.stop();
            } else if (c.saved === true) {
                root.statusIsError = false;
                root.statusMsg = "Saved & reloaded";
                statusClearTimer.restart();
            }
        }
    }

    onVisibleChanged: {
        if (visible) {
            Core.dispatch("compositor.read", {});
        } else {
            recordingKeys = false;
            editingAutostartIdx = -1;
        }
    }

    Component.onCompleted: {
        ensureValidSubTab();
        if (visible) Core.dispatch("compositor.read", {});
    }

    // ── Reusable Primitives ──
    component SettingCard: Rectangle {
        id: scard
        default property alias body: col.data
        property string title: ""
        property bool baseVisible: true
        readonly property bool isCompCard: true
        readonly property bool searchMatch: {
            void(root._searchRev);
            if (!root.searching) return true;
            let hasRows = false;
            let anyRow = false;
            const kids = col.children || [];
            for (let i = 0; i < kids.length; i++) {
                const k = kids[i];
                if (k && k.isCompRow) {
                    hasRows = true;
                    if (k.rowMatches) {
                        anyRow = true;
                        break;
                    }
                }
            }
            if (hasRows) return anyRow;
            return root.matchesSearch(root.collectSearchText(scard));
        }
        readonly property bool shown: baseVisible && searchMatch
        visible: root.animateSearch ? (opacity > 0.01 || Layout.preferredHeight > 0.5) : shown
        opacity: shown ? 1.0 : 0.0
        scale: shown ? 1.0 : 0.97
        clip: root.animateSearch && opacity < 0.99
        Layout.fillWidth: true
        Layout.minimumHeight: 0
        Layout.preferredHeight: shown ? (col.implicitHeight + 28) : 0
        radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1
        border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28

        Behavior on opacity { enabled: root.animateSearch; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        Behavior on scale { enabled: root.animateSearch; NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
        Behavior on Layout.preferredHeight { enabled: root.animateSearch; NumberAnimation { duration: 170; easing.type: Easing.OutCubic } }

        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14
            spacing: 10

            Text {
                visible: title.length > 0
                textFormat: Text.StyledText
                text: root.highlightText(title)
                color: Theme.primary
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
                Layout.bottomMargin: 2
            }
        }
    }

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        signal toggled(bool next)

        Layout.preferredWidth: 44
        Layout.preferredHeight: 24
        radius: 12
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Rectangle {
            width: 18
            height: 18
            radius: 9
            y: 3
            x: tp.checked ? 23 : 3
            color: tp.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                const next = !tp.checked;
                tp.toggled(next);
                Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
            }
        }
    }

    component ToggleRow: RowLayout {
        id: tr
        property string label: ""
        property string subtitle: ""
        property bool checked: false
        readonly property bool isCompRow: true
        readonly property bool rowMatches: {
            void(root._searchRev);
            return !root.searching || root.matchesSearch(tr.label + " " + tr.subtitle);
        }
        visible: rowMatches
        opacity: rowMatches ? 1.0 : 0.0
        Behavior on opacity { enabled: root.animateSearch; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        signal toggled(bool next)
        Layout.fillWidth: true
        spacing: 12

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1
            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                textFormat: Text.StyledText
                text: root.highlightText(tr.label)
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.Medium
            }
            Text {
                visible: tr.subtitle.length > 0
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                textFormat: Text.StyledText
                text: root.highlightText(tr.subtitle)
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
        }

        TogglePill {
            checked: tr.checked
            onToggled: v => tr.toggled(v)
        }
    }

    component SegRow: ColumnLayout {
        id: sr
        property string label: ""
        property var options: []
        property string currentValue: ""
        readonly property bool isCompRow: true
        readonly property bool rowMatches: {
            void(root._searchRev);
            if (!root.searching) return true;
            let text = sr.label;
            if (sr.options && sr.options.length !== undefined) {
                for (let i = 0; i < sr.options.length; i++) {
                    const o = sr.options[i];
                    if (typeof o === "string") text += " " + o;
                    else if (o && o.label) text += " " + o.label;
                }
            }
            return root.matchesSearch(text);
        }
        visible: rowMatches
        opacity: rowMatches ? 1.0 : 0.0
        Behavior on opacity { enabled: root.animateSearch; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        signal selected(string value)
        Layout.fillWidth: true
        spacing: 6

        Text {
            textFormat: Text.StyledText
            text: root.highlightText(sr.label)
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.Medium
        }

        Flow {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: sr.options
                delegate: Rectangle {
                    required property var modelData
                    readonly property string optId: (typeof modelData === "object" && modelData !== null) ? String(modelData.id) : String(modelData)
                    readonly property string optLabel: (typeof modelData === "object" && modelData !== null) ? String(modelData.label) : String(modelData)
                    readonly property bool active: sr.currentValue === optId

                    height: 28
                    width: Math.max(46, segTxt.implicitWidth + 20)
                    radius: 14
                    color: active ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    border.width: active ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.45)
                    scale: segM.pressed ? 0.94 : 1.0
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping; epsilon: 0.002 } }

                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        visible: !active
                        color: Theme.alpha(Theme.fgSurface, 0.08)
                        opacity: segM.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
                    }

                    Text {
                        id: segTxt
                        anchors.centerIn: parent
                        text: optLabel
                        color: active ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: active ? Font.DemiBold : Font.Medium
                    }

                    MouseArea {
                        id: segM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (optId !== sr.currentValue) sr.selected(optId);
                        }
                    }
                }
            }
        }
    }

    component StepperRow: RowLayout {
        id: st
        property string label: ""
        property real value: 0
        property real step: 1
        property real fineStep: 0
        property real coarseStep: 0
        property real minVal: 0
        property real maxVal: 100
        property int decimals: 0
        property string suffix: ""
        readonly property bool isCompRow: true
        readonly property bool rowMatches: {
            void(root._searchRev);
            return !root.searching || root.matchesSearch(st.label + " " + st.suffix);
        }
        visible: rowMatches
        opacity: rowMatches ? 1.0 : 0.0
        Behavior on opacity { enabled: root.animateSearch; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        signal valueChangedRequest(real nextVal)
        Layout.fillWidth: true
        spacing: 10

        readonly property bool btnHovered: minusM.containsMouse || plusM.containsMouse
        property bool showHint: false

        Timer {
            id: hintDelayTimer
            interval: 500
            repeat: false
            onTriggered: {
                if (st.btnHovered) st.showHint = true;
            }
        }

        onBtnHoveredChanged: {
            if (btnHovered) {
                hintDelayTimer.restart();
            } else {
                hintDelayTimer.stop();
                showHint = false;
            }
        }

        function effectiveStep(modifiers) {
            if (modifiers & Qt.ShiftModifier) {
                if (st.fineStep > 0) return st.fineStep;
                if (st.decimals === 0) return 1;
                const minUnit = Math.pow(10, -st.decimals);
                return Math.max(minUnit, Number((st.step / 5).toFixed(st.decimals)));
            }
            if (modifiers & Qt.ControlModifier) {
                if (st.coarseStep > 0) return st.coarseStep;
                return Number((st.step * 5).toFixed(st.decimals));
            }
            return st.step;
        }

        function nudge(dir, modifiers) {
            const delta = st.effectiveStep(modifiers) * dir;
            const raw = st.value + delta;
            const clamped = Math.max(st.minVal, Math.min(st.maxVal, raw));
            const next = Number(clamped.toFixed(st.decimals));
            if (next !== st.value) st.valueChangedRequest(next);
        }

        Text {
            Layout.fillWidth: true
            elide: Text.ElideRight
            textFormat: Text.StyledText
            text: root.highlightText(st.label)
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.Medium
        }

        Item {
            Layout.preferredWidth: stepperCtrlRow.implicitWidth
            Layout.preferredHeight: 28

            // Hover hint pill after 3s on - / + buttons
            Rectangle {
                id: stepHintPopup
                z: 40
                visible: opacity > 0.01
                opacity: st.showHint ? 1.0 : 0.0
                scale: st.showHint ? 1.0 : 0.94
                anchors.bottom: parent.top
                anchors.bottomMargin: 6
                anchors.right: parent.right
                width: hintTxt.implicitWidth + 18
                height: 24
                radius: 12
                color: Theme.surfaceContainerHighest
                border.width: 1
                border.color: Theme.alpha(Theme.outlineVariant, 0.45)
                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.002 } }

                Text {
                    id: hintTxt
                    anchors.centerIn: parent
                    text: "Shift: ±" + st.effectiveStep(Qt.ShiftModifier) + st.suffix
                        + "  ·  Ctrl: ±" + st.effectiveStep(Qt.ControlModifier) + st.suffix
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
            }

            Row {
                id: stepperCtrlRow
                anchors.fill: parent
                spacing: 10

                Rectangle {
                    width: 28
                    height: 28
                    radius: 14
                    color: Theme.surfaceContainerHigh
                    scale: minusM.pressed ? 0.90 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping; epsilon: 0.002 } }
                    Rectangle {
                        anchors.fill: parent; radius: 14
                        color: Theme.alpha(Theme.fgSurface, 0.08)
                        opacity: minusM.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }
                    Text { anchors.centerIn: parent; text: "−"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                    MouseArea {
                        id: minusM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: mouse => st.nudge(-1, mouse.modifiers)
                    }
                }

                Text {
                    width: 56
                    height: 28
                    verticalAlignment: Text.AlignVCenter
                    horizontalAlignment: Text.AlignHCenter
                    text: Number(st.value).toFixed(st.decimals) + st.suffix
                    color: Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                }

                Rectangle {
                    width: 28
                    height: 28
                    radius: 14
                    color: Theme.surfaceContainerHigh
                    scale: plusM.pressed ? 0.90 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping; epsilon: 0.002 } }
                    Rectangle {
                        anchors.fill: parent; radius: 14
                        color: Theme.alpha(Theme.fgSurface, 0.08)
                        opacity: plusM.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }
                    Text { anchors.centerIn: parent; text: "+"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                    MouseArea {
                        id: plusM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: mouse => st.nudge(1, mouse.modifiers)
                    }
                }
            }
        }
    }

    // ── Header ──
    RowLayout {
        Layout.fillWidth: true
        spacing: 12

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text {
                text: root.compName
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 22
                font.weight: Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                elide: Text.ElideMiddle
                text: root.configPath.length > 0 ? root.configPath : "Compositor layout, effects, keybinds, and displays"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 12
            }
        }

        Rectangle {
            id: okPill
            readonly property bool shown: root.statusMsg.length > 0 && !root.statusIsError
            visible: opacity > 0.01
            opacity: shown ? 1.0 : 0.0
            scale: shown ? 1.0 : 0.92
            Layout.preferredHeight: 28
            Layout.preferredWidth: shown ? Math.min(220, statusTxt.implicitWidth + 22) : 0
            radius: 14
            color: Theme.primaryContainer
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.002 } }

            Text {
                id: statusTxt
                anchors.centerIn: parent
                width: Math.min(198, implicitWidth)
                elide: Text.ElideRight
                text: root.statusMsg
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
        }

        Rectangle {
            Layout.preferredWidth: openTxt.implicitWidth + 20
            Layout.preferredHeight: 32
            radius: 16
            color: Theme.surfaceContainerHigh
            scale: openM.pressed ? 0.95 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping; epsilon: 0.002 } }

            Rectangle {
                anchors.fill: parent
                radius: 16
                color: Theme.alpha(Theme.fgSurface, 0.08)
                opacity: openM.containsMouse ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
            }

            Text {
                id: openTxt
                anchors.centerIn: parent
                text: "Open config"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }

            MouseArea {
                id: openM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Core.dispatch("compositor.openConfig", {})
            }
        }
    }

    // ── Error banner (wraps cleanly for multi-line TOML/validation errors) ──
    Rectangle {
        id: errBanner
        readonly property bool shown: root.statusMsg.length > 0 && root.statusIsError
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        Layout.fillWidth: true
        Layout.preferredHeight: shown ? (errBannerRow.implicitHeight + 20) : 0
        implicitHeight: errBannerRow.implicitHeight + 20
        clip: true
        radius: 14
        color: Theme.error
        border.width: 1
        border.color: Theme.alpha(Theme.fgError, 0.25)
        Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
        Behavior on Layout.preferredHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }

        RowLayout {
            id: errBannerRow
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: 14
            anchors.rightMargin: 10
            spacing: 10

            Text {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: root.statusMsg
                color: Theme.fgError
                font.family: Theme.fontMono
                font.pixelSize: 11
            }

            Rectangle {
                Layout.preferredWidth: 24
                Layout.preferredHeight: 24
                radius: 12
                color: Theme.alpha(Theme.fgError, 0.14)
                Text {
                    anchors.centerIn: parent
                    text: "󰅖"
                    color: Theme.fgError
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.statusMsg = "";
                        root.statusIsError = false;
                    }
                }
            }
        }
    }

    // ── Independent Umbriel search bar + collapsible sub-tab bar ──
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 0

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 36
        radius: 18
        color: Theme.surfaceContainerHigh
        border.width: umbSearchInput.activeFocus ? 1.5 : 1
        border.color: umbSearchInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.38)
        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 10
            spacing: 8

            Text {
                text: "󰍉"
                color: umbSearchInput.activeFocus ? Theme.primary : Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 13
            }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                Text {
                    anchors.fill: parent
                    verticalAlignment: Text.AlignVCenter
                    visible: umbSearchInput.text.length === 0
                    text: "Search " + root.compName + " settings…"
                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.72)
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                }

                TextInput {
                    id: umbSearchInput
                    anchors.fill: parent
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    selectByMouse: true
                    clip: true
                    onTextChanged: root.searchQuery = text
                    Keys.onEscapePressed: event => {
                        if (text.length > 0) {
                            text = "";
                            event.accepted = true;
                        }
                    }
                }
            }

            Rectangle {
                readonly property bool shown: umbSearchInput.text.length > 0
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                scale: shown ? 1.0 : 0.7
                Layout.preferredWidth: 20
                Layout.preferredHeight: 20
                radius: 10
                color: clearUmbM.containsMouse ? Theme.alpha(Theme.fgSurface, 0.14) : "transparent"
                Behavior on opacity { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.002 } }
                Text { anchors.centerIn: parent; text: "×"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 13 }
                MouseArea {
                    id: clearUmbM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        umbSearchInput.text = "";
                        umbSearchInput.forceActiveFocus();
                    }
                }
            }
        }
    }

    // ── Sub-tab pill bar with spring-gliding active pill ──
    Flickable {
        id: subTabFlick
        enabled: !root.searching
        opacity: root.searching ? 0.0 : 1.0
        Layout.fillWidth: true
        Layout.topMargin: root.searching ? 0 : 12
        Layout.minimumHeight: 0
        Layout.preferredHeight: root.searching ? 0 : 34
        Layout.maximumHeight: Layout.preferredHeight
        contentWidth: subTabTrack.implicitWidth
        contentHeight: height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
        Behavior on Layout.topMargin { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        Behavior on Layout.preferredHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }

        Item {
            id: subTabTrack
            implicitWidth: subTabRow.implicitWidth
            width: implicitWidth
            height: 32

            readonly property int activeIndex: {
                for (let i = 0; i < root.subTabs.length; i++) {
                    if (root.subTabs[i].id === root.activeSubTab) return i;
                }
                return 0;
            }
            readonly property var activePillItem: subTabRep.count > activeIndex ? subTabRep.itemAt(activeIndex) : null

            // Layer 0: inactive pill backgrounds (always behind the gliding active pill)
            Row {
                z: 0
                y: 1
                spacing: 6

                Repeater {
                    model: root.subTabs
                    delegate: Rectangle {
                        required property var modelData
                        required property int index
                        readonly property var refItem: subTabRep.count > index ? subTabRep.itemAt(index) : null
                        height: 30
                        width: refItem ? refItem.width : 64
                        radius: 15
                        color: Theme.surfaceContainerHigh
                    }
                }
            }

            // Layer 1: spring-gliding colorful active pill
            Rectangle {
                id: glidingSubPill
                z: 1
                visible: subTabTrack.activePillItem !== null
                x: subTabTrack.activePillItem ? subTabTrack.activePillItem.x : 0
                y: 1
                width: subTabTrack.activePillItem ? subTabTrack.activePillItem.width : 64
                height: 30
                radius: 15
                color: Theme.primary

                Behavior on x { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.4 } }
                Behavior on width { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.4 } }
            }

            // Layer 2: transparent interactive labels & hover overlay
            Row {
                id: subTabRow
                z: 2
                y: 1
                spacing: 6

                Repeater {
                    id: subTabRep
                    model: root.subTabs
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool sel: root.activeSubTab === modelData.id
                        height: 30
                        width: stTxt.implicitWidth + 22
                        radius: 15
                        color: "transparent"
                        scale: stM.pressed ? 0.94 : 1.0
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping; epsilon: 0.002 } }

                        Rectangle {
                            anchors.fill: parent
                            radius: 15
                            visible: !sel
                            color: Theme.alpha(Theme.fgSurface, 0.08)
                            opacity: stM.containsMouse ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                        }

                        Text {
                            id: stTxt
                            anchors.centerIn: parent
                            text: modelData.label
                            color: sel ? Theme.fgPrimary : Theme.fgSurface
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: sel ? Font.DemiBold : Font.Medium
                        }

                        MouseArea {
                            id: stM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.switchSubTab(modelData.id)
                        }
                    }
                }
            }
        }
    }
    }

    SequentialAnimation {
        id: subPageSwitchAnim
        ParallelAnimation {
            NumberAnimation { target: subPageHost; property: "opacity"; to: 0.0; duration: 85; easing.type: Easing.InCubic }
            NumberAnimation { target: subPageSlide; property: "x"; to: -root.subTabSlideDir * 16; duration: 85; easing.type: Easing.InCubic }
        }
        ScriptAction {
            script: {
                root.displayedSubTab = root.activeSubTab;
                subPageSlide.x = root.subTabSlideDir * 20;
            }
        }
        ParallelAnimation {
            NumberAnimation { target: subPageHost; property: "opacity"; to: 1.0; duration: 170; easing.type: Easing.OutCubic }
            SpringAnimation { target: subPageSlide; property: "x"; to: 0; spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.3 }
        }
    }

    // ── Animated sub-page container ──
    ColumnLayout {
        id: subPageHost
        Layout.fillWidth: true
        spacing: 12
        transform: Translate { id: subPageSlide; x: 0 }

    // ── LAYOUT ──
    ColumnLayout {
        id: grpLayout
        visible: root.hasSubTab("layout") && (root.searching ? root.groupHasMatch(grpLayout) : (root.displayedSubTab === "layout"))
        Layout.fillWidth: true
        spacing: 12

        SettingCard {
            title: "General Layout"
            SegRow {
                label: "Default layout mode"
                options: ["scrolling", "dwindle", "master", "stacking"]
                currentValue: root.val("layout", "mode", "scrolling")
                onSelected: v => root.setKey("layout", "mode", v)
            }
            StepperRow {
                label: "Window gap"
                value: root.val("layout", "gap", 8)
                step: 2; minVal: 0; maxVal: 100; suffix: " px"
                onValueChangedRequest: v => root.setKey("layout", "gap", Math.round(v))
            }
            SegRow {
                label: "Client maximize button"
                options: [{ id: "column", label: "Column" }, { id: "edges", label: "Edges" }]
                currentValue: root.val("layout", "client_maximize", "column")
                onSelected: v => root.setKey("layout", "client_maximize", v)
            }
            ToggleRow {
                visible: root.isUmbriel && rowMatches
                label: "Open new windows in empty workspace"
                subtitle: "Automatically move newly opened tiled windows to a fresh empty workspace on the same monitor"
                checked: Boolean(Core.config && Core.config.openWindowsInNewWorkspace)
                onToggled: v => Core.dispatch("config.set", { openWindowsInNewWorkspace: v })
            }
        }

        SettingCard {
            title: "Scrolling Layout"
            StepperRow {
                label: "Default column width"
                value: root.val("layout", "default_extent_fraction", 0.5)
                step: 0.05; minVal: 0.1; maxVal: 4.0; decimals: 2
                onValueChangedRequest: v => root.setKey("layout.scrolling", "default_extent_fraction", v)
            }
            SegRow {
                label: "Center focused column"
                options: ["never", "always", "on_overflow"]
                currentValue: root.val("layout", "center_focused", "never")
                onSelected: v => root.setKey("layout.scrolling", "center_focused", v)
            }
            ToggleRow {
                label: "Center underfull strip"
                checked: root.val("layout", "center_underfull_strip", true)
                onToggled: v => root.setKey("layout.scrolling", "center_underfull_strip", v)
            }
            ToggleRow {
                label: "Center on overview select"
                checked: root.val("layout", "center_on_overview_select", false)
                onToggled: v => root.setKey("layout.scrolling", "center_on_overview_select", v)
            }
            StepperRow {
                label: "Wheel scroll step"
                value: root.val("layout", "scroll_step", 60)
                step: 10; minVal: 10; maxVal: 400; suffix: " px"
                onValueChangedRequest: v => root.setKey("layout.scrolling", "scroll_step", Math.round(v))
            }
        }

        SettingCard {
            title: "Master, Dwindle & Stacking"
            SegRow {
                label: "Master position"
                options: ["left", "right", "center"]
                currentValue: root.val("layout", "master_position", "left")
                onSelected: v => root.setKey("layout.master", "position", v)
            }
            StepperRow {
                label: "Master width fraction"
                value: root.val("layout", "master_width", 0.55)
                step: 0.05; minVal: 0.1; maxVal: 0.9; decimals: 2
                onValueChangedRequest: v => root.setKey("layout.master", "default_width_fraction", v)
            }
            ToggleRow {
                label: "New window becomes master"
                checked: root.val("layout", "master_new_becomes_master", false)
                onToggled: v => root.setKey("layout.master", "new_becomes_master", v)
            }
            ToggleRow {
                label: "Dwindle preserve split"
                checked: root.val("layout", "dwindle_preserve_split", false)
                onToggled: v => root.setKey("layout.dwindle", "preserve_split", v)
            }
            ToggleRow {
                label: "Stacking edge drop zones"
                checked: root.val("layout", "stacking_drop_zones", true)
                onToggled: v => root.setKey("layout.stacking", "drop_zones", v)
            }
        }

        SettingCard {
            title: "Tab Groups"
            SegRow {
                label: "Default display"
                options: ["normal", "tabbed"]
                currentValue: root.val("layout", "tabs_default_display", "normal")
                onSelected: v => root.setKey("layout.tabs", "default_display", v)
            }
            SegRow {
                label: "New tab position"
                options: ["end", "after_active"]
                currentValue: root.val("layout", "tabs_new_position", "end")
                onSelected: v => root.setKey("layout.tabs", "new_tab_position", v)
            }
            ToggleRow {
                label: "Middle-click closes tab"
                checked: root.val("layout", "tabs_middle_click_closes", false)
                onToggled: v => root.setKey("layout.tabs", "middle_click_closes", v)
            }
            ToggleRow {
                label: "Scroll switches tabs"
                checked: root.val("layout", "tabs_scroll_switches", true)
                onToggled: v => root.setKey("layout.tabs", "scroll_switches_tabs", v)
            }
        }

        SettingCard {
            title: "Extra Struts (Margins)"
            StepperRow {
                label: "Top strut"; value: root.val("layout", "struts_top", 0)
                step: 4; minVal: -100; maxVal: 200; suffix: " px"
                onValueChangedRequest: v => root.setKey("layout.struts", "top", Math.round(v))
            }
            StepperRow {
                label: "Bottom strut"; value: root.val("layout", "struts_bottom", 0)
                step: 4; minVal: -100; maxVal: 200; suffix: " px"
                onValueChangedRequest: v => root.setKey("layout.struts", "bottom", Math.round(v))
            }
            StepperRow {
                label: "Left strut"; value: root.val("layout", "struts_left", 0)
                step: 4; minVal: -100; maxVal: 200; suffix: " px"
                onValueChangedRequest: v => root.setKey("layout.struts", "left", Math.round(v))
            }
            StepperRow {
                label: "Right strut"; value: root.val("layout", "struts_right", 0)
                step: 4; minVal: -100; maxVal: 200; suffix: " px"
                onValueChangedRequest: v => root.setKey("layout.struts", "right", Math.round(v))
            }
        }
    }

    // ── APPEARANCE ──
    ColumnLayout {
        id: grpLooks
        visible: root.hasSubTab("looks") && (root.searching ? root.groupHasMatch(grpLooks) : (root.displayedSubTab === "looks"))
        Layout.fillWidth: true
        spacing: 12

        SettingCard {
            title: "Windows & Borders"
            StepperRow {
                label: "Border width"; value: root.val("appearance", "border_width", 2)
                step: 1; minVal: 0; maxVal: 20; suffix: " px"
                onValueChangedRequest: v => root.setKey("appearance", "border_width", Math.round(v))
            }
            StepperRow {
                label: "Outer border width"; value: root.val("appearance", "outer_border_width", 0)
                step: 1; minVal: 0; maxVal: 20; suffix: " px"
                onValueChangedRequest: v => root.setKey("appearance", "outer_border_width", Math.round(v))
            }
            StepperRow {
                label: "Window corner radius"; value: root.val("appearance", "corner_radius", 10)
                step: 2; minVal: 0; maxVal: 48; suffix: " px"
                onValueChangedRequest: v => root.setKey("appearance", "corner_radius", Math.round(v))
            }
            StepperRow {
                label: "Drag opacity"; value: root.val("appearance", "drag_opacity", 0.75)
                step: 0.05; minVal: 0.1; maxVal: 1.0; decimals: 2
                onValueChangedRequest: v => root.setKey("appearance", "drag_opacity", v)
            }
            ToggleRow {
                label: "Prefer server-side decorations (no CSD)"
                checked: root.val("appearance", "prefer_no_csd", true)
                onToggled: v => root.setKey("appearance", "prefer_no_csd", v)
            }
            ToggleRow {
                label: "Opaque fullscreen"
                checked: root.val("appearance", "opaque_fullscreen", true)
                onToggled: v => root.setKey("appearance", "opaque_fullscreen", v)
            }
        }

        SettingCard {
            title: "Blur"
            ToggleRow {
                label: "Enable blur"
                checked: root.val("appearance", "blur_enabled", true)
                onToggled: v => root.setKey("appearance.blur", "enabled", v)
            }
            StepperRow {
                label: "Blur radius"; value: root.val("appearance", "blur_radius", 5)
                step: 1; minVal: 0; maxVal: 100
                onValueChangedRequest: v => root.setKey("appearance.blur", "radius", Math.round(v))
            }
            StepperRow {
                label: "Blur passes"; value: root.val("appearance", "blur_passes", 2)
                step: 1; minVal: 0; maxVal: 8
                onValueChangedRequest: v => root.setKey("appearance.blur", "passes", Math.round(v))
            }
            StepperRow {
                label: "Blur noise"; value: root.val("appearance", "blur_noise", 0.02)
                step: 0.01; minVal: 0.0; maxVal: 1.0; decimals: 2
                onValueChangedRequest: v => root.setKey("appearance.blur", "noise", v)
            }
            StepperRow {
                label: "Blur brightness"; value: root.val("appearance", "blur_brightness", 0.9)
                step: 0.05; minVal: 0.0; maxVal: 2.0; decimals: 2
                onValueChangedRequest: v => root.setKey("appearance.blur", "brightness", v)
            }
            StepperRow {
                label: "Blur contrast"; value: root.val("appearance", "blur_contrast", 0.9)
                step: 0.05; minVal: 0.0; maxVal: 2.0; decimals: 2
                onValueChangedRequest: v => root.setKey("appearance.blur", "contrast", v)
            }
            StepperRow {
                label: "Blur saturation"; value: root.val("appearance", "blur_saturation", 1.1)
                step: 0.05; minVal: 0.0; maxVal: 2.0; decimals: 2
                onValueChangedRequest: v => root.setKey("appearance.blur", "saturation", v)
            }
            ToggleRow {
                label: "Optimized wallpaper blur"
                checked: root.val("appearance", "blur_optimized", true)
                onToggled: v => root.setKey("appearance.blur", "optimized", v)
            }
            ToggleRow {
                label: "Honor client blur requests"
                checked: root.val("appearance", "blur_client_requests", true)
                onToggled: v => root.setKey("appearance.blur", "client_requests", v)
            }
        }

        SettingCard {
            title: "Shadows"
            ToggleRow {
                label: "Enable window shadows"
                checked: root.val("appearance", "shadow_enabled", true)
                onToggled: v => root.setKey("appearance.shadow", "enabled", v)
            }
            StepperRow {
                label: "Shadow softness"; value: root.val("appearance", "shadow_softness", 10)
                step: 2; minVal: 0; maxVal: 100
                onValueChangedRequest: v => root.setKey("appearance.shadow", "softness", Math.round(v))
            }
            StepperRow {
                label: "Shadow X offset"; value: root.val("appearance", "shadow_offset_x", 2)
                step: 1; minVal: -50; maxVal: 50; suffix: " px"
                onValueChangedRequest: v => root.setKey("appearance.shadow", "offset_x", Math.round(v))
            }
            StepperRow {
                label: "Shadow Y offset"; value: root.val("appearance", "shadow_offset_y", 2)
                step: 1; minVal: -50; maxVal: 50; suffix: " px"
                onValueChangedRequest: v => root.setKey("appearance.shadow", "offset_y", Math.round(v))
            }
        }

        SettingCard {
            title: "Title Bar & Tab Bar"
            SegRow {
                label: "Title bar mode"
                options: ["off", "on", "negotiated", "forced"]
                currentValue: root.val("appearance", "title_bar_mode", "off")
                onSelected: v => root.setKey("appearance.title_bar", "mode", v)
            }
            StepperRow {
                label: "Title bar height"; value: root.val("appearance", "title_bar_height", 28)
                step: 2; minVal: 16; maxVal: 64; suffix: " px"
                onValueChangedRequest: v => root.setKey("appearance.title_bar", "height", Math.round(v))
            }
            SegRow {
                label: "Title bar buttons side"
                options: ["left", "right"]
                currentValue: root.val("appearance", "title_bar_button_position", "right")
                onSelected: v => root.setKey("appearance.title_bar", "button_position", v)
            }
            SegRow {
                label: "Title bar button glyphs"
                options: ["always", "hover", "never"]
                currentValue: root.val("appearance", "title_bar_button_glyph", "hover")
                onSelected: v => root.setKey("appearance.title_bar", "button_glyph", v)
            }
            ToggleRow {
                label: "Show tab group bar"
                checked: root.val("appearance", "tab_bar_visible", true)
                onToggled: v => root.setKey("appearance.tab_bar", "visible", v)
            }
            SegRow {
                label: "Tab bar style"
                options: ["titles", "indicator"]
                currentValue: root.val("appearance", "tab_bar_style", "titles")
                onSelected: v => root.setKey("appearance.tab_bar", "style", v)
            }
            SegRow {
                label: "Tab bar position"
                options: ["top", "bottom", "left", "right"]
                currentValue: root.val("appearance", "tab_bar_position", "top")
                onSelected: v => root.setKey("appearance.tab_bar", "position", v)
            }
        }
    }

    // ── EFFECTS ──
    ColumnLayout {
        id: grpEffects
        visible: root.hasSubTab("effects") && (root.searching ? root.groupHasMatch(grpEffects) : (root.displayedSubTab === "effects"))
        Layout.fillWidth: true
        spacing: 12

        SettingCard {
            title: "Shader Effects"
            SegRow {
                label: "Border effect"
                options: root.effectOptions("border")
                currentValue: root.val("effects", "border", "")
                onSelected: v => root.sendPatch({ action: "set_effect", kind: "border", name: v })
            }
            ToggleRow {
                label: "Draw border effect on unfocused windows"
                checked: root.val("effects", "border_unfocused", false)
                onToggled: v => root.setKey("effects", "border_unfocused", v)
            }
            SegRow {
                label: "Cursor effect"
                options: root.effectOptions("cursor")
                currentValue: root.val("effects", "cursor", "")
                onSelected: v => root.sendPatch({ action: "set_effect", kind: "cursor", name: v })
            }
            SegRow {
                label: "Window effect"
                options: root.effectOptions("window")
                currentValue: root.val("effects", "window", "")
                onSelected: v => root.sendPatch({ action: "set_effect", kind: "window", name: v })
            }
            SegRow {
                label: "Screen effect"
                options: root.effectOptions("screen")
                currentValue: root.val("effects", "screen", "")
                onSelected: v => root.sendPatch({ action: "set_effect", kind: "screen", name: v })
            }
            ToggleRow {
                label: "Include effects in screen captures"
                checked: root.val("effects", "in_capture", false)
                onToggled: v => root.setKey("effects", "in_capture", v)
            }
            StepperRow {
                label: "Effects max FPS (0 = monitor Hz)"
                value: root.val("effects", "max_fps", 0)
                step: 15; minVal: 0; maxVal: 240
                onValueChangedRequest: v => root.setKey("effects", "max_fps", Math.round(v))
            }
        }

        SettingCard {
            title: "Animations & Physics"
            ToggleRow {
                label: "Enable animations"
                checked: root.val("effects", "anim_enabled", true)
                onToggled: v => root.setKey("animation", "enabled", v)
            }
            StepperRow {
                label: "Default animation duration"
                value: root.val("effects", "anim_duration_ms", 250)
                step: 25; minVal: 50; maxVal: 1500; suffix: " ms"
                onValueChangedRequest: v => root.setKey("animation", "duration_ms", Math.round(v))
            }
            SegRow {
                label: "Window open style"
                options: ["popin", "zoom", "slide", "fade", "none"]
                currentValue: root.val("effects", "windows_in_style", "popin")
                onSelected: v => root.setKey("animation.windows_in", "style", v)
            }
            SegRow {
                label: "Window close style"
                options: ["popin", "zoom", "slide", "fade"]
                currentValue: root.val("effects", "windows_out_style", "popin")
                onSelected: v => root.setKey("animation.windows_out", "style", v)
            }
            SegRow {
                label: "Workspace switch style"
                options: ["slide", "reveal"]
                currentValue: root.val("effects", "workspace_style", "slide")
                onSelected: v => root.sendPatch({ action: "set_workspace_style", style: v })
            }
            ToggleRow {
                label: "Elastic window drag physics"
                subtitle: "Wobbly deformation while dragging windows"
                checked: root.val("effects", "drag_physics", false)
                onToggled: v => root.setKey("animation.windows_drag", "physics", v)
            }
            ToggleRow {
                label: "Dim unfocused windows"
                checked: root.val("effects", "dim_unfocused_enabled", false)
                onToggled: v => root.setKey("animation.dim_unfocused", "enabled", v)
            }
            StepperRow {
                label: "Unfocused dim strength"
                value: root.val("effects", "dim_unfocused_dim", 0.0)
                step: 0.05; minVal: 0.0; maxVal: 1.0; decimals: 2
                onValueChangedRequest: v => root.setKey("animation.dim_unfocused", "dim", v)
            }
            StepperRow {
                label: "Modal dialog backdrop dim"
                value: root.val("effects", "dialogs_dim", 0.3)
                step: 0.05; minVal: 0.0; maxVal: 1.0; decimals: 2
                onValueChangedRequest: v => root.setKey("animation.dialogs", "dim", v)
            }
            StepperRow {
                label: "Scratchpad backdrop dim"
                value: root.val("effects", "scratchpad_dim", 0.8)
                step: 0.05; minVal: 0.0; maxVal: 1.0; decimals: 2
                onValueChangedRequest: v => root.setKey("animation.scratchpad", "dim", v)
            }
            ToggleRow {
                label: "Blur scratchpad backdrop"
                checked: root.val("effects", "scratchpad_blur", false)
                onToggled: v => root.setKey("animation.scratchpad", "blur", v)
            }
        }
    }

    // ── OVERVIEW ──
    ColumnLayout {
        id: grpOverview
        visible: root.hasSubTab("overview") && (root.searching ? root.groupHasMatch(grpOverview) : (root.displayedSubTab === "overview"))
        Layout.fillWidth: true
        spacing: 12

        SettingCard {
            title: "Workspace Overview"
            StepperRow {
                label: "Overview zoom"
                value: root.val("overview", "zoom", 0.5)
                step: 0.05; minVal: 0.1; maxVal: 0.75; decimals: 2
                onValueChangedRequest: v => root.setKey("overview", "zoom", v)
            }
            ToggleRow {
                label: "Blur overview background"
                checked: root.val("overview", "background_blur", true)
                onToggled: v => root.setKey("overview", "background_blur", v)
            }
            ToggleRow {
                label: "Show window titles"
                checked: root.val("overview", "titles", true)
                onToggled: v => root.setKey("overview", "titles", v)
            }
            ToggleRow {
                label: "Show close buttons"
                checked: root.val("overview", "close_buttons", true)
                onToggled: v => root.setKey("overview", "close_buttons", v)
            }
            ToggleRow {
                label: "Show shortcut badges"
                checked: root.val("overview", "shortcuts", true)
                onToggled: v => root.setKey("overview", "shortcuts", v)
            }
            ToggleRow {
                label: "Show workspace wallpaper"
                checked: root.val("overview", "workspace_wallpaper", true)
                onToggled: v => root.setKey("overview", "workspace_wallpaper", v)
            }
            ToggleRow {
                label: "Spread across all outputs"
                checked: root.val("overview", "spread_all_outputs", true)
                onToggled: v => root.setKey("overview.spread", "all_outputs", v)
            }
            ToggleRow {
                label: "Spread across all workspaces"
                checked: root.val("overview", "spread_all_workspaces", true)
                onToggled: v => root.setKey("overview.spread", "all_workspaces", v)
            }
        }

        SettingCard {
            title: "Hot Corners"
            ToggleRow {
                label: "Top-left hot corner"
                checked: root.val("overview", "tl_enabled", false)
                onToggled: v => root.setKey("hot_corners.top_left", "enabled", v)
            }
            StepperRow {
                label: "Top-left delay"
                value: root.val("overview", "tl_delay_ms", 500)
                step: 50; minVal: 0; maxVal: 2000; suffix: " ms"
                onValueChangedRequest: v => root.setKey("hot_corners.top_left", "delay_ms", Math.round(v))
            }
            ToggleRow {
                label: "Top-right hot corner"
                checked: root.val("overview", "tr_enabled", false)
                onToggled: v => root.setKey("hot_corners.top_right", "enabled", v)
            }
            ToggleRow {
                label: "Bottom-left hot corner"
                checked: root.val("overview", "bl_enabled", false)
                onToggled: v => root.setKey("hot_corners.bottom_left", "enabled", v)
            }
            ToggleRow {
                label: "Bottom-right hot corner"
                checked: root.val("overview", "br_enabled", false)
                onToggled: v => root.setKey("hot_corners.bottom_right", "enabled", v)
            }
        }
    }

    // ── INPUT ──
    ColumnLayout {
        id: grpInput
        visible: root.searching ? root.groupHasMatch(grpInput) : (root.displayedSubTab === "input")
        Layout.fillWidth: true
        spacing: 12

        SettingCard {
            title: "Focus & Pointer"
            SegRow {
                visible: root.isUmbriel
                label: "Focus follows mouse"
                options: ["off", "sloppy", "always"]
                currentValue: root.val("input", "follows_mouse", "off")
                onSelected: v => root.setKey("input.focus", "follows_mouse", v)
            }
            ToggleRow {
                visible: root.isLabwc
                label: "Focus follows mouse"
                checked: root.val("input", "follows_mouse", "no") === "yes"
                onToggled: v => root.setKey("input.focus", "follows_mouse", v)
            }
            ToggleRow {
                label: root.isLabwc ? "Raise window on focus" : "Hover raises focused window"
                checked: root.val("input", "hover_raises", root.isUmbriel)
                onToggled: v => root.setKey("input.focus", "hover_raises", v)
            }
            ToggleRow {
                visible: root.isUmbriel
                label: "Refocus raises window"
                checked: root.val("input", "refocus_raises", true)
                onToggled: v => root.setKey("input.focus", "refocus_raises", v)
            }
            ToggleRow {
                visible: root.isUmbriel
                label: "Cursor follows focus"
                checked: root.val("input", "cursor_follows_focus", false)
                onToggled: v => root.setKey("input.cursor", "follows_focus", v)
            }
            ToggleRow {
                visible: root.isUmbriel
                label: "Middle-click paste"
                checked: root.val("input", "middle_click_paste", true)
                onToggled: v => root.setKey("input", "middle_click_paste", v)
            }
            ToggleRow {
                visible: root.isUmbriel
                label: "Client window drag"
                checked: root.val("input", "client_window_drag", true)
                onToggled: v => root.setKey("input", "client_window_drag", v)
            }
            SegRow {
                visible: root.isUmbriel
                label: "Window drag toggle"
                options: ["none", "floating", "pinned"]
                currentValue: root.val("input", "window_drag_toggle", "none")
                onSelected: v => root.setKey("input", "window_drag_toggle", v)
            }
            SegRow {
                visible: root.isUmbriel
                label: "Mod + Right double-click"
                options: ["none", "maximize"]
                currentValue: root.val("input", "mod_right_double_click", "none")
                onSelected: v => root.setKey("input", "mod_right_double_click", v)
            }
        }

        SettingCard {
            title: "Keyboard"
            ToggleRow {
                visible: root.isUmbriel
                label: "Enable NumLock on connect"
                checked: root.val("input", "numlock_toggle", false)
                onToggled: v => root.setKey("input.keyboard", "numlock_toggle", v)
            }
            StepperRow {
                label: "Key repeat delay"
                value: root.val("input", "repeat_delay", 600)
                step: 50; minVal: 100; maxVal: 2000; suffix: " ms"
                onValueChangedRequest: v => root.setKey("input.keyboard", "repeat_delay", Math.round(v))
            }
            StepperRow {
                label: "Key repeat rate"
                value: root.val("input", "repeat_rate", 25)
                step: 5; minVal: 5; maxVal: 120; suffix: "/s"
                onValueChangedRequest: v => root.setKey("input.keyboard", "repeat_rate", Math.round(v))
            }
            SegRow {
                visible: root.isUmbriel
                label: "Track keyboard layout"
                options: ["global", "window"]
                currentValue: root.val("input", "track_layout", "global")
                onSelected: v => root.setKey("input.keyboard", "track_layout", v)
            }

            // labwc ~/.config/labwc/environment XKB fields
            ColumnLayout {
                visible: root.supportsXkbEnv
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Keyboard layout (~/.config/labwc/environment — reloaded via labwc --reconfigure; some apps may require relogin)"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }

                Repeater {
                    model: [
                        { key: "XKB_DEFAULT_LAYOUT",  field: "xkb_layout",  label: "XKB Layout",  ph: "e.g. us,es or latam" },
                        { key: "XKB_DEFAULT_VARIANT", field: "xkb_variant", label: "XKB Variant", ph: "e.g. intl (optional)" },
                        { key: "XKB_DEFAULT_OPTIONS", field: "xkb_options", label: "XKB Options", ph: "e.g. grp:alt_shift_toggle" }
                    ]
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 10
                        Text {
                            Layout.preferredWidth: 110
                            text: modelData.label
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 32
                            radius: 10
                            color: Theme.surfaceContainerHigh
                            border.width: xkbIn.activeFocus ? 1.5 : 1
                            border.color: xkbIn.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)
                            TextInput {
                                id: xkbIn
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                verticalAlignment: TextInput.AlignVCenter
                                color: Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                                selectByMouse: true
                                clip: true
                                text: String(root.val("input", modelData.field, ""))
                                onEditingFinished: root.setKey("environment", modelData.key, text.trim())
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: xkbIn.text.length === 0
                                    text: modelData.ph
                                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.65)
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                }
                            }
                        }
                    }
                }
            }
        }

        SettingCard {
            title: "Touchpad"
            ToggleRow {
                visible: root.isUmbriel
                label: "Touchpad enabled"
                checked: root.val("input", "tp_enabled", true)
                onToggled: v => root.setKey("input.touchpad", "enabled", v)
            }
            ToggleRow {
                label: "Natural scroll"
                checked: root.val("input", "tp_natural_scroll", false)
                onToggled: v => root.setKey("input.touchpad", "natural_scroll", v)
            }
            ToggleRow {
                label: "Tap to click"
                checked: root.val("input", "tp_tap", true)
                onToggled: v => root.setKey("input.touchpad", "tap", v)
            }
            ToggleRow {
                label: "Disable while typing"
                checked: root.val("input", "tp_dwt", true)
                onToggled: v => root.setKey("input.touchpad", "disable_while_typing", v)
            }
            ToggleRow {
                visible: root.isLabwc
                label: "Middle-click emulation"
                checked: root.val("input", "tp_middle_emulation", false)
                onToggled: v => root.setKey("input.touchpad", "middle_emulation", v)
            }
            ToggleRow {
                visible: root.isLabwc
                label: "Left-handed"
                checked: root.val("input", "tp_left_handed", false)
                onToggled: v => root.setKey("input.touchpad", "left_handed", v)
            }
            ToggleRow {
                visible: root.isUmbriel
                label: "Disable on external mouse"
                checked: root.val("input", "tp_disable_ext", false)
                onToggled: v => root.setKey("input.touchpad", "disable_on_external_mouse", v)
            }
            SegRow {
                visible: root.isUmbriel
                label: "Click method"
                options: ["button_areas", "clickfinger"]
                currentValue: root.val("input", "tp_click_method", "button_areas")
                onSelected: v => root.setKey("input.touchpad", "click_method", v)
            }
            SegRow {
                visible: root.isUmbriel
                label: "Scroll method"
                options: ["two_finger", "edge", "none"]
                currentValue: root.val("input", "tp_scroll_method", "two_finger")
                onSelected: v => root.setKey("input.touchpad", "scroll_method", v)
            }
            SegRow {
                label: "Touchpad acceleration"
                options: ["adaptive", "flat"]
                currentValue: root.val("input", "tp_accel", "adaptive")
                onSelected: v => root.setKey("input.touchpad", "accel_profile", v)
            }
            StepperRow {
                label: "Touchpad sensitivity"
                value: root.val("input", "tp_sensitivity", 0.0)
                step: 0.1; minVal: -1.0; maxVal: 1.0; decimals: 1
                onValueChangedRequest: v => root.setKey("input.touchpad", "sensitivity", v)
            }
        }

        SettingCard {
            title: root.isLabwc ? "Mouse" : "Mouse & Cursor"
            ToggleRow {
                label: "Mouse natural scroll"
                checked: root.val("input", "mouse_natural_scroll", false)
                onToggled: v => root.setKey("input.mouse", "natural_scroll", v)
            }
            ToggleRow {
                visible: root.isLabwc
                label: "Left-handed mouse"
                checked: root.val("input", "mouse_left_handed", false)
                onToggled: v => root.setKey("input.mouse", "left_handed", v)
            }
            SegRow {
                label: "Mouse acceleration"
                options: ["adaptive", "flat"]
                currentValue: root.val("input", "mouse_accel", "adaptive")
                onSelected: v => root.setKey("input.mouse", "accel_profile", v)
            }
            StepperRow {
                label: "Mouse sensitivity"
                value: root.val("input", "mouse_sensitivity", 0.0)
                step: 0.1; minVal: -1.0; maxVal: 1.0; decimals: 1
                onValueChangedRequest: v => root.setKey("input.mouse", "sensitivity", v)
            }
            StepperRow {
                visible: root.isUmbriel
                label: "Cursor size"
                value: root.val("input", "cursor_size", 24)
                step: 2; minVal: 12; maxVal: 96; suffix: " px"
                onValueChangedRequest: v => root.setKey("input.cursor", "size", Math.round(v))
            }
            ToggleRow {
                visible: root.isUmbriel
                label: "Hardware cursor"
                checked: root.val("input", "cursor_hardware", true)
                onToggled: v => root.setKey("input.cursor", "hardware_cursor", v)
            }
            ToggleRow {
                visible: root.isUmbriel
                label: "Hide cursor while typing"
                checked: root.val("input", "cursor_hide_typing", false)
                onToggled: v => root.setKey("input.cursor", "hide_when_typing", v)
            }
        }
    }

    // ── KEYBINDS ──
    ColumnLayout {
        id: grpBinds
        visible: root.searching ? root.groupHasMatch(grpBinds) : (root.displayedSubTab === "binds")
        Layout.fillWidth: true
        spacing: 10

        RowLayout {
            visible: !root.searching
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 34
                radius: 17
                color: Theme.surfaceContainerHigh
                border.width: bindSearch.activeFocus ? 1.5 : 1
                border.color: bindSearch.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 10
                    spacing: 6
                    Text { text: "󰍉"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 13 }
                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            visible: bindSearch.text.length === 0
                            text: "Search " + root.keybindsList.length + " keybinds…"
                            color: Theme.alpha(Theme.fgSurfaceVariant, 0.72)
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                        }
                        TextInput {
                            id: bindSearch
                            anchors.fill: parent
                            verticalAlignment: TextInput.AlignVCenter
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            clip: true
                            onTextChanged: root.bindQuery = text
                        }
                    }
                }
            }

            Rectangle {
                Layout.preferredWidth: addBindTxt.implicitWidth + 24
                Layout.preferredHeight: 34
                radius: 17
                color: Theme.primary

                Text {
                    id: addBindTxt
                    anchors.centerIn: parent
                    text: "+ Add bind"
                    color: Theme.fgPrimary
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.openBindEditor(null)
                }
            }
        }

        // Inline add / edit card using modular KeybindRecorder
        SettingCard {
            baseVisible: root.bindEditorOpen && !root.searching
            title: root.editingOldKey.length > 0 ? "Edit Keybind" : "New Keybind"

            KeybindRecorder {
                id: bindKeyRecorder
                combo: root.editingKey
                onRecorded: next => {
                    root.editingKey = next;
                    root.recordingKeys = false;
                }
                onRecordingChanged: root.recordingKeys = recording
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 36
                radius: 10
                color: Theme.surfaceContainerHigh
                border.width: bindActionInput.activeFocus ? 1.5 : 1
                border.color: bindActionInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)

                TextInput {
                    id: bindActionInput
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                    selectByMouse: true
                    clip: true
                    onTextChanged: root.editingAction = text

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: bindActionInput.text.length === 0
                        text: root.isLabwc
                            ? "Action (e.g. Execute expd toggle launcher, Close, ToggleMaximize, GoToDesktop right)"
                            : "Action (e.g. spawn foot, window-close, workspace-next)"
                        color: Theme.alpha(Theme.fgSurfaceVariant, 0.72)
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                }
            }

            ToggleRow {
                visible: root.supportsBindFlags
                label: "Repeat while held"
                checked: root.editingRepeat
                onToggled: v => root.editingRepeat = v
            }
            ToggleRow {
                visible: root.supportsBindFlags
                label: "Allow when locked"
                checked: root.editingLocked
                onToggled: v => root.editingLocked = v
            }
            ToggleRow {
                visible: root.supportsBindFlags
                label: "Allow when shortcuts inhibited"
                checked: root.editingInhibited
                onToggled: v => root.editingInhibited = v
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Item { Layout.fillWidth: true }

                Rectangle {
                    Layout.preferredWidth: 72
                    Layout.preferredHeight: 30
                    radius: 15
                    color: Theme.surfaceContainerHigh
                    Text { anchors.centerIn: parent; text: "Cancel"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            bindKeyRecorder.recording = false;
                            root.bindEditorOpen = false;
                        }
                    }
                }

                Rectangle {
                    Layout.preferredWidth: 68
                    Layout.preferredHeight: 30
                    radius: 15
                    color: Theme.primary
                    opacity: (root.editingKey.trim().length > 0 && root.editingAction.trim().length > 0) ? 1.0 : 0.45
                    Text { anchors.centerIn: parent; text: "Save"; color: Theme.fgPrimary; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (!root.editingKey.trim() || !root.editingAction.trim()) return;
                            bindKeyRecorder.recording = false;
                            root.sendPatch({
                                action: "set_bind",
                                old_key: root.editingOldKey,
                                key: root.editingKey.trim(),
                                bind_action: root.editingAction.trim(),
                                repeat: root.editingRepeat,
                                allow_when_locked: root.editingLocked,
                                allow_when_inhibited: root.editingInhibited
                            });
                            root.bindEditorOpen = false;
                        }
                    }
                }
            }
        }

        SettingCard {
            title: root.searching ? "Keybinds" : ""
            baseVisible: {
                if (!root.searching) return true;
                const q = root.normalizedQuery;
                if (root.matchesSearch("keybinds shortcuts hotkeys")) return true;
                for (let i = 0; i < root.keybindsList.length; i++) {
                    const b = root.keybindsList[i];
                    if (root.matchesSearch(String(b.key || "") + " " + String(b.action || ""))) return true;
                }
                return false;
            }
            Repeater {
                model: {
                    if (!root.searching) return root.filteredKeybinds();
                    const out = [];
                    for (let i = 0; i < root.keybindsList.length; i++) {
                        const b = root.keybindsList[i];
                        if (root.matchesSearch(String(b.key || "") + " " + String(b.action || "") + " keybinds shortcuts")) {
                            out.push(b);
                        }
                    }
                    return out;
                }
                delegate: Rectangle {
                    required property var modelData
                    Layout.fillWidth: true
                    Layout.preferredHeight: 38
                    radius: 10
                    color: Theme.surfaceContainerHigh

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 8

                        Rectangle {
                            Layout.preferredHeight: 24
                            Layout.preferredWidth: Math.min(200, keyTxt.implicitWidth + 16)
                            radius: 8
                            color: Theme.primaryContainer
                            Text {
                                id: keyTxt
                                anchors.centerIn: parent
                                width: Math.min(184, implicitWidth)
                                elide: Text.ElideRight
                                text: String(modelData.key || "")
                                color: Theme.fgPrimaryContainer
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: String(modelData.action || "")
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }

                        Rectangle {
                            Layout.preferredWidth: 26
                            Layout.preferredHeight: 26
                            radius: 13
                            color: "transparent"
                            Rectangle {
                                anchors.fill: parent; radius: 13
                                color: Theme.primaryContainer
                                opacity: editBindM.containsMouse ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                            }
                            Text { anchors.centerIn: parent; text: "󰏫"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 12 }
                            MouseArea {
                                id: editBindM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.openBindEditor(modelData)
                            }
                        }

                        Rectangle {
                            Layout.preferredWidth: 26
                            Layout.preferredHeight: 26
                            radius: 13
                            color: "transparent"
                            Rectangle {
                                anchors.fill: parent; radius: 13
                                color: Theme.error
                                opacity: delBindM.containsMouse ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                            }
                            Text { anchors.centerIn: parent; text: "󰅖"; color: delBindM.containsMouse ? Theme.fgError : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 12 }
                            MouseArea {
                                id: delBindM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.sendPatch({ action: "delete_bind", key: String(modelData.key || "") })
                            }
                        }
                    }
                }
            }

            Text {
                visible: root.filteredKeybinds().length === 0
                Layout.alignment: Qt.AlignHCenter
                text: "No matching keybinds"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 12
            }
        }
    }

    // ── DISPLAYS ──
    ColumnLayout {
        id: grpOutputs
        visible: root.hasSubTab("outputs") && (root.searching ? root.groupHasMatch(grpOutputs) : (root.displayedSubTab === "outputs"))
        Layout.fillWidth: true
        spacing: 12

        SettingCard {
            baseVisible: root.outputsList.length > 0
            title: "Display Arrangement"

            MonitorLayoutEditor {
                Layout.fillWidth: true
                outputs: root.outputsList
                onDraggingMonitorChanged: root.draggingMonitor = draggingMonitor
                onLayoutSaved: positions => root.sendPatch({
                    action: "set_outputs_positions",
                    positions: positions
                })
            }
        }

        Repeater {
            model: root.outputsList
            delegate: SettingCard {
                id: outCard
                required property var modelData
                title: String(modelData.name || "") + " · " + String(modelData.config_name || "")

                StepperRow {
                    label: "Display scale"
                    value: modelData.scale !== undefined ? modelData.scale : 1.0
                    step: 0.25; minVal: 0.25; maxVal: 4.0; decimals: 2; suffix: "x"
                    onValueChangedRequest: v => root.sendPatch({
                        action: "set_output", config_name: modelData.config_name, scale: v
                    })
                }
                ColumnLayout {
                    id: modeDropCol
                    readonly property var allModes: (outCard.modelData.modes && outCard.modelData.modes.length !== undefined) ? outCard.modelData.modes : []
                    readonly property bool modeOpen: root.expandedModeOut === String(outCard.modelData.config_name || "")
                    visible: allModes.length > 0
                    Layout.fillWidth: true
                    spacing: 6

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text {
                            Layout.fillWidth: true
                            text: "Mode"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 13
                            font.weight: Font.Medium
                        }
                        Rectangle {
                            Layout.preferredHeight: 28
                            Layout.preferredWidth: Math.min(220, compModeBtnRow.implicitWidth + 20)
                            radius: 14
                            color: modeDropCol.modeOpen ? Theme.primaryContainer : (compModeM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                            border.width: modeDropCol.modeOpen ? 1 : 0
                            border.color: Theme.alpha(Theme.primary, 0.5)
                            RowLayout {
                                id: compModeBtnRow
                                anchors.centerIn: parent
                                spacing: 6
                                Text {
                                    text: String(outCard.modelData.mode || "Select mode")
                                    color: modeDropCol.modeOpen ? Theme.fgPrimaryContainer : Theme.fgSurface
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                    font.weight: Font.DemiBold
                                }
                                Text {
                                    text: modeDropCol.modeOpen ? "▴" : "▾"
                                    color: modeDropCol.modeOpen ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                    font.pixelSize: 10
                                }
                            }
                            MouseArea {
                                id: compModeM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    const cn = String(outCard.modelData.config_name || "");
                                    root.expandedModeOut = root.expandedModeOut === cn ? "" : cn;
                                }
                            }
                        }
                    }

                    Rectangle {
                        visible: modeDropCol.modeOpen
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.min(180, compModeList.contentHeight + 10)
                        radius: 12
                        color: Theme.surfaceContainer
                        border.width: 1
                        border.color: Theme.alpha(Theme.outlineVariant, 0.45)
                        clip: true

                        ListView {
                            id: compModeList
                            anchors.fill: parent
                            anchors.margins: 5
                            spacing: 3
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            model: modeDropCol.allModes

                            delegate: Rectangle {
                                id: cmItem
                                required property string modelData
                                readonly property bool isCurrent: modelData === String(outCard.modelData.mode || "")
                                width: compModeList.width
                                height: 30
                                radius: 9
                                color: isCurrent ? Theme.primaryContainer : (cmM.containsMouse ? Theme.surfaceContainerHighest : "transparent")
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    anchors.leftMargin: 10
                                    text: cmItem.modelData
                                    color: cmItem.isCurrent ? Theme.fgPrimaryContainer : Theme.fgSurface
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                    font.weight: cmItem.isCurrent ? Font.DemiBold : Font.Normal
                                }
                                MouseArea {
                                    id: cmM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        root.expandedModeOut = "";
                                        root.sendPatch({
                                            action: "set_output",
                                            config_name: outCard.modelData.config_name,
                                            mode: cmItem.modelData
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                SegRow {
                    label: "Transform"
                    options: ["normal", "90", "180", "270", "flipped"]
                    currentValue: String(modelData.transform || "normal")
                    onSelected: v => root.sendPatch({
                        action: "set_output", config_name: modelData.config_name, transform: v
                    })
                }
                SegRow {
                    label: "Adaptive sync (VRR)"
                    options: ["disabled", "always", "fullscreen", "fullscreen_any"]
                    currentValue: String(modelData.vrr || "disabled")
                    onSelected: v => root.sendPatch({
                        action: "set_output", config_name: modelData.config_name, vrr: v
                    })
                }
                SegRow {
                    label: "HDR"
                    options: ["off", "on", "auto", "fullscreen"]
                    currentValue: String(modelData.hdr || "off")
                    onSelected: v => root.sendPatch({
                        action: "set_output", config_name: modelData.config_name, hdr: v
                    })
                }
                SegRow {
                    label: "Workspace axis"
                    options: ["vertical", "horizontal"]
                    currentValue: String(modelData.workspace_axis || "vertical")
                    onSelected: v => root.sendPatch({
                        action: "set_output", config_name: modelData.config_name, workspace_axis: v
                    })
                }
                ToggleRow {
                    label: "Allow tearing (fullscreen)"
                    subtitle: "Bypass VSync for fullscreen apps/games that request immediate presentation — lowers input latency but may show horizontal screen tearing."
                    checked: Boolean(modelData.tearing)
                    onToggled: v => root.sendPatch({
                        action: "set_output", config_name: modelData.config_name, tearing: v
                    })
                }
                ToggleRow {
                    label: "Direct scanout"
                    subtitle: "Present fullscreen windows directly to the display hardware without compositing, reducing GPU overhead and latency."
                    checked: modelData.direct_scanout !== undefined ? Boolean(modelData.direct_scanout) : true
                    onToggled: v => root.sendPatch({
                        action: "set_output", config_name: modelData.config_name, direct_scanout: v
                    })
                }
                ToggleRow {
                    label: "Cyclic workspaces"
                    subtitle: "Wrap around from the last workspace back to the first (and vice versa) when cycling workspaces on this monitor."
                    checked: Boolean(modelData.cyclic_workspaces)
                    onToggled: v => root.sendPatch({
                        action: "set_output", config_name: modelData.config_name, cyclic_workspaces: v
                    })
                }
                ToggleRow {
                    label: "Focus at startup"
                    subtitle: "Move initial keyboard and pointer focus to this monitor when Umbriel launches."
                    checked: Boolean(modelData.focus_at_startup)
                    onToggled: v => root.sendPatch({
                        action: "set_output", config_name: modelData.config_name, focus_at_startup: v
                    })
                }
            }
        }
    }

    // ── SYSTEM ──
    ColumnLayout {
        id: grpSystem
        visible: root.searching ? root.groupHasMatch(grpSystem) : (root.displayedSubTab === "system")
        Layout.fillWidth: true
        spacing: 12

        SettingCard {
            baseVisible: root.supportsDesktopCount
            title: "Workspaces"
            StepperRow {
                label: "Number of desktops"
                value: root.val("general", "desktop_number", 4)
                step: 1; minVal: 1; maxVal: 12
                onValueChangedRequest: v => root.setKey("desktops", "number", Math.round(v))
            }
        }

        SettingCard {
            baseVisible: root.isUmbriel
            title: "Compositor Behavior"
            SegRow {
                label: "Mod key"
                options: ["Super", "Alt", "Ctrl", "Shift"]
                currentValue: root.val("general", "mod_key", "Super")
                onSelected: v => root.setKey("general", "mod_key", v)
            }
            ToggleRow {
                label: "Enable XWayland"
                checked: root.val("general", "xwayland", true)
                onToggled: v => root.setKey("general", "xwayland", v)
            }
            ToggleRow {
                label: "XWayland native resolution"
                subtitle: "Sharp X11 apps & games on scaled displays (restart)"
                checked: root.val("general", "xwayland_native_resolution", false)
                onToggled: v => root.setKey("general", "xwayland_native_resolution", v)
            }
            ToggleRow {
                label: "XWayland XSETTINGS"
                subtitle: "Announce scale & cursor theme to X11 apps"
                checked: root.val("general", "xwayland_xsettings", true)
                onToggled: v => root.setKey("general", "xwayland_xsettings", v)
            }
            ToggleRow {
                label: "Attach modal dialogs"
                checked: root.val("general", "attach_modal_dialogs", true)
                onToggled: v => root.setKey("general", "attach_modal_dialogs", v)
            }
            ToggleRow {
                label: "Focus on activate"
                checked: root.val("general", "focus_on_activate", false)
                onToggled: v => root.setKey("general", "focus_on_activate", v)
            }
            ToggleRow {
                label: "Honor restored maximize"
                checked: root.val("general", "honor_restored_maximize", false)
                onToggled: v => root.setKey("general", "honor_restored_maximize", v)
            }
            ToggleRow {
                label: "NVIDIA sync workaround"
                checked: root.val("general", "nvidia_sync_workaround", true)
                onToggled: v => root.setKey("general", "nvidia_sync_workaround", v)
            }
            ToggleRow {
                label: "Show startup cheatsheet"
                checked: root.val("general", "show_cheatsheet", false)
                onToggled: v => root.setKey("general", "show_cheatsheet", v)
            }
            ToggleRow {
                label: "Skip screencast switch confirmation"
                checked: root.val("general", "disable_dynamic_confirmation", false)
                onToggled: v => root.setKey("screencast", "disable_dynamic_confirmation", v)
            }
        }

        SettingCard {
            id: autoCard
            title: "Autostart Commands"

            function addAutostartCmd() {
                const cmd = autoInput.text.trim();
                if (!cmd) return;
                const raw = root.val("general", "autostart", []);
                const cur = (raw && raw.length !== undefined) ? raw.slice() : [];
                cur.push(cmd);
                autoInput.text = "";
                root.editingAutostartIdx = -1;
                root.setKey("general", "autostart", cur);
            }

            Repeater {
                model: root.val("general", "autostart", [])
                delegate: Rectangle {
                    required property string modelData
                    required property int index
                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    radius: 10
                    color: Theme.surfaceContainerHigh

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 6
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: modelData
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }

                        Rectangle {
                            Layout.preferredWidth: 24
                            Layout.preferredHeight: 24
                            radius: 12
                            color: "transparent"
                            Rectangle {
                                anchors.fill: parent; radius: 12
                                color: Theme.error
                                opacity: delAutoM.containsMouse ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                            }
                            Text {
                                anchors.centerIn: parent
                                text: "󰅖"
                                color: delAutoM.containsMouse ? Theme.fgError : Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                            }
                            MouseArea {
                                id: delAutoM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    const raw = root.val("general", "autostart", []);
                                    const cur = (raw && raw.length !== undefined) ? raw.slice() : [];
                                    cur.splice(index, 1);
                                    root.setKey("general", "autostart", cur);
                                }
                            }
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    radius: 10
                    color: Theme.surfaceContainerHigh
                    border.width: autoInput.activeFocus ? 1.5 : 0
                    border.color: Theme.primary

                    TextInput {
                        id: autoInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                        selectByMouse: true
                        clip: true
                        onAccepted: autoCard.addAutostartCmd()

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: autoInput.text.length === 0
                            text: "Add autostart command..."
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                        }
                    }
                }

                Rectangle {
                    Layout.preferredWidth: 58
                    Layout.preferredHeight: 34
                    radius: 10
                    color: Theme.primaryContainer
                    Text {
                        anchors.centerIn: parent
                        text: "Add"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: autoCard.addAutostartCmd()
                    }
                }
            }
        }
    }

    // Empty search state
    Rectangle {
        id: emptyUmbSearch
        readonly property bool shown: root.searching && !root.hasSearchResults
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        scale: shown ? 1.0 : 0.94
        transform: Translate {
            y: emptyUmbSearch.shown ? 0 : 8
            Behavior on y { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.2 } }
        }
        Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.002 } }
        Layout.fillWidth: true
        Layout.preferredHeight: shown ? 110 : 0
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
                font.pixelSize: 20
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "No " + root.compName + " settings matching \"" + root.searchQuery.trim() + "\""
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 12
            }
        }
    }
    }
}
