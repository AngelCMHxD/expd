import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

// Android 17 / M3E slider with asymmetric tracks, detached vertical handle pill,
// and matching GTK4 VectorIcon that flips smoothly to the left of the handle near 100%.
Item {
    id: slider
    property string iconName: "volume"
    property real value: 0.5
    property bool muted: false
    property bool playDragSound: true
    signal valueEdited(real v)

    Layout.fillWidth: true
    Layout.preferredHeight: 40

    property bool userDragging: false
    property real dragValue: 0.0
    property real pendingEmitValue: -1.0

    property real animValue: userDragging ? dragValue : Math.max(0.0, Math.min(1.0, value))
    Behavior on animValue {
        enabled: !slider.userDragging
        NumberAnimation { duration: 180; easing.type: Easing.OutCubic }
    }

    Timer {
        id: emitTimer
        interval: 28
        repeat: false
        onTriggered: {
            if (slider.pendingEmitValue >= 0) {
                const v = slider.pendingEmitValue;
                slider.pendingEmitValue = -1.0;
                slider.valueEdited(v);
            }
        }
    }

    Timer {
        id: settleTimer
        interval: 220
        repeat: false
        onTriggered: {
            if (!dragArea.pressed) {
                slider.userDragging = false;
            }
        }
    }

    readonly property real handleW: 4
    readonly property real gap: 5
    readonly property real minX: handleW / 2
    readonly property real maxX: Math.max(minX + 1, width - handleW / 2)
    readonly property real handleX: minX + (maxX - minX) * animValue
    readonly property real rightTrackW: Math.max(0, width - (handleX + handleW / 2 + gap))
    readonly property bool iconOnLeft: rightTrackW < 34

    Canvas {
        id: sliderCanvas
        anchors.fill: parent

        property real val: slider.animValue
        property color activeCol: slider.muted ? Theme.outlineVariant : Theme.primary
        property color trackCol: Theme.surfaceContainerHigh

        onValChanged: requestPaint()
        onActiveColChanged: requestPaint()
        onTrackColChanged: requestPaint()
        onWidthChanged: requestPaint()

        function drawAsymRect(ctx, x, y, w, h, rL, rR) {
            if (w <= 1) return;
            const rl = Math.min(rL, w / 2, h / 2);
            const rr = Math.min(rR, w / 2, h / 2);
            ctx.beginPath();
            ctx.moveTo(x + rl, y);
            ctx.lineTo(x + w - rr, y);
            ctx.quadraticCurveTo(x + w, y, x + w, y + rr);
            ctx.lineTo(x + w, y + h - rr);
            ctx.quadraticCurveTo(x + w, y + h, x + w - rr, y + h);
            ctx.lineTo(x + rl, y + h);
            ctx.quadraticCurveTo(x, y + h, x, y + h - rl);
            ctx.lineTo(x, y + rl);
            ctx.quadraticCurveTo(x, y, x + rl, y);
            ctx.closePath();
            ctx.fill();
        }

        onPaint: {
            const ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);

            const barH = 34;
            const barY = (height - barH) / 2;
            const gap = slider.gap;
            const handleW = slider.handleW;
            const handleX = slider.handleX;

            const leftW = Math.max(0, handleX - handleW / 2 - gap);
            if (leftW > 1.5) {
                ctx.fillStyle = activeCol;
                drawAsymRect(ctx, 0, barY, leftW, barH, 12, 4);
            }

            ctx.fillStyle = activeCol;
            drawAsymRect(ctx, handleX - handleW / 2, 1, handleW, height - 2, 2, 2);

            const rightX = handleX + handleW / 2 + gap;
            const rightW = Math.max(0, width - rightX);
            if (rightW > 1.5) {
                ctx.fillStyle = trackCol;
                drawAsymRect(ctx, rightX, barY, rightW, barH, 4, 12);
            }
        }
    }

    VectorIcon {
        anchors.verticalCenter: parent.verticalCenter
        x: slider.width - 28
        name: slider.iconName
        iconSize: 16
        color: Theme.fgSurface
        errorColor: Theme.fgSurface
        stateVolume: slider.animValue
        stateMuted: slider.muted
        opacity: slider.iconOnLeft ? 0.0 : 1.0
        Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
    }

    VectorIcon {
        anchors.verticalCenter: parent.verticalCenter
        x: Math.max(10, slider.handleX - slider.handleW / 2 - slider.gap - 28)
        name: slider.iconName
        iconSize: 16
        color: slider.muted ? Theme.fgSurface : Theme.fgPrimary
        errorColor: slider.muted ? Theme.fgSurface : Theme.fgPrimary
        stateVolume: slider.animValue
        stateMuted: slider.muted
        opacity: slider.iconOnLeft ? 1.0 : 0.0
        Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
        Behavior on color { ColorAnimation { duration: Motion.fast } }
    }

    MouseArea {
        id: dragArea
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor

        function valueAt(mx) {
            const span = Math.max(1, slider.maxX - slider.minX);
            return Math.max(0, Math.min(1, (mx - slider.minX) / span));
        }

        function flushAndSettle() {
            emitTimer.stop();
            if (slider.pendingEmitValue >= 0) {
                const v = slider.pendingEmitValue;
                slider.pendingEmitValue = -1.0;
                slider.valueEdited(v);
            }
            settleTimer.restart();
        }

        onPressed: mouse => {
            settleTimer.stop();
            emitTimer.stop();
            const v = valueAt(mouse.x);
            slider.dragValue = v;
            slider.userDragging = true;
            slider.pendingEmitValue = -1.0;
            slider.valueEdited(v);
            if (slider.playDragSound) Core.playSound("sliderDrag", v);
        }
        onPositionChanged: mouse => {
            if (!pressed) return;
            const v = valueAt(mouse.x);
            slider.dragValue = v;
            slider.pendingEmitValue = v;
            if (slider.playDragSound) Core.playSound("sliderDrag", v);
            if (!emitTimer.running) {
                emitTimer.start();
            }
        }
        onReleased: flushAndSettle()
        onCanceled: flushAndSettle()
    }
}
