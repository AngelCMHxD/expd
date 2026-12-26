import QtQuick
import QtQuick.Effects
import Expressive 1.0

// Multi-monitor native Wayland wallpaper manager:
// - Spawns one background LayerWindow per connected screen (`Qt.application.screens`).
// - Supports static images (`Image`, sized to screen) and animated GIF/WebP (`AnimatedImage`).
// - Supports `grow`, `outer`, `fade`, `wipe`, `slide`, `random`, and `none` transitions.
// - Runs offscreen masking ONLY while transitioning, then drops it so idle GPU/VRAM stays flat.
QtObject {
    id: wpMgr

    readonly property var wp: Core.wallpaper || ({})
    readonly property var cfg: Core.config || ({})
    readonly property string currentPath: String(wp.current || "")
    readonly property bool animate: wp.animate !== undefined ? Boolean(wp.animate) : true
    readonly property string transitionMode: String(cfg.wallpaperTransition || "grow")
    readonly property bool shouldShow: !Core.sideBySide && !Boolean(wp.useAwww) && currentPath.length > 0

    property Instantiator screensInst: Instantiator {
        model: Qt.application.screens
        active: wpMgr.shouldShow

        delegate: LayerWindow {
            id: wpWin
            required property var modelData

            targetScreen: modelData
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

            function pickTransition() {
                const mode = wpMgr.transitionMode;
                if (mode !== "random") return mode;
                const choices = ["grow", "outer", "fade", "wipe", "slide"];
                return choices[Math.floor(Math.random() * choices.length)];
            }

            function txDuration(tx) {
                if (tx === "fade") return 420;
                if (tx === "wipe" || tx === "slide") return 480;
                return 550;
            }

            function isAnimatedUrl(u) {
                const low = String(u || "").toLowerCase();
                return low.endsWith(".gif") || low.endsWith(".webp");
            }

            function finalizeTransition(nextA) {
                wpWin.activeIsA = nextA;
                wpWin.transitioning = false;
                wpWin.txProgress = 0.0;
                if (nextA) wpWin.slotBSource = "";
                else wpWin.slotASource = "";
                Core.trimHeap();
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
                transitioning = true;
                txAnim.restart();
            }

            function loadSource(path) {
                if (!path) {
                    txAnim.stop();
                    transitioning = false;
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
                    slotASource = "file://" + wpMgr.currentPath;
                    activeIsA = true;
                }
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

            // Reusable wallpaper media slot (static Image OR AnimatedImage for GIF/WebP)
            component WallMedia: Item {
                id: mediaItem
                property string sourceUrl: ""
                property bool isSlotActive: false
                signal mediaReady()

                readonly property bool isAnim: wpWin.isAnimatedUrl(sourceUrl)
                readonly property bool isStatic: sourceUrl.length > 0 && !isAnim
                readonly property int targetW: Math.max(1, wpWin.width)
                readonly property int targetH: Math.max(1, wpWin.height)

                Image {
                    id: staticImg
                    anchors.fill: parent
                    visible: mediaItem.isStatic
                    source: mediaItem.isStatic ? mediaItem.sourceUrl : ""
                    sourceSize: Qt.size(mediaItem.targetW, mediaItem.targetH)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    cache: false
                    smooth: implicitWidth >= 1280
                    onStatusChanged: {
                        if (status === Image.Ready) mediaItem.mediaReady();
                    }
                }

                AnimatedImage {
                    id: animImg
                    anchors.fill: parent
                    visible: mediaItem.isAnim
                    source: mediaItem.isAnim ? mediaItem.sourceUrl : ""
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    cache: false
                    playing: mediaItem.isAnim && mediaItem.isSlotActive && wpMgr.animate
                    smooth: !mediaItem.sourceUrl.toLowerCase().endsWith(".gif")
                    onStatusChanged: {
                        if (status === AnimatedImage.Ready) mediaItem.mediaReady();
                    }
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

            function slotClipWidth(isActiveSlot) {
                if (!wpWin.transitioning || wpWin.activeTx !== "wipe" || isActiveSlot) return wpWin.width;
                return Math.max(0, wpWin.width * wpWin.txProgress);
            }

            function slotZ(isActiveSlot) {
                if (wpWin.transitioning && wpWin.activeTx === "outer") {
                    return isActiveSlot ? 1 : 0;
                }
                return isActiveSlot ? 0 : 1;
            }

            // Slot A wrapper (supports wipe clipping cleanly without stretching image)
            Item {
                id: wrapA
                readonly property bool isAct: wpWin.activeIsA
                x: wpWin.slotX(isAct)
                y: 0
                width: wpWin.slotClipWidth(isAct)
                height: wpWin.height
                z: wpWin.slotZ(isAct)
                clip: wpWin.transitioning && wpWin.activeTx === "wipe" && !isAct
                opacity: wpWin.slotOpacity(isAct)
                visible: wpWin.slotASource.length > 0 && (isAct || wpWin.transitioning)

                WallMedia {
                    id: slotA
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
                x: wpWin.slotX(isAct)
                y: 0
                width: wpWin.slotClipWidth(isAct)
                height: wpWin.height
                z: wpWin.slotZ(isAct)
                clip: wpWin.transitioning && wpWin.activeTx === "wipe" && !isAct
                opacity: wpWin.slotOpacity(isAct)
                visible: wpWin.slotBSource.length > 0 && (isAct || wpWin.transitioning)

                WallMedia {
                    id: slotB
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
