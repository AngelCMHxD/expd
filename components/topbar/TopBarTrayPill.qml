import QtQuick
import QtQuick.Layouts
import Quickshell.Services.SystemTray
import "../../theme"
import "../../services"

Row {
    id: trayRow
    readonly property bool shown: ShellState.isTopBarItemEnabled("tray") && trayRepeater.count > 0
    visible: opacity > 0.01 || Layout.preferredWidth > 1
    opacity: shown ? 1.0 : 0.0
    scale: shown ? 1.0 : 0.75
    Layout.preferredWidth: shown ? implicitWidth : 0
    clip: true
    spacing: 0
    Layout.alignment: Qt.AlignVCenter
    Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
    Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }
    move: Transition {
        NumberAnimation { properties: "x"; duration: Motion.medium; easing.type: Easing.OutCubic }
    }

    Repeater {
        id: trayRepeater
        model: SystemTray.items

        delegate: Item {
            id: traySlot
            required property var modelData
            readonly property string itemId: String(modelData.id || modelData.title || "")
            readonly property bool hiddenByUser: ShellState.isTrayHidden(itemId)
            property bool entered: false
            readonly property bool shown: !hiddenByUser && entered

            Component.onCompleted: entered = true

            visible: opacity > 0.01 || width > 0.5
            width: shown ? 26 : 0
            height: 22
            opacity: shown ? 1.0 : 0.0
            scale: shown ? 1.0 : 0.5
            clip: true

            Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }

            Rectangle {
                id: trayBtn
                anchors.centerIn: parent
                width: 22
                height: 22
                radius: 11
                color: trayM.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent"
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Image {
                    anchors.centerIn: parent
                    width: 15
                    height: 15
                    sourceSize.width: 30
                    sourceSize.height: 30
                    smooth: true
                    mipmap: true
                    source: traySlot.modelData.icon || ""
                }

                MouseArea {
                    id: trayM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                    onClicked: mouse => {
                        if (mouse.button === Qt.MiddleButton || (mouse.button === Qt.RightButton && (mouse.modifiers & Qt.ShiftModifier))) {
                            ShellState.toggleHideTray(traySlot.itemId);
                        } else if (mouse.button === Qt.RightButton || traySlot.modelData.onlyMenu) {
                            const pt = trayBtn.mapToItem(null, trayBtn.width / 2, trayBtn.height);
                            ShellState.openTrayMenu(traySlot.modelData, traySlot.itemId, pt.x);
                        } else {
                            traySlot.modelData.activate();
                        }
                    }
                }
            }
        }
    }
}
