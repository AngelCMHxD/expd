import QtQuick
import QtQuick.Effects
import Expressive 1.0

// Multi-monitor native Wayland wallpaper manager:
// - Spawns one background LayerWindow per connected screen (`Qt.application.screens`).
// - Supports static images (`Image`, sized to screen) and animated GIF/WebP (`AnimatedImage`).
// - Performs a GPU circular `grow` wipe transition (0.55s) using MultiEffect ONLY while
//   transitioning, then clears the old slot and drops the mask so idle GPU/VRAM stays flat.
QtObject {
    id: wpMgr

    readonly property var wp: Core.wallpaper || ({})
    readonly property string currentPath: String(wp.current || "")
    readonly property bool animate: wp.animate !== undefined ? Boolean(wp.animate) : true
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
            property real growProgress: 0.0

            readonly property string incomingSource: activeIsA ? slotBSource : slotASource
            readonly property bool incomingIsA: !activeIsA

            function isAnimatedUrl(u) {
                const low = String(u || "").toLowerCase();
                return low.endsWith(".gif") || low.endsWith(".webp");
            }

            function startTransition(toA) {
                wpWin.pendingA = false;
                wpWin.pendingB = false;
                growAnim.stop();
                // First wallpaper after boot appears immediately without a wipe.
                const curSrc = activeIsA ? slotASource : slotBSource;
                if (curSrc.length === 0) {
                    activeIsA = toA;
                    transitioning = false;
                    growProgress = 0.0;
                    if (toA) slotBSource = "";
                    else slotASource = "";
                    return;
                }
                transitioning = true;
                growProgress = 0.0;
                growAnim.restart();
            }

            function loadSource(path) {
                if (!path) {
                    growAnim.stop();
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
                id: growAnim
                target: wpWin
                property: "growProgress"
                from: 0.0
                to: 1.0
                duration: 550
                easing.type: Easing.InOutCubic
                onFinished: {
                    const nextA = wpWin.incomingIsA;
                    wpWin.activeIsA = nextA;
                    wpWin.transitioning = false;
                    wpWin.growProgress = 0.0;
                    if (nextA) wpWin.slotBSource = "";
                    else wpWin.slotASource = "";
                    Core.trimHeap();
                }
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

            // Slot A
            WallMedia {
                id: slotA
                anchors.fill: parent
                z: wpWin.activeIsA ? 0 : 1
                visible: wpWin.slotASource.length > 0 && (wpWin.activeIsA || wpWin.transitioning)
                sourceUrl: wpWin.slotASource
                isSlotActive: wpWin.activeIsA || wpWin.transitioning
                onMediaReady: {
                    if (wpWin.pendingA) wpWin.startTransition(true);
                }
            }

            // Slot B
            WallMedia {
                id: slotB
                anchors.fill: parent
                z: !wpWin.activeIsA ? 0 : 1
                visible: wpWin.slotBSource.length > 0 && (!wpWin.activeIsA || wpWin.transitioning)
                sourceUrl: wpWin.slotBSource
                isSlotActive: !wpWin.activeIsA || wpWin.transitioning
                onMediaReady: {
                    if (wpWin.pendingB) wpWin.startTransition(false);
                }
            }

            // Offscreen source only while transitioning; hides the unmasked incoming slot.
            ShaderEffectSource {
                id: incomingSrc
                sourceItem: wpWin.transitioning ? (wpWin.activeIsA ? slotB : slotA) : null
                hideSource: wpWin.transitioning
                live: wpWin.transitioning
                smooth: true
                visible: false
            }

            // Circular grow mask (rendered offscreen only during the 0.55s transition)
            Item {
                id: growMask
                anchors.fill: parent
                visible: false
                layer.enabled: wpWin.transitioning
                layer.smooth: true

                Rectangle {
                    readonly property real maxDiam: Math.hypot(wpWin.width, wpWin.height) * 1.05
                    width: maxDiam * wpWin.growProgress
                    height: width
                    radius: width / 2
                    anchors.centerIn: parent
                    color: "#ffffff"
                }
            }

            MultiEffect {
                anchors.fill: parent
                z: 2
                visible: wpWin.transitioning
                source: incomingSrc
                maskEnabled: true
                maskSource: growMask
                maskThresholdMin: 0.5
                maskSpreadAtMin: 0.02
            }
        }
    }
}
