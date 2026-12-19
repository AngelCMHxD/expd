import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"

// Exact v1 Expressive Shell OSD Pill (lazy-loaded by Shell.qml, unloads on closedDone)
LayerWindow {
    id: osdWin

    property string osdIconName: "volume"
    property string osdLabel: ""
    property real osdValue: 0
    property bool osdIsMuted: false
    property bool active: false
    signal closedDone()

    readonly property string dockMode: (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup"

    layerVisible: true
    anchorBottom: true
    marginBottom: Core.sideBySide
        ? (dockMode === "always" ? 96 : 56)
        : (dockMode === "popup" ? 72 : (dockMode === "always" ? 8 : 16))
    width: 264
    height: 68
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: "none"
    scope: "expressive-osd"
    maskEnabled: true
    maskRect: Qt.rect(0, 0, 0, 0) // Pure click-through OSD

    Timer {
        id: openTrigger
        interval: 16
        onTriggered: pill.state = "open"
    }

    Timer {
        id: hideTimer
        interval: 1600
        onTriggered: {
            osdWin.active = false;
            openTrigger.stop();
            pill.state = "closed";
        }
    }

    function show(iconName, val, muted, label) {
        osdIconName = iconName;
        osdValue = Math.max(0, Math.min(1, val));
        osdIsMuted = muted;
        osdLabel = label || (Math.round(osdValue * 100) + "%");
        active = true;
        if (pill.state !== "open") {
            openTrigger.restart();
        }
        hideTimer.restart();
    }

    Component.onCompleted: {
        if (active) {
            openTrigger.restart();
            hideTimer.restart();
        }
    }

    Rectangle {
        id: pill
        anchors.centerIn: parent
        width: 224
        height: 44
        radius: Theme.radiusPill
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.glassBorder

        transformOrigin: Item.Bottom
        state: "closed"
        opacity: 0.0
        scale: 0.84
        transform: Translate { id: pillTranslate; y: 14 }

        states: [
            State {
                name: "open"
                PropertyChanges { target: pill; opacity: 1.0; scale: 1.0 }
                PropertyChanges { target: pillTranslate; y: 0 }
            },
            State {
                name: "closed"
                PropertyChanges { target: pill; opacity: 0.0; scale: 0.84 }
                PropertyChanges { target: pillTranslate; y: 14 }
            }
        ]

        transitions: [
            Transition {
                from: "closed"; to: "open"
                ParallelAnimation {
                    NumberAnimation { target: pill; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                    SpringAnimation { target: pill; property: "scale"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                    SpringAnimation { target: pillTranslate; property: "y"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                }
            },
            Transition {
                from: "open"; to: "closed"
                SequentialAnimation {
                    ParallelAnimation {
                        NumberAnimation { target: pill; property: "opacity"; duration: 120; easing.type: Easing.OutQuad }
                        NumberAnimation { target: pill; property: "scale"; duration: 130; easing.type: Easing.InCubic }
                        NumberAnimation { target: pillTranslate; property: "y"; duration: 130; easing.type: Easing.InCubic }
                    }
                    ScriptAction {
                        script: {
                            if (!osdWin.active) osdWin.closedDone();
                        }
                    }
                }
            }
        ]

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 16
            spacing: 12

            VectorIcon {
                name: osdWin.osdIconName
                iconSize: 17
                color: osdWin.osdIsMuted ? Theme.error : Theme.primary
                errorColor: Theme.error
                stateVolume: osdWin.osdValue
                stateMuted: osdWin.osdIsMuted
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 8
                radius: 4
                color: Theme.surfaceContainerHighest
                clip: true

                Rectangle {
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    width: parent.width * osdWin.osdValue
                    radius: 4
                    color: osdWin.osdIsMuted ? Theme.outlineVariant : Theme.primary

                    Behavior on width {
                        SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping }
                    }
                }
            }

            Text {
                Layout.preferredWidth: 44
                horizontalAlignment: Text.AlignRight
                text: osdWin.osdLabel
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
        }
    }
}
