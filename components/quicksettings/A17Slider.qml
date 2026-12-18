import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Item {
    id: slider
    property string icon: ""
    property real value: 0.5
    property bool muted: false
    signal valueEdited(real v)

    Layout.fillWidth: true
    Layout.preferredHeight: 40

    // Local drag mirror so dragging is always instant and never fights external updates
    property real animValue: Math.max(0.0, Math.min(1.0, value))
    Behavior on animValue {
        enabled: !dragArea.isDragging
        NumberAnimation { duration: 280; easing.type: Easing.OutCubic }
    }

    readonly property real handleW: 4
    readonly property real gap: 5
    readonly property real minX: handleW / 2
    readonly property real maxX: Math.max(minX + 1, width - handleW / 2)
    readonly property real handleX: minX + (maxX - minX) * animValue
    readonly property real rightTrackW: Math.max(0, width - (handleX + handleW / 2 + gap))
    // Flip icon to the left of the handle before the right track gets too tight for it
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

            // Left active bar (fills cleanly all the way to handle at 100%, vanishes cleanly at 0%)
            const leftW = Math.max(0, handleX - handleW / 2 - gap);
            if (leftW > 1.5) {
                ctx.fillStyle = activeCol;
                drawAsymRect(ctx, 0, barY, leftW, barH, 12, 4);
            }

            // Detached tall vertical handle pill
            ctx.fillStyle = activeCol;
            drawAsymRect(ctx, handleX - handleW / 2, 1, handleW, height - 2, 2, 2);

            // Right inactive track (vanishes cleanly at 100%)
            const rightX = handleX + handleW / 2 + gap;
            const rightW = Math.max(0, width - rightX);
            if (rightW > 1.5) {
                ctx.fillStyle = trackCol;
                drawAsymRect(ctx, rightX, barY, rightW, barH, 4, 12);
            }
        }
    }

    // Decorative slider icon (never clickable): sits in the right track while there is room,
    // and flips smoothly to the left of the handle before it can be covered or clipped
    Text {
        id: rightSideIcon
        anchors.verticalCenter: parent.verticalCenter
        x: slider.width - 28
        text: slider.icon
        color: Theme.fgSurface
        font.family: Theme.fontMono
        font.pixelSize: 16
        opacity: slider.iconOnLeft ? 0.0 : 1.0
        Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
    }

    Text {
        id: leftSideIcon
        anchors.verticalCenter: parent.verticalCenter
        x: Math.max(10, slider.handleX - slider.handleW / 2 - slider.gap - 28)
        text: slider.icon
        color: slider.muted ? Theme.fgSurface : Theme.fgPrimary
        font.family: Theme.fontMono
        font.pixelSize: 16
        opacity: slider.iconOnLeft ? 1.0 : 0.0
        Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
        Behavior on color { ColorAnimation { duration: Motion.fast } }
    }

    MouseArea {
        id: dragArea
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        property bool isDragging: false
        property real pressX: 0

        function updateFromX(mx) {
            const span = Math.max(1, slider.maxX - slider.minX);
            const v = Math.max(0, Math.min(1, (mx - slider.minX) / span));
            slider.valueEdited(v);
        }
        onPressed: mouse => {
            isDragging = false;
            pressX = mouse.x;
            updateFromX(mouse.x);
        }
        onPositionChanged: mouse => {
            if (!pressed) return;
            if (!isDragging && Math.abs(mouse.x - pressX) > 4) {
                isDragging = true;
            }
            if (isDragging) updateFromX(mouse.x);
        }
        onReleased: isDragging = false
        onCanceled: isDragging = false
    }
}
