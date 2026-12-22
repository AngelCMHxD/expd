import QtQuick
import Expressive 1.0

// Static low-power wallpaper LayerWindow (renders static 1st frame of GIFs/images at 0% CPU).
// Waits for async decode (`Image.Ready`) before crossfading so it never flashes blank.
LayerWindow {
    id: wpWin

    readonly property var wp: Core.wallpaper || ({})
    readonly property string currentPath: String(wp.current || "")
    readonly property bool shouldShow: !Core.sideBySide && !Boolean(wp.useAwww) && currentPath.length > 0

    layerVisible: shouldShow || container.opacity > 0.01
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    exclusiveZone: -1
    layer: "background"
    keyboardFocus: "none"
    scope: "expressive-wallpaper"

    property string frontSource: ""
    property string backSource: ""
    property bool showingFront: true
    property bool pendingSwapToBack: false
    property bool pendingSwapToFront: false

    function loadSource(path) {
        if (!shouldShow || !path) {
            frontSource = "";
            backSource = "";
            pendingSwapToFront = false;
            pendingSwapToBack = false;
            return;
        }
        const url = "file://" + path;
        if (showingFront) {
            if (frontSource === url) return;
            pendingSwapToFront = false;
            pendingSwapToBack = true;
            if (backSource === url && backImg.status === Image.Ready) {
                pendingSwapToBack = false;
                showingFront = false;
            } else {
                backSource = url;
            }
        } else {
            if (backSource === url) return;
            pendingSwapToBack = false;
            pendingSwapToFront = true;
            if (frontSource === url && frontImg.status === Image.Ready) {
                pendingSwapToFront = false;
                showingFront = true;
            } else {
                frontSource = url;
            }
        }
    }

    onShouldShowChanged: {
        if (!shouldShow) {
            frontSource = "";
            backSource = "";
            pendingSwapToFront = false;
            pendingSwapToBack = false;
            Core.trimHeap();
        } else if (currentPath.length > 0) {
            loadSource(currentPath);
        }
    }

    onCurrentPathChanged: loadSource(currentPath)

    Component.onCompleted: {
        if (shouldShow && currentPath.length > 0) {
            frontSource = "file://" + currentPath;
            showingFront = true;
        }
    }

    Item {
        id: container
        anchors.fill: parent
        opacity: wpWin.shouldShow ? 1.0 : 0.0
        Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }

        // Qt Quick `Image` decodes only frame 0 of GIFs.
        // Disable bilinear smoothing for pixel-art / low-res wallpapers (< 1280px or .gif).
        Image {
            id: backImg
            anchors.fill: parent
            source: wpWin.backSource
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            smooth: implicitWidth >= 1280 && !wpWin.backSource.toLowerCase().endsWith(".gif")
            opacity: wpWin.showingFront ? 0.0 : 1.0
            Behavior on opacity { NumberAnimation { duration: 360; easing.type: Easing.InOutCubic } }

            onStatusChanged: {
                if (status === Image.Ready && wpWin.pendingSwapToBack) {
                    wpWin.pendingSwapToBack = false;
                    wpWin.showingFront = false;
                }
            }
        }

        Image {
            id: frontImg
            anchors.fill: parent
            source: wpWin.frontSource
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            smooth: implicitWidth >= 1280 && !wpWin.frontSource.toLowerCase().endsWith(".gif")
            opacity: wpWin.showingFront ? 1.0 : 0.0
            Behavior on opacity { NumberAnimation { duration: 360; easing.type: Easing.InOutCubic } }

            onStatusChanged: {
                if (status === Image.Ready && wpWin.pendingSwapToFront) {
                    wpWin.pendingSwapToFront = false;
                    wpWin.showingFront = true;
                }
            }
        }
    }
}
