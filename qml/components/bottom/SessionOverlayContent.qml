import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

// M3 Expressive Session / Power overlay content (1-4 / L-S-R-P keyboard shortcuts).
Item {
    id: sessRoot

    signal requestClose()
    readonly property real preferredHeight: col.implicitHeight + 36

    function focusKeys() {
        sessRoot.forceActiveFocus();
    }

    function runAction(action) {
        requestClose();
        if (action === "lock") Core.dispatch("session.lock", {});
        else if (action === "suspend") Core.dispatch("session.suspend", {});
        else if (action === "reboot") Core.dispatch("session.reboot", {});
        else if (action === "poweroff") Core.dispatch("session.poweroff", {});
    }

    focus: true
    Keys.onEscapePressed: requestClose()
    Keys.onPressed: event => {
        if (event.key === Qt.Key_1 || event.key === Qt.Key_L) runAction("lock");
        else if (event.key === Qt.Key_2 || event.key === Qt.Key_S) runAction("suspend");
        else if (event.key === Qt.Key_3 || event.key === Qt.Key_R) runAction("reboot");
        else if (event.key === Qt.Key_4 || event.key === Qt.Key_P) runAction("poweroff");
    }

    ColumnLayout {
        id: col
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 18
        spacing: 14

        RowLayout {
            Layout.fillWidth: true

            Text {
                text: "Power & Session"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 14
                font.weight: Font.DemiBold
            }

            Item { Layout.fillWidth: true }

            Text {
                text: "Press 1–4 or Esc"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            Repeater {
                model: [
                    { num: "1", iconName: "lock", glyph: "", label: "Lock", action: "lock", danger: false },
                    { num: "2", iconName: "moon", glyph: "", label: "Suspend", action: "suspend", danger: false },
                    { num: "3", iconName: "refresh", glyph: "", label: "Reboot", action: "reboot", danger: false },
                    { num: "4", iconName: "power", glyph: "", label: "Power Off", action: "poweroff", danger: true }
                ]

                delegate: Rectangle {
                    id: btn
                    required property var modelData
                    readonly property color hoverFg: btn.modelData.danger ? Theme.fgError : Theme.fgPrimaryContainer
                    Layout.fillWidth: true
                    Layout.preferredHeight: 92
                    radius: m.containsMouse ? 24 : 18
                    color: Theme.surfaceContainerHigh

                    scale: m.pressed ? 0.93 : (m.containsMouse ? 1.04 : 1.0)
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on radius { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        color: btn.modelData.danger ? Theme.error : Theme.primaryContainer
                        opacity: m.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                    }

                    // Shortcut keycap badge (1-4)
                    Rectangle {
                        anchors.top: parent.top
                        anchors.right: parent.right
                        anchors.margins: 8
                        width: 18
                        height: 18
                        radius: 6
                        color: m.containsMouse
                            ? Theme.alpha(btn.hoverFg, 0.2)
                            : Theme.surfaceContainerHighest

                        Text {
                            anchors.centerIn: parent
                            text: btn.modelData.num
                            color: m.containsMouse ? btn.hoverFg : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            font.weight: Font.Bold
                        }
                    }

                    Column {
                        anchors.centerIn: parent
                        spacing: 7

                        VectorIcon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            name: btn.modelData.iconName
                            iconSize: 22
                            color: m.containsMouse ? btn.hoverFg : Theme.fgSurface
                        }

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: btn.modelData.label
                            color: m.containsMouse ? btn.hoverFg : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }
                    }

                    MouseArea {
                        id: m
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: sessRoot.runAction(btn.modelData.action)
                    }
                }
            }
        }
    }
}
