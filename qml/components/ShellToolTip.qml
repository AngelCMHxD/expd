import QtQuick
import Expressive 1.0
import "../theme"

// Floating click-through M3E tooltip overlay for TopBar and plugin bar pills.
// Anchored strictly BELOW a top bar (or ABOVE a bottom bar) so the surface never
// overlaps the bar or steals pointer focus from hovered pills.
LayerWindow {
    id: tipWin

    property string tipText: ""
    property string displayedText: ""
    property real anchorX: 0
    property int barHeight: 34
    property bool fromBottom: false
    property bool active: false
    property bool slideEnabled: false
    signal hiddenDone()

    function show(text, ax, bottomBar, barH) {
        const clean = String(text || "").trim();
        if (clean.length === 0) {
            hide(true);
            return;
        }
        hideTimer.stop();
        destroyTimer.stop();
        tipWin.slideEnabled = bubble.opacity > 0.15;
        tipWin.anchorX = ax;
        tipWin.fromBottom = Boolean(bottomBar);
        if (barH !== undefined && barH > 0) tipWin.barHeight = barH;
        tipWin.tipText = clean;
        tipWin.displayedText = clean;
        if (!active) {
            delayTimer.restart();
        }
    }

    function hide(immediate) {
        delayTimer.stop();
        if (immediate) {
            hideTimer.stop();
            tipWin.active = false;
            tipWin.tipText = "";
            destroyTimer.restart();
        } else {
            hideTimer.restart();
        }
    }

    // Only map a narrow strip outside the bar (never overlaps the TopBar itself!)
    layerVisible: tipWin.active || bubble.opacity > 0.01
    height: Math.max(40, bubble.height + 16)
    anchorTop: !tipWin.fromBottom
    anchorBottom: tipWin.fromBottom
    anchorLeft: true
    anchorRight: true
    marginTop: tipWin.fromBottom ? 0 : (tipWin.barHeight + 4)
    marginBottom: tipWin.fromBottom ? (tipWin.barHeight + 4) : 0
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: "none"
    scope: "expressive-tooltip"
    maskEnabled: true
    maskRect: Qt.rect(0, 0, 0, 0)

    Timer {
        id: delayTimer
        interval: 320
        repeat: false
        onTriggered: {
            if (tipWin.tipText.length > 0) {
                tipWin.active = true;
            }
        }
    }

    Timer {
        id: hideTimer
        interval: 90
        repeat: false
        onTriggered: {
            tipWin.active = false;
            tipWin.tipText = "";
            destroyTimer.restart();
        }
    }

    Timer {
        id: destroyTimer
        interval: 220
        repeat: false
        onTriggered: {
            if (!tipWin.active && tipWin.tipText.length === 0) {
                tipWin.hiddenDone();
            }
        }
    }

    Rectangle {
        id: bubble
        readonly property int maxContentW: 320
        readonly property int padH: 12
        readonly property int padV: 7
        width: Math.min(maxContentW, tipTxt.implicitWidth) + padH * 2
        height: tipTxt.implicitHeight + padV * 2
        x: Math.max(8, Math.min(tipWin.width - width - 8, Math.round(tipWin.anchorX - width / 2)))
        y: tipWin.fromBottom ? (tipWin.height - height - 4) : 4
        radius: 12
        color: Theme.alpha(Theme.surfaceContainerHighest, 0.96)
        border.width: 1
        border.color: Theme.glassBorder
        opacity: tipWin.active ? 1.0 : 0.0
        scale: tipWin.active ? 1.0 : 0.90
        transformOrigin: tipWin.fromBottom ? Item.Bottom : Item.Top
        visible: opacity > 0.01

        Behavior on x {
            enabled: tipWin.slideEnabled
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }
        Behavior on opacity { NumberAnimation { duration: tipWin.active ? 130 : 110; easing.type: Easing.OutCubic } }
        Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.006 } }

        Text {
            id: tipTxt
            anchors.centerIn: parent
            width: Math.min(bubble.maxContentW, implicitWidth)
            text: tipWin.displayedText
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.Medium
            lineHeight: 1.28
            wrapMode: Text.WordWrap
        }
    }
}
