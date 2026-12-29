import QtQuick
import QtQuick.Layouts
import "../../theme"

// M3 Expressive slider inspired by the paused media seek bar:
// rounded active/inactive tracks with a detached vertical pill handle and gap.
Item {
    id: root

    property real from: 0
    property real to: 1
    property real stepSize: 0
    property real value: 0
    property bool pressed: dragArea.pressed
    property bool playDragSound: true
    property color accentColor: Theme.primary
    signal moved()
    signal dragFinished()

    Layout.fillWidth: true
    Layout.preferredHeight: 28
    implicitHeight: 28
    implicitWidth: 200
    opacity: enabled ? 1.0 : 0.42

    property bool _ready: false
    property real _dragValue: value
    readonly property real _effectiveValue: dragArea.isDragging ? _dragValue : value
    readonly property real _span: Math.max(0.00001, to - from)
    readonly property real _frac: Math.max(0.0, Math.min(1.0, (_effectiveValue - from) / _span))
    property real _displayFrac: _frac

    Behavior on _displayFrac {
        enabled: root._ready
        SpringAnimation {
            spring: Motion.spatialSpring
            damping: Motion.spatialDamping
            epsilon: 0.0005
        }
    }

    Component.onCompleted: Qt.callLater(function() { root._ready = true; })

    readonly property real trackH: 6
    readonly property real handleW: dragArea.pressed ? 3 : 4
    readonly property real handleH: dragArea.pressed ? 24 : (dragArea.containsMouse ? 22 : 20)
    readonly property real gap: dragArea.pressed ? 5 : 6
    readonly property real minX: 2
    readonly property real maxX: Math.max(minX + 1, width - 2)
    readonly property real handleX: minX + (maxX - minX) * _displayFrac

    function _snap(raw) {
        const clamped = Math.max(from, Math.min(to, raw));
        if (stepSize > 0) {
            const steps = Math.round((clamped - from) / stepSize);
            return Math.max(from, Math.min(to, from + steps * stepSize));
        }
        return clamped;
    }

    function _applyFromX(mx) {
        const frac = Math.max(0.0, Math.min(1.0, (mx - minX) / Math.max(1, maxX - minX)));
        const next = _snap(from + frac * _span);
        if (Math.abs(next - _dragValue) > 0.000001 || !dragArea.isDragging) {
            _dragValue = next;
            value = next;
            root.moved();
            if (root.playDragSound) Core.playSound("sliderDrag", (next - from) / _span);
        }
    }

    // Active left track
    Rectangle {
        id: activeTrack
        x: 0
        y: (root.height - root.trackH) / 2
        width: Math.max(0, root.handleX - root.handleW / 2 - root.gap)
        height: root.trackH
        radius: height / 2
        color: root.accentColor
        visible: width > 1.5
        Behavior on color { ColorAnimation { duration: Motion.fast } }
    }

    // Inactive right track
    Rectangle {
        id: inactiveTrack
        x: root.handleX + root.handleW / 2 + root.gap
        y: (root.height - root.trackH) / 2
        width: Math.max(0, root.width - x)
        height: root.trackH
        radius: height / 2
        color: Theme.alpha(Theme.fgSurface, 0.22)
        visible: width > 1.5
    }

    // Detached vertical pill handle
    Rectangle {
        id: handle
        width: root.handleW
        height: root.handleH
        radius: width / 2
        x: root.handleX - width / 2
        y: (root.height - height) / 2
        color: root.accentColor

        Behavior on color { ColorAnimation { duration: Motion.fast } }
        Behavior on width { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }
        Behavior on height { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
    }

    MouseArea {
        id: dragArea
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: true
        preventStealing: true
        cursorShape: root.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
        property bool isDragging: false

        onPressed: mouse => {
            isDragging = true;
            root._dragValue = root.value;
            root._applyFromX(mouse.x);
        }
        onPositionChanged: mouse => {
            if (!isDragging) return;
            root._applyFromX(mouse.x);
        }
        onReleased: {
            isDragging = false;
            root.dragFinished();
        }
        onCanceled: {
            isDragging = false;
            root.dragFinished();
        }
    }
}
