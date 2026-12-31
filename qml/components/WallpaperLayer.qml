import QtQuick
import QtQuick.Effects
import Expressive 1.0

// Multi-monitor native Wayland wallpaper manager:
// - Spawns one background LayerWindow per connected screen (`Qt.application.screens`).
// - Uses `WallpaperSurface` (shared off-thread QImageReader decoder, single frame in RAM).
// - Supports static images and animated GIF/WebP without stalling the GUI thread.
// - Supports `grow`, `outer`, `fade`, `wipe`, `slide`, `random`, and `none` transitions.
// - Keeps off-thread animation playing during transitions and runs offscreen masking ONLY for grow/outer.
QtObject {
    id: wpMgr

    readonly property var wp: Core.wallpaper || ({})
    readonly property var cfg: Core.config || ({})
    readonly property string currentPath: String(wp.current || "")
    readonly property bool isVideoWallpaper: /\.(mp4|m4v|webm|mov|mkv)$/i.test(currentPath)
    readonly property bool animate: wp.animate !== undefined ? Boolean(wp.animate) : true
    readonly property string transitionMode: String(cfg.wallpaperTransition || "grow")
    property string previousPath: ""
    property string _trackedPath: ""
    property bool exitTransitionActive: false
    readonly property bool shouldShow: !Core.sideBySide && (cfg.featureWallpapers !== false) && ((!Boolean(wp.useAwww) || isVideoWallpaper || exitTransitionActive) && currentPath.length > 0)
    property int activeTransitions: 0
    readonly property bool anyTransitioning: activeTransitions > 0

    onCurrentPathChanged: {
        if (_trackedPath !== currentPath) {
            const wasVideo = /\.(mp4|m4v|webm|mov|mkv)$/i.test(_trackedPath);
            const nowVideo = /\.(mp4|m4v|webm|mov|mkv)$/i.test(currentPath);
            previousPath = _trackedPath;
            _trackedPath = currentPath;
            if (Boolean(wp.useAwww) && wasVideo && !nowVideo && currentPath.length > 0) {
                exitTransitionActive = true;
                exitSettleTimer.stop();
            }
        }
    }

    property Timer exitSettleTimer: Timer {
        interval: 120
        repeat: false
        onTriggered: wpMgr.exitTransitionActive = false
    }

    property Timer heapTrimTimer: Timer {
        interval: 1200
        repeat: false
        onTriggered: {
            if (!wpMgr.anyTransitioning) {
                Core.trimHeap();
            }
        }
    }

    property Instantiator screensInst: Instantiator {
        model: Qt.application.screens
        active: wpMgr.shouldShow

        delegate: LayerWindow {
            id: wpWin
            required property var modelData

            targetScreenName: modelData ? String(modelData.name || "") : ""
            layerVisible: wpMgr.shouldShow
            anchorTop: true
            anchorBottom: true
            anchorLeft: true
            anchorRight: true
            exclusiveZone: -1
            layer: "background"
            keyboardFocus: "none"
            scope: "expressive-wallpaper"

            property string slotASource: ""
            property string slotBSource: ""
            property bool activeIsA: true
            property bool pendingA: false
            property bool pendingB: false
            property bool transitioning: false
            property string activeTx: "grow"
            property real txProgress: 0.0

            readonly property bool useCircleMask: wpWin.transitioning && (wpWin.activeTx === "grow" || wpWin.activeTx === "outer")
            readonly property bool maskOutgoing: wpWin.activeTx === "outer"
            readonly property bool monitorFullscreen: {
                const wins = (Core.umbriel && Core.umbriel.windows) ? Core.umbriel.windows : [];
                const mon = wpWin.targetScreenName;
                for (let i = 0; i < wins.length; i++) {
                    const w = wins[i];
                    if (w && w.visible && (w.fullscreen || w.windowedFullscreen)) {
                        if (!mon || !w.output || String(w.output) === mon) return true;
                    }
                }
                return false;
            }

            function pickTransition() {
                const mode = wpMgr.transitionMode;
                if (mode === "random") {
                    const choices = ["grow", "outer", "fade", "wipe", "slide", "left", "right", "top", "bottom"];
                    return choices[Math.floor(Math.random() * choices.length)];
                }
                if (mode === "wave") return "wipe";
                if (mode === "any") return "grow";
                return mode;
            }

            function txDuration(tx) {
                if (tx === "fade") return 420;
                if (tx === "wipe" || tx === "slide" || tx === "left" || tx === "right" || tx === "top" || tx === "bottom") return 480;
                return 550;
            }

            function setTransitioningState(nextState) {
                if (wpWin.transitioning === nextState) return;
                wpWin.transitioning = nextState;
                if (nextState) {
                    wpMgr.activeTransitions = wpMgr.activeTransitions + 1;
                    wpMgr.heapTrimTimer.stop();
                } else {
                    wpMgr.activeTransitions = Math.max(0, wpMgr.activeTransitions - 1);
                }
            }

            function finalizeTransition(nextA) {
                wpWin.activeIsA = nextA;
                wpWin.setTransitioningState(false);
                wpWin.txProgress = 0.0;
                if (nextA) wpWin.slotBSource = "";
                else wpWin.slotASource = "";
                wpMgr.heapTrimTimer.restart();
                if (wpMgr.exitTransitionActive) {
                    wpMgr.exitSettleTimer.restart();
                }
            }

            function startTransition(toA) {
                wpWin.pendingA = false;
                wpWin.pendingB = false;
                txAnim.stop();

                const curSrc = activeIsA ? slotASource : slotBSource;
                const tx = pickTransition();
                // First wallpaper after boot or `none` mode swaps immediately.
                if (curSrc.length === 0 || tx === "none") {
                    finalizeTransition(toA);
                    return;
                }

                activeTx = tx;
                txAnim.duration = txDuration(tx);
                txAnim.easing.type = (tx === "slide") ? Easing.OutCubic : Easing.InOutCubic;
                txProgress = 0.0;
                setTransitioningState(true);
                txAnim.restart();
            }

            function loadSource(path) {
                if (!path) {
                    txAnim.stop();
                    setTransitioningState(false);
                    slotASource = "";
                    slotBSource = "";
                    pendingA = false;
                    pendingB = false;
                    return;
                }
                const url = "file://" + path;
                const activeSrc = activeIsA ? slotASource : slotBSource;
                if (activeSrc === url && !transitioning) return;

                if (activeIsA) {
                    pendingA = false;
                    pendingB = true;
                    slotBSource = "";
                    slotBSource = url;
                } else {
                    pendingB = false;
                    pendingA = true;
                    slotASource = "";
                    slotASource = url;
                }
            }

            Connections {
                target: wpMgr
                function onCurrentPathChanged() {
                    if (wpMgr.shouldShow) wpWin.loadSource(wpMgr.currentPath);
                }
            }

            Component.onCompleted: {
                if (wpMgr.shouldShow && wpMgr.currentPath.length > 0) {
                    const prev = wpMgr.previousPath;
                    if (wpMgr.isVideoWallpaper && prev.length > 0 && !/\.(mp4|m4v|webm|mov|mkv)$/i.test(prev)) {
                        slotASource = "file://" + prev;
                        activeIsA = true;
                        loadSource(wpMgr.currentPath);
                    } else {
                        slotASource = "file://" + wpMgr.currentPath;
                        activeIsA = true;
                    }
                }
            }

            Component.onDestruction: {
                wpWin.setTransitioningState(false);
            }

            NumberAnimation {
                id: txAnim
                target: wpWin
                property: "txProgress"
                from: 0.0
                to: 1.0
                duration: 550
                easing.type: Easing.InOutCubic
                onFinished: wpWin.finalizeTransition(!wpWin.activeIsA)
            }

            // Reusable wallpaper media slot backed by shared off-thread WallpaperSurface
            component WallMedia: Item {
                id: mediaItem
                property string sourceUrl: ""
                property bool isSlotActive: false
                signal mediaReady()

                WallpaperSurface {
                    anchors.fill: parent
                    source: mediaItem.sourceUrl
                    targetSize: Qt.size(
                        Math.max(1, Math.round(wpWin.width * (wpWin.screen ? wpWin.screen.devicePixelRatio : 1.0))),
                        Math.max(1, Math.round(wpWin.height * (wpWin.screen ? wpWin.screen.devicePixelRatio : 1.0)))
                    )
                    smooth: !mediaItem.sourceUrl.toLowerCase().endsWith(".gif")
                    playing: mediaItem.isSlotActive && wpMgr.animate && !wpWin.monitorFullscreen && !(Core.lockState && Core.lockState.locked)
                    onFrameReady: mediaItem.mediaReady()
                }
            }

            function slotX(isActiveSlot) {
                if (!wpWin.transitioning || wpWin.activeTx !== "slide") return 0;
                return isActiveSlot
                    ? (-wpWin.width * 0.22 * wpWin.txProgress)
                    : (wpWin.width * (1.0 - wpWin.txProgress));
            }

            function slotOpacity(isActiveSlot) {
                if (!wpWin.transitioning || wpWin.activeTx !== "fade") return 1.0;
                return isActiveSlot ? 1.0 : wpWin.txProgress;
            }

            function isWipeTx() {
                const tx = wpWin.activeTx;
                return tx === "wipe" || tx === "left" || tx === "right" || tx === "top" || tx === "bottom";
            }

            function slotClipX(isActiveSlot) {
                if (!wpWin.transitioning || isActiveSlot) return 0;
                if (wpWin.activeTx === "right") return wpWin.width * (1.0 - wpWin.txProgress);
                return 0;
            }

            function slotClipY(isActiveSlot) {
                if (!wpWin.transitioning || isActiveSlot) return 0;
                if (wpWin.activeTx === "bottom") return wpWin.height * (1.0 - wpWin.txProgress);
                return 0;
            }

            function slotClipWidth(isActiveSlot) {
                if (!wpWin.transitioning || isActiveSlot) return wpWin.width;
                if (wpWin.activeTx === "wipe" || wpWin.activeTx === "left" || wpWin.activeTx === "right") {
                    return Math.max(0, wpWin.width * wpWin.txProgress);
                }
                return wpWin.width;
            }

            function slotClipHeight(isActiveSlot) {
                if (!wpWin.transitioning || isActiveSlot) return wpWin.height;
                if (wpWin.activeTx === "top" || wpWin.activeTx === "bottom") {
                    return Math.max(0, wpWin.height * wpWin.txProgress);
                }
                return wpWin.height;
            }

            function slotZ(isActiveSlot) {
                if (wpWin.transitioning && wpWin.activeTx === "outer") {
                    return isActiveSlot ? 1 : 0;
                }
                return isActiveSlot ? 0 : 1;
            }

            // Slot A wrapper (supports directional wipe clipping cleanly without stretching image)
            Item {
                id: wrapA
                readonly property bool isAct: wpWin.activeIsA
                x: wpWin.isWipeTx() ? wpWin.slotClipX(isAct) : wpWin.slotX(isAct)
                y: wpWin.slotClipY(isAct)
                width: wpWin.slotClipWidth(isAct)
                height: wpWin.slotClipHeight(isAct)
                z: wpWin.slotZ(isAct)
                clip: wpWin.transitioning && wpWin.isWipeTx() && !isAct
                opacity: wpWin.slotOpacity(isAct)
                visible: wpWin.slotASource.length > 0 && (isAct || wpWin.transitioning)

                WallMedia {
                    id: slotA
                    x: wpWin.isWipeTx() ? -wrapA.x : 0
                    y: wpWin.isWipeTx() ? -wrapA.y : 0
                    width: wpWin.width
                    height: wpWin.height
                    sourceUrl: wpWin.slotASource
                    isSlotActive: wrapA.isAct || wpWin.transitioning
                    onMediaReady: {
                        if (wpWin.pendingA) wpWin.startTransition(true);
                    }
                }
            }

            // Slot B wrapper
            Item {
                id: wrapB
                readonly property bool isAct: !wpWin.activeIsA
                x: wpWin.isWipeTx() ? wpWin.slotClipX(isAct) : wpWin.slotX(isAct)
                y: wpWin.slotClipY(isAct)
                width: wpWin.slotClipWidth(isAct)
                height: wpWin.slotClipHeight(isAct)
                z: wpWin.slotZ(isAct)
                clip: wpWin.transitioning && wpWin.isWipeTx() && !isAct
                opacity: wpWin.slotOpacity(isAct)
                visible: wpWin.slotBSource.length > 0 && (isAct || wpWin.transitioning)

                WallMedia {
                    id: slotB
                    x: wpWin.isWipeTx() ? -wrapB.x : 0
                    y: wpWin.isWipeTx() ? -wrapB.y : 0
                    width: wpWin.width
                    height: wpWin.height
                    sourceUrl: wpWin.slotBSource
                    isSlotActive: wrapB.isAct || wpWin.transitioning
                    onMediaReady: {
                        if (wpWin.pendingB) wpWin.startTransition(false);
                    }
                }
            }

            // In Qt 6.12, MultiEffect requires `maskSource` to fill the same bounds as MultiEffect.
            // A Canvas mask (enabled ONLY during grow/outer) guarantees exact frame-by-frame updates.
            Canvas {
                id: circleMask
                anchors.fill: parent
                visible: false
                layer.enabled: wpWin.useCircleMask
                layer.smooth: true
                property real frac: wpWin.maskOutgoing ? (1.0 - wpWin.txProgress) : wpWin.txProgress
                onFracChanged: if (wpWin.useCircleMask) requestPaint()
                onVisibleChanged: if (wpWin.useCircleMask) requestPaint()
                onWidthChanged: if (wpWin.useCircleMask) requestPaint()
                onHeightChanged: if (wpWin.useCircleMask) requestPaint()

                onPaint: {
                    const ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    const maxR = Math.hypot(width, height) * 0.52;
                    const r = Math.max(0, maxR * frac);
                    if (r <= 0.5) return;
                    ctx.fillStyle = "#ffffff";
                    ctx.beginPath();
                    ctx.arc(width / 2, height / 2, r, 0, Math.PI * 2);
                    ctx.fill();
                }
            }

            ShaderEffectSource {
                id: maskedTargetSrc
                sourceItem: {
                    if (!wpWin.useCircleMask) return null;
                    if (wpWin.maskOutgoing) return wpWin.activeIsA ? slotA : slotB;
                    return wpWin.activeIsA ? slotB : slotA;
                }
                hideSource: wpWin.useCircleMask
                live: wpWin.useCircleMask
                smooth: true
                visible: false
            }

            MultiEffect {
                anchors.fill: parent
                z: 2
                visible: wpWin.useCircleMask
                source: maskedTargetSrc
                maskEnabled: true
                maskSource: circleMask
                maskThresholdMin: 0.5
                maskSpreadAtMin: 1.0
            }
        }
    }
}
