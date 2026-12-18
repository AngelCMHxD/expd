import QtQuick
import QtQuick.Layouts
import "../../theme"

Rectangle {
    id: footerRoot
    required property var launcher
    Layout.fillWidth: true
    Layout.preferredHeight: 32
    radius: 12
    color: Theme.alpha(Theme.surfaceContainerHigh, 0.6)

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 8
        spacing: 12

        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: 16
            clip: true

            Text {
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: footerRoot.launcher.isSearchMode ? 0 : 6
                opacity: footerRoot.launcher.isSearchMode ? 1.0 : 0.0
                text: "↵ Run / Open   ·   ↑↓ Navigate   ·   Esc Clear"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                Behavior on anchors.verticalCenterOffset { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: footerRoot.launcher.isSearchMode ? -6 : 0
                opacity: footerRoot.launcher.isSearchMode ? 0.0 : 1.0
                text: "↵ Launch   ·   Tab " + (footerRoot.launcher.listViewMode ? "Grid" : "List") + "   ·   Right-click Menu"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                Behavior on anchors.verticalCenterOffset { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
            }
        }

        // Quick system action buttons
        Row {
            spacing: 4
            Repeater {
                model: [
                    { icon: "󰸉", cmd: "cmd:wallpapers" },
                    { icon: "󰒓", cmd: "cmd:settings" },
                    { icon: "󰌾", cmd: "cmd:lock" },
                    { icon: "󰐥", cmd: "cmd:session" }
                ]
                delegate: Rectangle {
                    required property var modelData
                    width: 24
                    height: 24
                    radius: 12
                    color: qActM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                    scale: qActM.pressed ? 0.86 : (qActM.containsMouse ? 1.12 : 1.0)
                    Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text { anchors.centerIn: parent; text: modelData.icon; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 13 }
                    MouseArea {
                        id: qActM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: footerRoot.launcher.executeSystemCommand(modelData.cmd)
                    }
                }
            }
        }
    }
}
