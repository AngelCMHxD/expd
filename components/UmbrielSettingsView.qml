import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import "../theme"
import "../services"
import "umbriel"

ColumnLayout {
    id: root
    spacing: 0

    property string currentTab: "layout" // "layout" | "looks" | "effects" | "overview" | "input" | "binds" | "outputs" | "system"
    property bool showTabBar: true
    property string searchQuery: ""
    readonly property string normalizedQuery: searchQuery.trim().toLowerCase()
    readonly property bool searching: normalizedQuery.length > 0
    property bool searchAnimEnabled: false
    readonly property bool animateSearch: searching || searchAnimEnabled
    property var tabMatches: ({})
    property bool hasSearchResults: true
    property var cfgData: ({})

    property alias recordingKeys: tabBinds.recordingKeys

    Timer {
        id: searchAnimHoldTimer
        interval: 340
        repeat: false
        onTriggered: root.searchAnimEnabled = false
    }

    readonly property var searchSynonyms: ({
        "gap":        ["spacing", "margin", "padding", "gaps"],
        "spacing":    ["gap", "margin", "padding"],
        "margin":     ["gap", "spacing", "padding"],
        "blur":       ["frost", "frosted", "glass", "acrylic", "transparency", "translucent"],
        "frost":      ["blur", "glass", "transparency"],
        "glass":      ["blur", "frost", "opacity", "transparency"],
        "opacity":    ["transparency", "alpha", "translucent", "dim"],
        "transparency": ["opacity", "alpha", "blur", "glass"],
        "border":     ["outline", "frame", "stroke", "edge"],
        "outline":    ["border", "frame", "stroke"],
        "corner":     ["radius", "round", "rounded", "rounding"],
        "radius":     ["corner", "round", "rounded", "rounding"],
        "round":      ["corner", "radius", "rounded"],
        "rounded":    ["corner", "radius", "round"],
        "shadow":     ["elevation", "drop", "glow"],
        "animation":  ["anim", "motion", "speed", "duration", "spring", "transition", "curve", "easing"],
        "anim":       ["animation", "motion", "speed", "duration", "spring"],
        "speed":      ["duration", "animation", "sensitivity", "rate", "repeat"],
        "cursor":     ["pointer", "mouse", "theme", "size", "warp"],
        "pointer":    ["cursor", "mouse"],
        "mouse":      ["cursor", "pointer", "sensitivity", "accel", "scroll", "focus"],
        "touchpad":   ["trackpad", "tap", "natural", "gesture", "palm", "scroll"],
        "trackpad":   ["touchpad", "tap", "natural", "gesture"],
        "keyboard":   ["xkb", "layout", "repeat", "numlock", "caps", "typing"],
        "monitor":    ["display", "screen", "output", "resolution", "refresh", "hz", "scale", "dpi", "vrr", "freesync"],
        "display":    ["monitor", "screen", "output", "resolution", "refresh", "hz", "scale", "dpi", "vrr"],
        "screen":     ["monitor", "display", "output", "resolution", "refresh"],
        "output":     ["monitor", "display", "screen", "resolution", "refresh", "scale"],
        "dpi":        ["scale", "scaling", "monitor", "display"],
        "scale":      ["dpi", "scaling", "zoom"],
        "hz":         ["refresh", "rate", "fps", "vrr"],
        "refresh":    ["hz", "rate", "fps", "vrr"],
        "freesync":   ["vrr", "adaptive", "sync"],
        "vrr":        ["freesync", "adaptive", "refresh"],
        "keybind":    ["shortcut", "hotkey", "bind", "key"],
        "shortcut":   ["keybind", "hotkey", "bind"],
        "hotkey":     ["keybind", "shortcut", "bind"],
        "autostart":  ["startup", "boot", "launch", "exec", "login"],
        "startup":    ["autostart", "boot", "launch"],
        "focus":      ["hover", "sloppy", "warp", "follow", "raise"],
        "sloppy":     ["focus", "hover", "follow"],
        "overview":   ["workspace", "expose", "hot", "corner"],
        "tiling":     ["layout", "scrolling", "dwindle", "master", "stacking"],
        "color":      ["colour", "theme", "accent", "tint"],
        "colour":     ["color", "theme", "accent"]
    })

    function matchesSearch(haystack) {
        if (!searching) return true;
        const text = String(haystack || "").toLowerCase();
        const tokens = normalizedQuery.split(/\s+/);
        for (let i = 0; i < tokens.length; i++) {
            const tok = tokens[i];
            if (!tok) continue;
            if (text.indexOf(tok) !== -1) continue;
            // Check synonym expansion for this token
            let synHit = false;
            const directSyns = searchSynonyms[tok];
            if (directSyns) {
                for (let j = 0; j < directSyns.length; j++) {
                    if (text.indexOf(directSyns[j]) !== -1) { synHit = true; break; }
                }
            }
            if (!synHit) {
                // Also match prefix of synonym keys (e.g. "trackp" -> "touchpad")
                for (const k in searchSynonyms) {
                    if (k.startsWith(tok) && tok.length >= 3) {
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
            if (!node || depth > 6) return;
            if (typeof node.title === "string" && node.title) parts.push(node.title);
            if (typeof node.label === "string" && node.label) parts.push(node.label);
            if (typeof node.subtitle === "string" && node.subtitle) parts.push(node.subtitle);
            if (typeof node.keywords === "string" && node.keywords) parts.push(node.keywords);
            if (typeof node.text === "string" && node.text && node.text.length > 1) parts.push(node.text);
            if (Array.isArray(node.options)) {
                for (let j = 0; j < node.options.length; j++) {
                    const o = node.options[j];
                    if (typeof o === "string") parts.push(o);
                    else if (o && o.label) parts.push(o.label);
                }
            }
            const kids = node.children;
            if (kids && kids.length) {
                for (let i = 0; i < kids.length; i++) walk(kids[i], depth + 1);
            }
        }
        walk(item, 0);
        return parts.join(" ");
    }

    function _tabHasMatchingCard(tabCol) {
        if (!tabCol || !tabCol.children) return false;
        for (let i = 0; i < tabCol.children.length; i++) {
            const c = tabCol.children[i];
            if (c && c.isUmbrielCard && c.baseVisible && c.searchMatch) return true;
        }
        return false;
    }

    function refreshSearchMatches() {
        if (!searching) {
            tabMatches = ({});
            hasSearchResults = true;
            return;
        }
        const m = {};
        m.layout = _tabHasMatchingCard(tabLayout);
        m.looks = _tabHasMatchingCard(tabLooks);
        m.effects = _tabHasMatchingCard(tabEffects);
        m.overview = _tabHasMatchingCard(tabOverview);
        m.input = _tabHasMatchingCard(tabInput);
        m.outputs = _tabHasMatchingCard(tabOutputs);
        m.system = _tabHasMatchingCard(tabSystem);

        const binds = cfgData.keybinds || [];
        let bindHit = false;
        for (let i = 0; i < binds.length; i++) {
            if (matchesSearch(binds[i].key + " " + binds[i].action + " keybinds shortcuts")) {
                bindHit = true;
                break;
            }
        }
        m.binds = bindHit;

        tabMatches = m;
        hasSearchResults = m.layout || m.looks || m.effects || m.overview || m.input || m.binds || m.outputs || m.system;
    }

    onNormalizedQueryChanged: {
        searchAnimEnabled = true;
        searchAnimHoldTimer.restart();
        Qt.callLater(refreshSearchMatches);
    }
    onCfgDataChanged: if (searching) Qt.callLater(refreshSearchMatches)

    property bool loaded: false
    property string _lastCfgRaw: ""
    property bool saving: false
    property bool draggingMonitor: false
    property string statusMsg: ""
    property bool statusIsError: false

    readonly property string scriptPath: Quickshell.shellPath("scripts/umbriel-config.py")

    function reload() {
        if (readProc.running) readProc.running = false;
        readProc.command = ["python3", scriptPath, "read"];
        readProc.running = true;
    }

    function sendPatch(payload) {
        saving = true;
        statusMsg = "";
        statusIsError = false;
        if (writeProc.running) writeProc.running = false;
        writeProc.command = ["python3", scriptPath, "set", JSON.stringify(payload)];
        writeProc.running = true;
    }

    function setKey(section, key, value) {
        sendPatch({ section: section, key: key, value: value });
    }

    function val(sec, key, fallback) {
        const s = cfgData ? cfgData[sec] : null;
        return (s && s[key] !== undefined && s[key] !== null) ? s[key] : fallback;
    }

    Timer {
        id: deferredReloadTimer
        interval: 260
        repeat: false
        onTriggered: if (root.visible) root.reload()
    }

    Component.onCompleted: reload()

    onVisibleChanged: {
        if (visible) {
            if (!loaded) reload();
            else deferredReloadTimer.restart();
        } else {
            deferredReloadTimer.stop();
            tabSystem.resetEditing();
        }
    }

    Timer {
        id: statusClearTimer
        interval: 2600
        onTriggered: {
            if (!root.statusIsError) root.statusMsg = "";
        }
    }

    Process {
        id: readProc
        property string buf: ""
        stdout: SplitParser {
            splitMarker: ""
            onRead: chunk => { readProc.buf += chunk; }
        }
        onExited: code => {
            const raw = readProc.buf.trim();
            readProc.buf = "";
            if (code === 0 && raw) {
                if (raw === root._lastCfgRaw && root.loaded) return;
                try {
                    const parsed = JSON.parse(raw);
                    if (parsed && parsed.ok) {
                        root._lastCfgRaw = raw;
                        root.cfgData = parsed;
                        root.loaded = true;
                    }
                } catch (e) {}
            }
        }
    }

    Process {
        id: writeProc
        property string buf: ""
        stdout: SplitParser {
            splitMarker: ""
            onRead: chunk => { writeProc.buf += chunk; }
        }
        onExited: code => {
            root.saving = false;
            const raw = writeProc.buf.trim();
            writeProc.buf = "";
            try {
                const parsed = JSON.parse(raw);
                if (parsed && parsed.ok) {
                    root._lastCfgRaw = raw;
                    root.cfgData = parsed;
                    root.loaded = true;
                    root.statusIsError = false;
                    root.statusMsg = "Saved & reloaded";
                    statusClearTimer.restart();
                } else {
                    root.statusIsError = true;
                    root.statusMsg = (parsed && parsed.error) ? parsed.error : "Validation failed";
                }
            } catch (e) {
                root.statusIsError = true;
                root.statusMsg = "Failed to parse config response";
            }
        }
    }

    LayoutSection { id: tabLayout; view: root }
    AppearanceSection { id: tabLooks; view: root }
    EffectsSection { id: tabEffects; view: root }
    OverviewSection { id: tabOverview; view: root }
    InputSection { id: tabInput; view: root }
    KeybindsSection { id: tabBinds; view: root }
    DisplaysSection { id: tabOutputs; view: root }
    SystemSection { id: tabSystem; view: root }

    // Empty search state
    Rectangle {
        id: emptySearchCard
        readonly property bool shown: root.searching && !root.hasSearchResults
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        scale: shown ? 1.0 : 0.95
        transform: Translate {
            y: emptySearchCard.shown ? 0 : 8
            Behavior on y { SpringAnimation { spring: 9.0; damping: 0.72; epsilon: 0.2 } }
        }
        Behavior on opacity { NumberAnimation { duration: 170; easing.type: Easing.OutCubic } }
        Behavior on scale { SpringAnimation { spring: 9.0; damping: 0.72; epsilon: 0.002 } }
        Layout.fillWidth: true
        Layout.preferredHeight: shown ? 120 : 0
        radius: Theme.radiusMedium
        color: Theme.alpha(Theme.surfaceContainerLow, 0.72)
        border.width: 1
        border.color: Theme.glassBorder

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
                text: "No settings matching \"" + root.searchQuery.trim() + "\""
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 12
            }
        }
    }
}
