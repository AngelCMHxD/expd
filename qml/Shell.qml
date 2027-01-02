import QtQuick
import "theme"
import "components"

QtObject {
    id: shellRoot

    property string activeOverlay: ""

    function isTopShadeName(name) {
        return name === "calendar"
            || name === "media"
            || name === "mediaVolume"
            || name === "keyboard"
            || name === "notifications"
            || name === "qs"
            || String(name || "").startsWith("plugin:");
    }

    function isBottomOverlayName(name) {
        return name === "launcher"
            || name === "wallpapers"
            || name === "session";
    }

    readonly property bool isTopShade: isTopShadeName(activeOverlay)
    readonly property bool isBottomOverlay: isBottomOverlayName(activeOverlay)

    // Lazy dynamic instances — compiled & created on first use, destroyed on close + Core.trimHeap().
    property var _compCache: ({})

    function loadComp(relPath) {
        if (_compCache[relPath]) return _compCache[relPath];
        const comp = Qt.createComponent(relPath, Component.PreferSynchronous, shellRoot);
        if (comp.status === Component.Ready) {
            _compCache[relPath] = comp;
            return comp;
        }
        console.warn("Shell.qml: failed to load", relPath, comp.errorString());
        return null;
    }

    function createLazy(relPath, props) {
        const comp = loadComp(relPath);
        if (!comp) return null;
        return comp.createObject(shellRoot, props || {});
    }

    property var shadeWin: null
    property real mediaVolumeAnchorX: -1
    property var pluginPopupSpec: null
    property var barTipWin: null
    property var bottomWin: null
    property string requestedBottomScreen: ""
    property string lastPointerScreen: ""
    property string _lastFocusKey: ""
    property var extraDocks: []
    property var settingsWin: null
    property string lastSettingsTab: Core.lastSettingsTab() || "general"
    property var captureWins: []
    property QtObject captureSession: QtObject {
        property string mode: "screenshot"
        property bool ready: false
        property bool errorState: false
        property int freezeSeq: 0
        property real virtualX: 0
        property real virtualY: 0
        property real virtualW: 1920
        property real virtualH: 1080
        property bool selecting: false
        property bool hasSelection: false
        property real startX: 0
        property real startY: 0
        property real selX: 0
        property real selY: 0
        property real selW: 0
        property real selH: 0
        property bool springEnabled: true
        property string activeTool: "select"
        property string prevToolBeforeEyedrop: "pen"
        property string activeColor: "#FF4D4F"
        property real strokeWidth: 4
        property int nextStampNum: 1
        property var annotations: []
        property var redoStack: []
        property var currentStroke: null
        property bool shapeSpringEnabled: true
        property real visShapeX2: 0
        property real visShapeY2: 0
        property int annoTick: 0
        property string activeScreenName: ""
    }
    property Timer captureFreezeTimer: Timer {
        repeat: false
        onTriggered: shellRoot.executeCaptureFreeze()
    }
    property var recPillWin: null
    property var polkitWin: null
    property var clipWin: null
    property var emojiWin: null
    property var lockWins: []

    property Timer lockRetryTimer: Timer {
        interval: 1000
        repeat: false
        property int attempts: 0
        onTriggered: {
            if (Core.lockState && Core.lockState.locked && shellRoot.lockWins.length === 0) {
                shellRoot.ensureLockScreens();
            }
        }
    }

    property Timer surfaceRetryTimer: Timer {
        interval: 1500
        repeat: false
        property int attempts: 0
        onTriggered: {
            shellRoot.syncTopBar();
            shellRoot.syncBottomDock("");
            shellRoot.syncExtraDocks();
        }
    }

    function scheduleSurfaceRetry() {
        if (surfaceRetryTimer.attempts < 5) {
            surfaceRetryTimer.attempts = surfaceRetryTimer.attempts + 1;
            surfaceRetryTimer.restart();
        }
    }

    function ensureLockScreens() {
        if (shellRoot.lockWins && shellRoot.lockWins.length > 0) return;
        shellRoot.closeOverlay();
        if (shellRoot.menuWin) shellRoot.menuWin.closeMenu();
        const screens = Qt.application.screens;
        const created = [];
        const count = (screens && screens.length > 0) ? screens.length : 1;
        let primaryIdx = 0;
        if (screens && screens.length > 1) {
            let found = -1;
            for (let j = 0; j < screens.length; j++) {
                if (screens[j] && screens[j].virtualX === 0 && screens[j].virtualY === 0) {
                    found = j;
                    break;
                }
            }
            if (found < 0 && shellRoot.topBar && shellRoot.topBar.screen) {
                const tbName = String(shellRoot.topBar.screen.name || "");
                for (let j = 0; j < screens.length; j++) {
                    if (screens[j] && String(screens[j].name || "") === tbName) {
                        found = j;
                        break;
                    }
                }
            }
            if (found >= 0) primaryIdx = found;
        }
        for (let i = 0; i < count; i++) {
            const scrName = (screens && i < screens.length && screens[i]) ? String(screens[i].name || "") : "";
            const obj = shellRoot.createLazy("components/LockScreen.qml", {
                targetScreenName: scrName,
                isSecondary: i !== primaryIdx
            });
            if (obj) {
                created.push(obj);
                obj.unlockedDone.connect(() => {
                    if (Core.lockState && Core.lockState.locked) return;
                    shellRoot.lockWins = (shellRoot.lockWins || []).filter(w => w !== obj);
                    obj.destroy();
                    if (shellRoot.lockWins.length === 0) {
                        Core.trimHeap();
                    }
                });
                obj.graphicsContextFailed.connect(() => {
                    const had = (shellRoot.lockWins || []).indexOf(obj) >= 0;
                    if (had) {
                        shellRoot.lockWins = (shellRoot.lockWins || []).filter(w => w !== obj);
                        obj.destroy();
                        Core.trimHeap();
                    }
                    if (Core.lockState && Core.lockState.locked && lockRetryTimer.attempts < 5) {
                        lockRetryTimer.attempts = lockRetryTimer.attempts + 1;
                        lockRetryTimer.restart();
                    }
                });
            }
        }
        shellRoot.lockWins = created;
    }

    function hasScreenName(name) {
        if (!name || name.length === 0) return false;
        const screens = Qt.application.screens || [];
        for (let i = 0; i < screens.length; i++) {
            if (screens[i] && String(screens[i].name || "") === name) return true;
        }
        return false;
    }

    function focusedOutputName() {
        const umb = Core.umbriel || ({});
        if (umb.focusedOutput && String(umb.focusedOutput).length > 0) {
            return String(umb.focusedOutput);
        }
        const wins = umb.windows || [];
        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            if (w && w.active && w.focused && w.output) {
                return String(w.output);
            }
        }
        const wss = umb.workspaces || [];
        for (let i = 0; i < wss.length; i++) {
            const ws = wss[i];
            if (ws && ws.focused && ws.output) {
                return String(ws.output);
            }
        }
        return "";
    }

    function notePointerScreen(name) {
        const s = name ? String(name) : "";
        if (s.length > 0 && hasScreenName(s)) {
            shellRoot.lastPointerScreen = s;
        }
    }

    function preferredBottomOutput() {
        if (hasScreenName(shellRoot.lastPointerScreen)) {
            return shellRoot.lastPointerScreen;
        }
        const fo = shellRoot.focusedOutputName();
        if (hasScreenName(fo)) {
            return fo;
        }
        return shellRoot.primaryScreenName();
    }

    function primaryScreenName() {
        const screens = Qt.application.screens || [];
        if (screens.length === 0) return "";
        const pi = findPrimaryScreenIndex(screens);
        return (screens[pi] && screens[pi].name) ? String(screens[pi].name) : "";
    }

    property var unpinnedDockOrder: []

    function syncTopBar() {
        const want = !Core.config || Core.config.featureTopBar !== false;
        if (want && !shellRoot.topBar) {
            const obj = createLazy("components/TopBar.qml", {
                activeOverlay: Qt.binding(() => shellRoot.activeOverlay)
            });
            if (obj) {
                obj.toggleOverlay.connect(name => shellRoot.toggleOverlay(name));
                obj.toggleMediaVolume.connect(anchorX => shellRoot.toggleMediaVolume(anchorX));
                obj.closeOverlay.connect(() => shellRoot.closeOverlay());
                obj.openPluginPopup.connect((slotRef, popupUrl, api, anchorX, reloadSeq) => shellRoot.openPluginPopup(slotRef, popupUrl, api, anchorX, reloadSeq));
                obj.togglePluginPopup.connect((slotRef, popupUrl, api, anchorX, reloadSeq) => shellRoot.togglePluginPopup(slotRef, popupUrl, api, anchorX, reloadSeq));
                obj.tooltipRequested.connect((text, anchorX, fromBottom, barH) => shellRoot.showBarTooltip(text, anchorX, fromBottom, barH));
                obj.tooltipDismissed.connect(immediate => shellRoot.hideBarTooltip(immediate));
                obj.graphicsContextFailed.connect(() => {
                    if (shellRoot.topBar === obj) {
                        shellRoot.topBar = null;
                        obj.destroy();
                        Core.trimHeap();
                        shellRoot.scheduleSurfaceRetry();
                    }
                });
                shellRoot.topBar = obj;
            }
        } else if (!want && shellRoot.topBar) {
            const old = shellRoot.topBar;
            shellRoot.topBar = null;
            old.destroy();
            Core.trimHeap();
        }
    }

    function syncBottomDock(screenName) {
        const wantDock = !Core.config || String(Core.config.dockMode || "popup") !== "off";
        if (!wantDock) {
            if (shellRoot.bottomDock) {
                const old = shellRoot.bottomDock;
                shellRoot.bottomDock = null;
                old.destroy();
                Core.trimHeap();
            }
            return;
        }
        const desired = (screenName && screenName.length > 0) ? String(screenName) : primaryScreenName();
        if (shellRoot.bottomDock && shellRoot.bottomDock.targetScreenName === desired) {
            return;
        }
        const prev = shellRoot.bottomDock;
        shellRoot.bottomDock = null;
        if (prev) prev.destroy();
        const props = {
            bottomOverlayOpen: Qt.binding(() =>
                (shellRoot.activeOverlay === "launcher"
                || shellRoot.activeOverlay === "wallpapers"
                || shellRoot.activeOverlay === "session")
                && Boolean(shellRoot.bottomWin)
                && (!shellRoot.bottomWin.targetScreenName || shellRoot.bottomWin.targetScreenName === desired)
            ),
            suppressHover: Qt.binding(() => Core.sideBySide && shellRoot.isTopShade),
            sharedUnpinnedOrder: Qt.binding(() => shellRoot.unpinnedDockOrder)
        };
        if (desired.length > 0) {
            props.targetScreenName = desired;
        }
        const obj = createLazy("components/BottomDock.qml", props);
        if (obj) {
            obj.toggleLauncher.connect(() => {
                if (desired.length > 0) shellRoot.requestedBottomScreen = desired;
                shellRoot.toggleOverlay("launcher");
            });
            obj.requestAppMenu.connect((appId, pinned, wins, anchorX) => shellRoot.openDockAppMenu(appId, pinned, wins, anchorX, desired));
            obj.unpinnedOrderEdited.connect(order => { shellRoot.unpinnedDockOrder = order; });
            obj.tooltipRequested.connect((text, anchorX, dockH, scrName) => shellRoot.showBarTooltip(text, anchorX, true, dockH, scrName));
            obj.tooltipHidden.connect(imm => shellRoot.hideBarTooltip(imm));
            obj.graphicsContextFailed.connect(() => {
                if (shellRoot.bottomDock === obj) {
                    shellRoot.bottomDock = null;
                    obj.destroy();
                    Core.trimHeap();
                    shellRoot.scheduleSurfaceRetry();
                }
            });
            shellRoot.bottomDock = obj;
        }
    }

    function syncExtraDocks() {
        const dockEnabled = !Core.config || String(Core.config.dockMode || "popup") !== "off";
        const wantAll = dockEnabled && Boolean(Core.config && Core.config.dockAllMonitors);
        const screens = Qt.application.screens || [];
        const primaryName = shellRoot.primaryScreenName();
        const desired = [];
        if (wantAll && screens.length > 1) {
            for (let i = 0; i < screens.length; i++) {
                const scr = screens[i];
                const scrName = (scr && scr.name) ? String(scr.name) : "";
                if (scrName && scrName !== primaryName) desired.push(scrName);
            }
        }
        const cur = extraDocks || [];
        const same = cur.length === desired.length && cur.every((d, idx) => d && d.targetScreenName === desired[idx]);
        if (same) return;
        for (let i = 0; i < cur.length; i++) {
            if (cur[i]) cur[i].destroy();
        }
        const created = [];
        for (let i = 0; i < desired.length; i++) {
            const scrName = desired[i];
            const obj = createLazy("components/BottomDock.qml", {
                targetScreenName: scrName,
                bottomOverlayOpen: Qt.binding(() =>
                    (shellRoot.activeOverlay === "launcher"
                    || shellRoot.activeOverlay === "wallpapers"
                    || shellRoot.activeOverlay === "session")
                    && Boolean(shellRoot.bottomWin)
                    && shellRoot.bottomWin.targetScreenName === scrName
                ),
                suppressHover: Qt.binding(() => Core.sideBySide && shellRoot.isTopShade),
                sharedUnpinnedOrder: Qt.binding(() => shellRoot.unpinnedDockOrder)
            });
            if (obj) {
                obj.toggleLauncher.connect(() => {
                    shellRoot.requestedBottomScreen = scrName;
                    shellRoot.toggleOverlay("launcher");
                });
                obj.requestAppMenu.connect((appId, pinned, wins, anchorX) => shellRoot.openDockAppMenu(appId, pinned, wins, anchorX, scrName));
                obj.unpinnedOrderEdited.connect(order => { shellRoot.unpinnedDockOrder = order; });
                obj.tooltipRequested.connect((text, anchorX, dockH, scrName2) => shellRoot.showBarTooltip(text, anchorX, true, dockH, scrName2));
                obj.tooltipHidden.connect(imm => shellRoot.hideBarTooltip(imm));
                obj.graphicsContextFailed.connect(() => {
                    const list = shellRoot.extraDocks || [];
                    if (list.indexOf(obj) >= 0) {
                        shellRoot.extraDocks = list.filter(d => d !== obj);
                        obj.destroy();
                        Core.trimHeap();
                        shellRoot.scheduleSurfaceRetry();
                    }
                });
                created.push(obj);
            }
        }
        extraDocks = created;
    }

    Component.onCompleted: {
        if (Core.lockState && Core.lockState.locked) {
            shellRoot.ensureLockScreens();
        }
        shellRoot.syncTopBar();
        shellRoot.syncBottomDock("");
        Qt.callLater(shellRoot.syncExtraDocks);
        const reopenTab = String(Core.reopenSettingsTab || "");
        if (reopenTab.length > 0 && !(Core.lockState && Core.lockState.locked)) {
            Qt.callLater(() => shellRoot.openSettings(reopenTab));
        }
    }

    property Connections _dockMonitorConn: Connections {
        target: Core
        function onConfigChanged() {
            const c = Core.config || ({});
            shellRoot.surfaceRetryTimer.attempts = 0;
            shellRoot.syncTopBar();
            shellRoot.syncBottomDock("");
            shellRoot.syncExtraDocks();
            if (c.featureScreenshots === false && shellRoot.captureWins && shellRoot.captureWins.length > 0) {
                shellRoot.closeAllCapture();
            }
            if (c.featureClipboard === false && shellRoot.clipWin) {
                const oldClip = shellRoot.clipWin;
                shellRoot.clipWin = null;
                oldClip.destroy();
                Core.trimHeap();
            }
            if (c.featureEmoji === false && shellRoot.emojiWin) {
                const oldEmoji = shellRoot.emojiWin;
                shellRoot.emojiWin = null;
                oldEmoji.destroy();
                Core.trimHeap();
            }
            if (c.featureOsd === false && shellRoot.osdWin) {
                const oldOsd = shellRoot.osdWin;
                shellRoot.osdWin = null;
                oldOsd.destroy();
                Core.trimHeap();
            }
            if (c.featureNotifications === false) {
                if (shellRoot.toastWin) {
                    const oldToast = shellRoot.toastWin;
                    shellRoot.toastWin = null;
                    oldToast.destroy();
                    Core.trimHeap();
                }
                if (shellRoot.activeOverlay === "notifications") {
                    shellRoot.closeOverlay();
                }
            }
            if (c.featureWallpapers === false && shellRoot.activeOverlay === "wallpapers") {
                shellRoot.closeOverlay();
            }
            if (c.featurePlugins === false && String(shellRoot.activeOverlay || "").startsWith("plugin:")) {
                shellRoot.closeOverlay();
            }
        }
    }

    property Connections _screensMonitorConn: Connections {
        target: Qt.application
        function onScreensChanged() {
            shellRoot.surfaceRetryTimer.attempts = 0;
            if (shellRoot.lastPointerScreen.length > 0 && !shellRoot.hasScreenName(shellRoot.lastPointerScreen)) {
                shellRoot.lastPointerScreen = "";
            }
            const primaryName = shellRoot.primaryScreenName();
            if (!shellRoot.bottomDock || shellRoot.bottomDock.targetScreenName !== primaryName) {
                shellRoot.syncBottomDock(primaryName);
            }
            shellRoot.syncExtraDocks();
        }
    }

    property Connections _umbrielFocusConn: Connections {
        target: Core
        function onUmbrielChanged() {
            const umb = Core.umbriel || ({});
            const fo = shellRoot.focusedOutputName();
            if (!fo || fo.length === 0) return;
            const winId = umb.focusedWindowId ? String(umb.focusedWindowId) : "";
            const wsId = umb.focusedWorkspaceId ? String(umb.focusedWorkspaceId) : "";
            // Ignore transient window-focus drops caused by our own exclusive overlay grabbing keyboard focus.
            if (shellRoot.activeOverlay.length > 0 && winId.length === 0
                && shellRoot._lastFocusKey.startsWith(fo + "|" + wsId + "|")) {
                return;
            }
            const key = fo + "|" + wsId + "|" + winId;
            if (key !== shellRoot._lastFocusKey) {
                shellRoot._lastFocusKey = key;
                shellRoot.lastPointerScreen = fo;
                Core.resetPointerMotionBudget();
            }
        }
        function onPointerScreenActivated(screenName) {
            shellRoot.notePointerScreen(screenName);
        }
    }
    property var osdWin: null
    property var toastWin: null
    property var menuWin: null

    function findPrimaryScreenIndex(screens) {
        if (!screens || screens.length <= 1) return 0;
        for (let j = 0; j < screens.length; j++) {
            if (screens[j] && screens[j].virtualX === 0 && screens[j].virtualY === 0) return j;
        }
        if (shellRoot.topBar && shellRoot.topBar.screen) {
            const tbName = String(shellRoot.topBar.screen.name || "");
            for (let j = 0; j < screens.length; j++) {
                if (screens[j] && String(screens[j].name || "") === tbName) return j;
            }
        }
        return 0;
    }

    function closeAllCapture() {
        captureFreezeTimer.stop();
        const wins = captureWins || [];
        captureWins = [];
        for (let i = 0; i < wins.length; i++) {
            if (wins[i]) wins[i].destroy();
        }
        captureSession.ready = false;
        captureSession.errorState = false;
        Core.clearFrozenFrame();
        Core.trimHeap();
    }

    function retakeAllCapture(delayMs) {
        captureFreezeTimer.stop();
        captureSession.ready = false;
        captureSession.errorState = false;
        captureSession.hasSelection = false;
        captureSession.selecting = false;
        captureSession.selW = 0;
        captureSession.selH = 0;
        for (let i = 0; i < captureWins.length; i++) {
            if (captureWins[i]) captureWins[i].layerVisible = false;
        }
        captureFreezeTimer.interval = Math.max(80, delayMs || 80);
        captureFreezeTimer.restart();
    }

    function executeCaptureFreeze() {
        const ok = Core.captureFreezeDesktop("/tmp/expressive-capture-frame");
        const vb = Core.captureVirtualBounds();
        if (ok && vb && vb.width > 0 && vb.height > 0) {
            captureSession.virtualX = Number(vb.x || 0);
            captureSession.virtualY = Number(vb.y || 0);
            captureSession.virtualW = Number(vb.width || 1920);
            captureSession.virtualH = Number(vb.height || 1080);
            captureSession.freezeSeq = captureSession.freezeSeq + 1;
            captureSession.ready = true;
            captureSession.errorState = false;
        } else {
            captureSession.ready = false;
            captureSession.errorState = true;
        }
        for (let i = 0; i < captureWins.length; i++) {
            if (captureWins[i]) {
                captureWins[i].layerVisible = true;
                captureWins[i].onFreezeUpdated();
            }
        }
    }

    function openCapture(mode) {
        if (Core.config && Core.config.featureScreenshots === false) return;
        closeOverlay();
        if (shadeWin) shadeWin.layerVisible = false;
        if (menuWin) menuWin.closeMenu();
        if (captureWins && captureWins.length > 0) {
            closeAllCapture();
        }
        const m = mode || "screenshot";
        const screens = Qt.application.screens;
        const count = (screens && screens.length > 0) ? screens.length : 1;
        const primaryIdx = findPrimaryScreenIndex(screens);
        const primaryName = (screens && primaryIdx < screens.length && screens[primaryIdx]) ? String(screens[primaryIdx].name || "") : "";

        captureSession.mode = m;
        captureSession.ready = false;
        captureSession.errorState = false;
        captureSession.selecting = false;
        captureSession.hasSelection = false;
        captureSession.startX = 0;
        captureSession.startY = 0;
        captureSession.selX = 0;
        captureSession.selY = 0;
        captureSession.selW = 0;
        captureSession.selH = 0;
        captureSession.springEnabled = true;
        captureSession.activeTool = "select";
        captureSession.prevToolBeforeEyedrop = "pen";
        captureSession.activeColor = "#FF4D4F";
        captureSession.strokeWidth = 4;
        captureSession.nextStampNum = 1;
        captureSession.annotations = [];
        captureSession.redoStack = [];
        captureSession.currentStroke = null;
        captureSession.annoTick = 0;
        captureSession.activeScreenName = primaryName;

        const created = [];
        for (let i = 0; i < count; i++) {
            const scr = (screens && i < screens.length) ? screens[i] : null;
            const scrName = scr ? String(scr.name || "") : "";
            const obj = createLazy("components/CaptureOverlay.qml", {
                mode: m,
                targetScreenName: scrName,
                screenX: scr ? Number(scr.virtualX || 0) : 0,
                screenY: scr ? Number(scr.virtualY || 0) : 0,
                isPrimaryCapture: i === primaryIdx,
                session: shellRoot.captureSession,
                layerVisible: false
            });
            if (obj) {
                obj.closedDone.connect(() => shellRoot.closeAllCapture());
                obj.retakeRequested.connect(ms => shellRoot.retakeAllCapture(ms));
                obj.graphicsContextFailed.connect(() => shellRoot.closeAllCapture());
                created.push(obj);
            }
        }
        captureWins = created;
        if (m === "record") {
            // Live selection over the real desktop (no frozen screenshot frame)
            let minX = 0, minY = 0, maxX = 1920, maxY = 1080;
            if (screens && screens.length > 0) {
                minX = Number(screens[0].virtualX || 0);
                minY = Number(screens[0].virtualY || 0);
                maxX = minX + Number(screens[0].width || 1920);
                maxY = minY + Number(screens[0].height || 1080);
                for (let i = 1; i < screens.length; i++) {
                    const s = screens[i];
                    if (!s) continue;
                    const sx = Number(s.virtualX || 0);
                    const sy = Number(s.virtualY || 0);
                    minX = Math.min(minX, sx);
                    minY = Math.min(minY, sy);
                    maxX = Math.max(maxX, sx + Number(s.width || 0));
                    maxY = Math.max(maxY, sy + Number(s.height || 0));
                }
            }
            captureSession.virtualX = minX;
            captureSession.virtualY = minY;
            captureSession.virtualW = Math.max(1, maxX - minX);
            captureSession.virtualH = Math.max(1, maxY - minY);
            captureSession.ready = true;
            for (let i = 0; i < created.length; i++) {
                if (created[i]) created[i].layerVisible = true;
            }
            return;
        }
        const delaySec = Number((Core.config && Core.config.screenshotDelaySec) || 0);
        captureFreezeTimer.interval = Math.max(16, m === "screenshot" ? (delaySec * 1000) : 16);
        captureFreezeTimer.restart();
    }

    property double settingsOpeningMs: 0

    function normalizeSettingsTab(tab) {
        const raw = (tab !== undefined && tab !== null) ? String(tab).trim() : "";
        let t = raw.length > 0 ? raw : (shellRoot.lastSettingsTab || Core.lastSettingsTab() || "general");
        const low = t.toLowerCase();
        if (low === "bardock" || low === "bar" || low === "topbar") return "bar";
        if (low === "dock" || low === "taskbar") return "dock";
        if (low === "nightlight" || low === "night") return "nightLight";
        if (low === "sound" || low === "sounds" || low === "audio") return "sounds";
        if (low === "screenshot" || low === "screenshots") return "screenshots";
        if (low === "template" || low === "templates") return "templates";
        if (low === "display" || low === "displays" || low === "monitor" || low === "monitors" || low === "outputs") return "displays";
        if (low === "umbriel" || low === "compositor") return "compositor";
        return t;
    }

    function findSettingsCompositorWindow() {
        const wins = (Core.umbriel && Core.umbriel.windows) ? Core.umbriel.windows : [];
        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            if (w && (String(w.title || "") === "expd Settings" || String(w.appId || "").toLowerCase() === "expd")) {
                return w;
            }
        }
        return null;
    }

    function openSettings(tab) {
        closeOverlay();
        if (menuWin) menuWin.closeMenu();
        const t = normalizeSettingsTab(tab);
        shellRoot.lastSettingsTab = t;
        Core.saveLastSettingsTab(t);

        if (settingsWin) {
            const w = findSettingsCompositorWindow();
            const focusedWs = String((Core.umbriel && Core.umbriel.focusedWorkspaceId) || "");
            const onOtherWorkspace = Boolean(w && focusedWs && w.workspace && String(w.workspace) !== focusedWs);
            const openingInFlight = (Date.now() - shellRoot.settingsOpeningMs) < 1500;

            settingsWin.selectTab(t);
            settingsWin.raise();
            settingsWin.requestActivate();

            if (!w && !openingInFlight) {
                // Compositor window genuinely disappeared after initial map grace window; recreate.
                const old = settingsWin;
                settingsWin = null;
                old.destroy();
            } else {
                const payload = { initialPresent: false };
                if (onOtherWorkspace && focusedWs) {
                    payload.moveToWorkspace = focusedWs;
                }
                Core.dispatch("umbriel.presentSettings", payload);
                return;
            }
        }

        const obj = createLazy("components/SettingsWindow.qml", { activeTab: t });
        if (obj) {
            shellRoot.settingsOpeningMs = Date.now();
            obj.requestOpenOverlay.connect(name => shellRoot.openOverlay(name));
            obj.requestOpenQsPage.connect(page => shellRoot.openQsPage(page));
            obj.requestCapture.connect(mode => shellRoot.openCapture(mode));
            obj.activeTabChanged.connect(() => {
                const next = String(obj.activeTab || "").trim();
                if (next.length > 0) {
                    shellRoot.lastSettingsTab = next;
                    Core.saveLastSettingsTab(next);
                }
            });
            obj.closedDone.connect(() => {
                if (shellRoot.settingsWin === obj) shellRoot.settingsWin = null;
                obj.visible = false;
                obj.close();
                Qt.callLater(() => obj.destroy());
                Core.trimHeap();
            });
            settingsWin = obj;
            Core.dispatch("umbriel.presentSettings", { initialPresent: true });
        }
    }

    function toggleSettings(tab) {
        if (settingsWin) {
            const w = findSettingsCompositorWindow();
            const focusedWs = String((Core.umbriel && Core.umbriel.focusedWorkspaceId) || "");
            const onSameWorkspace = !w || !focusedWs || !w.workspace || String(w.workspace) === focusedWs;
            const isVisibleOnScreen = w ? Boolean(w.visible && !w.minimized) : Boolean(settingsWin.visible);
            const isFocused = Boolean((w && w.active && w.focused) || settingsWin.active);
            const hasRequestedTab = Boolean(tab && String(tab).trim().length > 0);
            const normalizedTab = hasRequestedTab ? normalizeSettingsTab(tab) : "";
            const tabMatches = !hasRequestedTab || String(settingsWin.activeTab || "") === normalizedTab;
            if (isFocused && onSameWorkspace && isVisibleOnScreen && tabMatches) {
                const obj = settingsWin;
                settingsWin = null;
                obj.visible = false;
                obj.close();
                Qt.callLater(() => obj.destroy());
                Core.trimHeap();
            } else {
                openSettings(tab);
            }
        } else {
            openSettings(tab);
        }
    }

    // OSD startup arming (suppresses initial PipeWire / Backlight state burst at boot)
    property bool osdArmed: false
    property real lastVolume: -1
    property bool lastMuted: false
    property bool lastMicMuted: false
    property real lastBrightness: -1

    function isOverlayFeatureEnabled(name) {
        const c = Core.config || ({});
        if (name === "notifications" && c.featureNotifications === false) return false;
        if (name === "wallpapers" && c.featureWallpapers === false) return false;
        if (String(name || "").startsWith("plugin:") && c.featurePlugins === false) return false;
        return true;
    }

    function toggleOverlay(name) {
        if (!isOverlayFeatureEnabled(name)) return;
        if (menuWin) menuWin.closeMenu();
        if (activeOverlay === name) {
            if (isBottomOverlayName(name)
                && requestedBottomScreen.length > 0
                && bottomWin
                && (bottomWin.targetScreenName || primaryScreenName()) !== requestedBottomScreen) {
                const nextScreen = requestedBottomScreen;
                activeOverlay = "";
                requestedBottomScreen = nextScreen;
                activeOverlay = name;
                return;
            }
            requestedBottomScreen = "";
            activeOverlay = "";
            return;
        }
        activeOverlay = name;
    }

    function showBarTooltip(text, anchorX, fromBottom, barH, screenName) {
        if (!text || String(text).trim().length === 0) {
            hideBarTooltip(true);
            return;
        }
        if (activeOverlay.length > 0 && !fromBottom) return;
        const targetScr = screenName ? String(screenName) : "";
        if (barTipWin && String(barTipWin.targetScreenName || "") !== targetScr) {
            const old = barTipWin;
            barTipWin = null;
            old.destroy();
        }
        if (!barTipWin) {
            const props = {};
            if (targetScr.length > 0) props.targetScreenName = targetScr;
            const obj = createLazy("components/ShellToolTip.qml", props);
            if (obj) {
                obj.graphicsContextFailed.connect(() => {
                    if (shellRoot.barTipWin === obj) {
                        shellRoot.barTipWin = null;
                        obj.destroy();
                        Core.trimHeap();
                    }
                });
                barTipWin = obj;
            }
        }
        if (barTipWin) {
            barTipWin.show(text, anchorX, fromBottom, barH);
        }
    }

    function hideBarTooltip(immediate) {
        if (barTipWin) {
            barTipWin.hide(Boolean(immediate));
        }
    }

    function openOverlay(name) {
        if (!isOverlayFeatureEnabled(name)) return;
        if (menuWin) menuWin.closeMenu();
        activeOverlay = name;
    }

    function toggleMediaVolume(anchorX) {
        if (menuWin) menuWin.closeMenu();
        mediaVolumeAnchorX = anchorX;
        if (shadeWin) shadeWin.mediaVolumeAnchorX = anchorX;
        toggleOverlay("mediaVolume");
    }

    function openPluginPopup(slotRef, popupUrl, api, anchorX, reloadSeq) {
        if (menuWin) menuWin.closeMenu();
        const spec = {
            slotRef: slotRef,
            popupUrl: popupUrl,
            api: api,
            anchorX: anchorX,
            reloadSeq: reloadSeq
        };
        pluginPopupSpec = spec;
        if (shadeWin) {
            shadeWin.pluginPopupSpec = spec;
        }
        activeOverlay = slotRef;
    }

    function togglePluginPopup(slotRef, popupUrl, api, anchorX, reloadSeq) {
        if (activeOverlay === slotRef) {
            closeOverlay();
        } else {
            openPluginPopup(slotRef, popupUrl, api, anchorX, reloadSeq);
        }
    }

    // Open Quick Settings directly on a subpage (`wifi`, `bluetooth`, `audio`, `sysmon`, ...)
    function openQsPage(page) {
        if (menuWin) menuWin.closeMenu();
        if (shadeWin) {
            shadeWin.qsInitialPage = "";
            shadeWin.qsInitialPage = page;
        }
        if (activeOverlay !== "qs") {
            activeOverlay = "qs";
            if (shadeWin) {
                shadeWin.qsInitialPage = "";
                shadeWin.qsInitialPage = page;
            }
        }
    }

    function toggleQsPage(page) {
        if (activeOverlay === "qs" && shadeWin && shadeWin.qsActivePage === page) {
            closeOverlay();
        } else {
            openQsPage(page);
        }
    }

    function closeOverlay() {
        requestedBottomScreen = "";
        activeOverlay = "";
    }

    onActiveOverlayChanged: {
        if (activeOverlay.length > 0) {
            hideBarTooltip(true);
        }
        if (isTopShadeName(activeOverlay)) {
            if (!shadeWin) {
                const obj = createLazy("components/TopMorphShade.qml", {
                    activeShade: activeOverlay,
                    mediaVolumeAnchorX: shellRoot.mediaVolumeAnchorX,
                    pluginPopupSpec: shellRoot.pluginPopupSpec
                });
                if (obj) {
                    obj.requestClose.connect(() => shellRoot.closeOverlay());
                    obj.requestOpenOverlay.connect(name => shellRoot.openOverlay(name));
                    obj.requestOpenSettings.connect(tab => shellRoot.openSettings(tab));
                    obj.requestCapture.connect(mode => shellRoot.openCapture(mode));
                    obj.closedDone.connect(() => {
                        if (shellRoot.shadeWin === obj) shellRoot.shadeWin = null;
                        if (shellRoot.activeOverlay === "") shellRoot.pluginPopupSpec = null;
                        obj.destroy();
                        Core.trimHeap();
                    });
                    obj.graphicsContextFailed.connect(() => {
                        if (shellRoot.shadeWin === obj) {
                            shellRoot.shadeWin = null;
                            if (shellRoot.isTopShadeName(shellRoot.activeOverlay)) {
                                shellRoot.activeOverlay = "";
                            }
                            if (shellRoot.activeOverlay === "") {
                                shellRoot.pluginPopupSpec = null;
                            }
                            obj.destroy();
                            Core.trimHeap();
                        }
                    });
                    shadeWin = obj;
                }
            } else {
                shadeWin.mediaVolumeAnchorX = shellRoot.mediaVolumeAnchorX;
                shadeWin.pluginPopupSpec = shellRoot.pluginPopupSpec;
                shadeWin.activeShade = activeOverlay;
            }
        } else if (shadeWin) {
            shadeWin.activeShade = "";
        }

        if (isBottomOverlayName(activeOverlay)) {
            let targetOut = shellRoot.requestedBottomScreen;
            shellRoot.requestedBottomScreen = "";
            const lmon = (Core.config && Core.config.launcherMonitor) ? String(Core.config.launcherMonitor) : "primary";
            if (!targetOut) {
                targetOut = (lmon === "active") ? shellRoot.preferredBottomOutput() : shellRoot.primaryScreenName();
            }
            if (!targetOut || !shellRoot.hasScreenName(targetOut)) {
                targetOut = shellRoot.primaryScreenName();
            }
            const curOut = bottomWin ? (bottomWin.targetScreenName || shellRoot.primaryScreenName()) : "";
            if (bottomWin && targetOut && curOut !== targetOut) {
                bottomWin.destroy();
                bottomWin = null;
            }
            // Recreate single dock on the same monitor as the launcher/bottom overlay
            // (wlr-layer-shell binds wl_output at surface creation time).
            if (!Boolean(Core.config && Core.config.dockAllMonitors) && targetOut && targetOut.length > 0) {
                shellRoot.syncBottomDock(targetOut);
            }
            if (!bottomWin) {
                const props = { activeOverlay: activeOverlay };
                if (targetOut && targetOut.length > 0) {
                    props.targetScreenName = targetOut;
                }
                const obj = createLazy("components/BottomMorphShade.qml", props);
                if (obj) {
                    obj.requestClose.connect(() => shellRoot.closeOverlay());
                    obj.requestOpenOverlay.connect(name => shellRoot.openOverlay(name));
                    obj.requestOpenSettings.connect(tab => shellRoot.openSettings(tab));
                    obj.requestCapture.connect(mode => shellRoot.openCapture(mode));
                    obj.requestAppMenu.connect((appId, pinned, wins, anchorX) => shellRoot.openDockAppMenu(appId, pinned, wins, anchorX, obj.targetScreenName || ""));
                    obj.closedDone.connect(() => {
                        const isCurrent = (shellRoot.bottomWin === obj);
                        if (isCurrent) shellRoot.bottomWin = null;
                        obj.destroy();
                        // Return single dock back to the primary screen after overlay closes
                        if (isCurrent && !shellRoot.bottomWin && !Boolean(Core.config && Core.config.dockAllMonitors)) {
                            shellRoot.syncBottomDock("");
                        }
                        Core.trimHeap();
                    });
                    obj.graphicsContextFailed.connect(() => {
                        const isCurrent = (shellRoot.bottomWin === obj);
                        if (isCurrent) {
                            shellRoot.bottomWin = null;
                            if (shellRoot.isBottomOverlayName(shellRoot.activeOverlay)) {
                                shellRoot.activeOverlay = "";
                            }
                            obj.destroy();
                            if (!shellRoot.bottomWin && !Boolean(Core.config && Core.config.dockAllMonitors)) {
                                shellRoot.syncBottomDock("");
                            }
                            Core.trimHeap();
                        }
                    });
                    bottomWin = obj;
                }
            } else {
                bottomWin.activeOverlay = activeOverlay;
            }
        } else if (bottomWin) {
            bottomWin.activeOverlay = "";
        }
    }

    function triggerOsd(iconName, val, muted, label) {
        if (Core.config && Core.config.featureOsd === false) return;
        if (!osdArmed) return;
        if (activeOverlay === "qs") return; // Don't double-flash OSD while dragging QS sliders
        if (!osdWin) {
            const obj = createLazy("components/OsdPopup.qml", {
                osdIconName: iconName,
                osdValue: Math.max(0, Math.min(1, val)),
                osdIsMuted: muted,
                osdLabel: label || (Math.round(Math.max(0, Math.min(1, val)) * 100) + "%"),
                active: true
            });
            if (obj) {
                obj.closedDone.connect(() => {
                    if (shellRoot.osdWin === obj) shellRoot.osdWin = null;
                    obj.destroy();
                    Core.trimHeap();
                });
                obj.graphicsContextFailed.connect(() => {
                    if (shellRoot.osdWin === obj) {
                        shellRoot.osdWin = null;
                        obj.destroy();
                        Core.trimHeap();
                    }
                });
                osdWin = obj;
            }
        } else {
            osdWin.show(iconName, val, muted, label);
        }
    }

    function showContextMenu(opts) {
        closeOverlay();
        const desiredScreen = (opts && opts.targetScreenName) ? String(opts.targetScreenName) : "";
        if (menuWin && desiredScreen.length > 0 && menuWin.targetScreenName !== desiredScreen) {
            const oldMenu = menuWin;
            menuWin = null;
            oldMenu.destroy();
        }
        if (!menuWin) {
            const props = {
                rootItems: opts.items || [],
                anchorX: opts.x || 0,
                anchorY: opts.y || 0,
                pointMode: Boolean(opts.point),
                fromBottom: (opts.fromBottom !== undefined) ? opts.fromBottom : Core.sideBySide,
                menuKind: opts.kind || "tray",
                trayService: opts.service || "",
                trayMenuPath: opts.menuPath || "",
                active: true
            };
            if (desiredScreen.length > 0) {
                props.targetScreenName = desiredScreen;
            }
            const obj = createLazy("components/ContextMenu.qml", props);
            if (obj) {
                obj.requestClose.connect(() => obj.closeMenu());
                obj.itemTriggered.connect(entry => {
                    if (!entry) return;
                    if (entry.id === "launch") {
                        Core.dispatch("launcher.launch", { appId: entry.appId });
                    } else if (entry.id === "pin") {
                        Core.dispatch("dock.pinAppAt", { appId: entry.appId });
                    } else if (entry.id === "unpin") {
                        Core.dispatch("dock.unpinApp", { appId: entry.appId });
                    } else if (entry.id === "closeAll" && entry.winIds && entry.winIds.length > 0) {
                        for (let i = 0; i < entry.winIds.length; i++) {
                            Core.dispatch("umbriel.closeWindow", { id: entry.winIds[i] });
                        }
                    } else if (entry.id === "widgetsEdit") {
                        shellRoot.desktopWidgets.startEditing();
                    } else if (entry.id === "widgetsToggle") {
                        const cur = Boolean(Core.config && Core.config.desktopWidgetsVisible);
                        Core.dispatch("config.set", { desktopWidgetsVisible: !cur });
                    } else if (entry.id === "wallpapers") {
                        shellRoot.openOverlay("wallpapers");
                    } else if (entry.id === "settings") {
                        shellRoot.openSettings("");
                    }
                });
                obj.itemHoldTriggered.connect(entry => {
                    if (!entry) return;
                    if (entry.holdAction === "endTask") {
                        Core.dispatch("umbriel.endTask", {
                            appId: entry.appId || "",
                            pids: entry.pids || [],
                            winIds: entry.winIds || []
                        });
                    }
                });
                obj.closedDone.connect(() => {
                    if (shellRoot.menuWin === obj) shellRoot.menuWin = null;
                    obj.destroy();
                    Core.trimHeap();
                });
                obj.graphicsContextFailed.connect(() => {
                    if (shellRoot.menuWin === obj) {
                        shellRoot.menuWin = null;
                        obj.destroy();
                        Core.trimHeap();
                    }
                });
                menuWin = obj;
            }
        } else {
            menuWin.openMenu(opts);
        }
    }

    // Desktop right-click menu (pointer-anchored)
    function openDesktopMenu(x, y) {
        const widgets = (Core.config && Core.config.desktopWidgets) ? Core.config.desktopWidgets : [];
        const visible = Boolean(Core.config && Core.config.desktopWidgetsVisible);
        const items = [
            { id: "widgetsEdit", label: "Edit desktop widgets", glyph: "󰏫" }
        ];
        if (widgets.length > 0) {
            items.push({
                id: "widgetsToggle",
                label: visible ? "Hide desktop widgets" : "Show desktop widgets",
                glyph: visible ? "󰈉" : "󰈈"
            });
        }
        items.push({ isSeparator: true });
        items.push({ id: "wallpapers", label: "Change wallpaper", glyph: "󰸉" });
        items.push({ id: "settings", label: "Settings", glyph: "󰒓" });
        showContextMenu({ kind: "custom", point: true, x: x, y: y, items: items });
    }

    function openDockAppMenu(appId, pinned, wins, anchorX, targetScreenName) {
        const items = [
            { id: "launch", label: "New Window", glyph: "󰏌", appId: appId }
        ];
        if (pinned) {
            items.push({ id: "unpin", label: "Unpin from taskbar", glyph: "󰐄", appId: appId });
        } else {
            items.push({ id: "pin", label: "Pin to taskbar", glyph: "󰐃", appId: appId });
        }
        if (wins && wins.length > 0) {
            items.push({ isSeparator: true });
            const closeLabel = wins.length > 1 ? ("Close all (" + wins.length + ")") : "Close window";
            const winIds = [];
            const pids = [];
            for (let i = 0; i < wins.length; i++) {
                winIds.push(wins[i].id);
                const p = Number(wins[i].pid || 0);
                if (p > 0 && pids.indexOf(p) === -1) pids.push(p);
            }
            items.push({
                id: "closeAll",
                label: closeLabel,
                glyph: "󰅖",
                danger: true,
                appId: appId,
                winIds: winIds,
                pids: pids,
                holdAction: "endTask",
                holdLabel: "End task…",
                holdGlyph: "󰅙",
                holdHint: "Hold: kill",
                holdDuration: 750
            });
        }
        showContextMenu({
            kind: "custom",
            x: anchorX,
            fromBottom: true,
            targetScreenName: targetScreenName ? String(targetScreenName) : "",
            items: items
        });
    }

    // ── Always-Alive Chrome: Static WallpaperLayer (standalone), lazy TopBar + BottomDock, then deferred DesktopWidgets ──
    property WallpaperLayer wallpaperLayer: WallpaperLayer {}

    property var topBar: null

    property var bottomDock: null

    property DesktopWidgets desktopWidgets: DesktopWidgets {
        onDesktopMenuRequested: (x, y) => shellRoot.openDesktopMenu(x, y)
    }

    function openClipboard() {
        if (Core.config && Core.config.featureClipboard === false) return;
        closeOverlay();
        if (menuWin) menuWin.closeMenu();
        if (clipWin) {
            clipWin.closeAnimated();
            return;
        }
        const obj = createLazy("components/ClipboardPopup.qml", {});
        if (obj) {
            obj.closedDone.connect(() => {
                if (shellRoot.clipWin === obj) shellRoot.clipWin = null;
                obj.destroy();
                Core.trimHeap();
            });
            obj.graphicsContextFailed.connect(() => {
                if (shellRoot.clipWin === obj) {
                    shellRoot.clipWin = null;
                    obj.destroy();
                    Core.trimHeap();
                }
            });
            clipWin = obj;
        }
    }

    function openEmoji() {
        if (Core.config && Core.config.featureEmoji === false) return;
        closeOverlay();
        if (menuWin) menuWin.closeMenu();
        if (emojiWin) {
            emojiWin.closeAnimated();
            return;
        }
        const targetOut = shellRoot.focusedOutputName();
        const obj = createLazy("components/EmojiPickerPopup.qml", targetOut.length > 0 ? { targetScreenName: targetOut } : {});
        if (obj) {
            obj.closedDone.connect(() => {
                if (shellRoot.emojiWin === obj) shellRoot.emojiWin = null;
                obj.destroy();
                Core.trimHeap();
            });
            obj.graphicsContextFailed.connect(() => {
                if (shellRoot.emojiWin === obj) {
                    shellRoot.emojiWin = null;
                    obj.destroy();
                    Core.trimHeap();
                }
            });
            emojiWin = obj;
        }
    }

    // Preload only LockScreen + wallpaper pixmap asynchronously after startup settles so locking/suspend stays instant.
    // Debounce wallpaper cache updates so switching to huge wallpapers never competes with the transition.
    property bool _lockWarmed: false
    readonly property string _currentWallPath: (Core.wallpaper && Core.wallpaper.current) ? String(Core.wallpaper.current) : ""
    property string _warmWallPath: ""
    on_CurrentWallPathChanged: {
        if (!_lockWarmed) return;
        lockWallDebounce.restart();
    }
    property Timer lockWallDebounce: Timer {
        interval: 1500
        repeat: false
        onTriggered: shellRoot._warmWallPath = shellRoot._currentWallPath
    }
    property Image _lockWallCache: Image {
        visible: false
        width: 1
        height: 1
        asynchronous: true
        cache: true
        fillMode: Image.PreserveAspectCrop
        source: (shellRoot._lockWarmed && shellRoot._warmWallPath.length > 0)
            ? (/\.(mp4|m4v|webm|mov|mkv)$/i.test(shellRoot._warmWallPath)
                ? ("image://expressive/file/" + encodeURIComponent(shellRoot._warmWallPath))
                : ("file://" + shellRoot._warmWallPath))
            : ""
        sourceSize: Qt.size(Math.max(1, Screen.width), Math.max(1, Screen.height))
    }

    property Timer lockPreloadTimer: Timer {
        interval: 900
        running: true
        repeat: false
        onTriggered: {
            shellRoot._lockWarmed = true;
            shellRoot._warmWallPath = shellRoot._currentWallPath;
            const path = "components/LockScreen.qml";
            if (shellRoot._compCache[path]) return;
            const comp = Qt.createComponent(Qt.resolvedUrl(path), Component.PreferSynchronous);
            if (comp.status === Component.Ready) {
                shellRoot._compCache[path] = comp;
            }
        }
    }

    // ── OSD Arming Timer ──
    property Timer osdArmTimer: Timer {
        interval: 2200
        running: true
        repeat: false
        onTriggered: {
            if (Core.audio) {
                shellRoot.lastVolume = Number(Core.audio.volume || 0);
                shellRoot.lastMuted = Boolean(Core.audio.muted);
                shellRoot.lastMicMuted = Boolean(Core.audio.micMuted);
            }
            if (Core.backlight) {
                shellRoot.lastBrightness = Number(Core.backlight.brightness || 1);
            }
            shellRoot.osdArmed = true;
        }
    }

    // ── Core Signal Connections ──
    property Connections coreConn: Connections {
        target: Core

        function onAudioChanged() {
            if (!Core.audio) return;
            const vol = Number(Core.audio.volume || 0);
            const muted = Boolean(Core.audio.muted);
            const micMuted = Boolean(Core.audio.micMuted);

            if (!shellRoot.osdArmed) {
                shellRoot.lastVolume = vol;
                shellRoot.lastMuted = muted;
                shellRoot.lastMicMuted = micMuted;
                return;
            }
            if (muted !== shellRoot.lastMuted) {
                shellRoot.lastMuted = muted;
                shellRoot.lastVolume = vol;
                shellRoot.triggerOsd("volume", vol, muted, muted ? "Muted" : "");
            } else if (Math.abs(vol - shellRoot.lastVolume) >= 0.008) {
                shellRoot.lastVolume = vol;
                shellRoot.triggerOsd("volume", vol, muted, "");
            } else if (micMuted !== shellRoot.lastMicMuted) {
                shellRoot.lastMicMuted = micMuted;
                shellRoot.triggerOsd("mic", micMuted ? 0 : 1, micMuted, micMuted ? "Mic off" : "Mic on");
            }
        }

        function onBacklightChanged() {
            if (!Core.backlight || !Core.backlight.available) return;
            const br = Number(Core.backlight.brightness || 0);
            if (!shellRoot.osdArmed) {
                shellRoot.lastBrightness = br;
                return;
            }
            if (Math.abs(br - shellRoot.lastBrightness) >= 0.015) {
                shellRoot.lastBrightness = br;
                shellRoot.triggerOsd("brightness", br, false, "");
            }
        }

        function onToastEvent(ev) {
            if (Core.config && Core.config.featureNotifications === false) return;
            if (!ev) return;
            if (ev.kind === "added" && ev.entry) {
                const isDnd = Boolean(Core.notifications && Core.notifications.dnd);
                if (isDnd || shellRoot.activeOverlay === "notifications") return;
                if (!shellRoot.toastWin) {
                    const obj = shellRoot.createLazy("components/NotificationToasts.qml", {
                        suppressed: Qt.binding(() => shellRoot.activeOverlay === "notifications")
                    });
                    if (obj) {
                        obj.emptyDone.connect(() => {
                            if (shellRoot.toastWin === obj) shellRoot.toastWin = null;
                            obj.destroy();
                            Core.trimHeap();
                        });
                        obj.graphicsContextFailed.connect(() => {
                            if (shellRoot.toastWin === obj) {
                                shellRoot.toastWin = null;
                                obj.destroy();
                                Core.trimHeap();
                            }
                        });
                        shellRoot.toastWin = obj;
                    }
                }
                if (shellRoot.toastWin) {
                    shellRoot.toastWin.pushEntry(ev.entry);
                }
            } else if (ev.kind === "closed" && shellRoot.toastWin) {
                shellRoot.toastWin.markClosing(ev.id);
            }
        }

        function onTrayMenuReady(menu) {
            if (!menu) return;
            shellRoot.showContextMenu({
                kind: "tray",
                service: menu.service || "",
                menuPath: menu.menuPath || "",
                x: menu.x || 0,
                fromBottom: Core.sideBySide,
                items: menu.items || []
            });
        }

        function onRecordingChanged() {
            const rec = Core.recording || ({});
            const active = Boolean(rec.active);
            if (active && !shellRoot.recPillWin) {
                const props = {
                    recLocalX: Number(rec.localX || 0),
                    recLocalY: Number(rec.localY || 0),
                    recW: Number(rec.width || 0),
                    recH: Number(rec.height || 0)
                };
                if (rec.output && String(rec.output).length > 0) {
                    props.targetScreenName = String(rec.output);
                }
                const recObj = shellRoot.createLazy("components/RecordingPill.qml", props);
                if (recObj) {
                    recObj.graphicsContextFailed.connect(() => {
                        if (shellRoot.recPillWin === recObj) {
                            shellRoot.recPillWin = null;
                            recObj.destroy();
                            Core.trimHeap();
                        }
                    });
                    shellRoot.recPillWin = recObj;
                }
            } else if (!active && shellRoot.recPillWin) {
                const old = shellRoot.recPillWin;
                shellRoot.recPillWin = null;
                old.destroy();
                Core.trimHeap();
            }
        }

        function onPolkitChanged() {
            const active = Boolean(Core.polkit && Core.polkit.active);
            if (active && !shellRoot.polkitWin) {
                const obj = shellRoot.createLazy("components/PolkitOverlay.qml", {});
                if (obj) {
                    obj.closedDone.connect(() => {
                        if (shellRoot.polkitWin === obj) shellRoot.polkitWin = null;
                        obj.destroy();
                        Core.trimHeap();
                    });
                    obj.graphicsContextFailed.connect(() => {
                        if (shellRoot.polkitWin === obj) {
                            shellRoot.polkitWin = null;
                            Core.dispatch("polkit.cancel", {});
                            obj.destroy();
                            Core.trimHeap();
                        }
                    });
                    shellRoot.polkitWin = obj;
                }
            }
        }

        function onLockStateChanged() {
            const locked = Boolean(Core.lockState && Core.lockState.locked);
            if (locked) {
                shellRoot.lockRetryTimer.attempts = 0;
                shellRoot.ensureLockScreens();
            } else {
                shellRoot.lockRetryTimer.stop();
                shellRoot.lockRetryTimer.attempts = 0;
            }
        }

        function onAboutToQuit() {
            if (!shellRoot.settingsWin) return;
            const w = shellRoot.findSettingsCompositorWindow();
            const focusedWs = String((Core.umbriel && Core.umbriel.focusedWorkspaceId) || "");
            const onSameWorkspace = !w || !focusedWs || !w.workspace || String(w.workspace) === focusedWs;
            const isVisibleOnScreen = w ? Boolean(w.visible && !w.minimized) : Boolean(shellRoot.settingsWin.visible);
            const isFocused = Boolean((w && w.active) || shellRoot.settingsWin.active);
            if (isFocused && onSameWorkspace && isVisibleOnScreen) {
                const tab = String(shellRoot.settingsWin.activeTab || shellRoot.lastSettingsTab || "general");
                Core.markReopenSettingsOnReplace(tab);
            }
        }

        function onIpcCommand(cmd) {
            if (cmd === "close") {
                shellRoot.closeOverlay();
                if (shellRoot.menuWin) shellRoot.menuWin.closeMenu();
                if (shellRoot.captureWins && shellRoot.captureWins.length > 0) shellRoot.closeAllCapture();
            } else if (cmd === "screenshot" || cmd === "toggle screenshot") {
                shellRoot.openCapture("screenshot");
            } else if (cmd === "record" || cmd === "toggle record") {
                if (Core.recording && Core.recording.active) Core.dispatch("capture.stopRecord", {});
                else shellRoot.openCapture("record");
            } else if (cmd === "stop-record") {
                Core.dispatch("capture.stopRecord", {});
            } else if (cmd === "colorpicker" || cmd === "toggle colorpicker" || cmd === "color") {
                shellRoot.openCapture("colorpicker");
            } else if (cmd === "test-polkit" || cmd === "polkit-test") {
                Core.dispatch("polkit.test", {});
            } else if (cmd === "clipboard" || cmd === "toggle clipboard") {
                shellRoot.openClipboard();
            } else if (cmd === "emoji" || cmd === "toggle emoji") {
                shellRoot.openEmoji();
            } else if (cmd === "lock") {
                if (!Core.config || Core.config.featurePower !== false) {
                    Core.dispatch("session.lock", {});
                }
            } else if (cmd === "toggle launcher" || cmd === "launcher") {
                shellRoot.toggleOverlay("launcher");
            } else if (cmd === "toggle wallpapers" || cmd === "wallpapers") {
                shellRoot.toggleOverlay("wallpapers");
            } else if (cmd === "toggle session" || cmd === "session") {
                shellRoot.toggleOverlay("session");
            } else if (cmd === "toggle settings" || cmd === "settings") {
                shellRoot.toggleSettings("");
            } else if (cmd.startsWith("toggle settings ")) {
                shellRoot.toggleSettings(cmd.slice("toggle settings ".length).trim());
            } else if (cmd.startsWith("settings ")) {
                shellRoot.toggleSettings(cmd.slice("settings ".length).trim());
            } else if (cmd.startsWith("qs ")) {
                shellRoot.openQsPage(cmd.slice(3).trim());
            } else if (cmd === "toggle sysmon" || cmd === "sysmon") {
                shellRoot.toggleQsPage("sysmon");
            } else if (cmd === "toggle qs" || cmd === "toggle quicksettings") {
                shellRoot.toggleOverlay("qs");
            } else if (cmd === "toggle calendar") {
                shellRoot.toggleOverlay("calendar");
            } else if (cmd === "toggle media") {
                shellRoot.toggleOverlay("media");
            } else if (cmd === "toggle keyboard") {
                shellRoot.toggleOverlay("keyboard");
            } else if (cmd === "toggle notifications" || cmd === "toggle notifs") {
                shellRoot.toggleOverlay("notifications");
            } else if (cmd === "toggle dock" || cmd === "dock") {
                const cur = (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup";
                const next = cur === "popup" ? "always" : (cur === "always" ? "off" : "popup");
                Core.dispatch("dock.setMode", { mode: next });
            } else if (cmd.startsWith("dock-mode ")) {
                const mode = cmd.slice("dock-mode ".length).trim();
                Core.dispatch("dock.setMode", { mode: mode });
            } else if (cmd === "game-mode" || cmd === "gamemode" || cmd === "toggle game-mode" || cmd === "toggle gamemode") {
                Core.dispatch("dock.toggleGameMode", {});
            } else if (cmd === "widgets" || cmd === "widgets-toggle" || cmd === "toggle widgets") {
                const cur = Boolean(Core.config && Core.config.desktopWidgetsVisible);
                Core.dispatch("config.set", { desktopWidgetsVisible: !cur });
            } else if (cmd === "widgets-edit") {
                shellRoot.closeOverlay();
                shellRoot.desktopWidgets.startEditing();
            }
        }
    }
}
