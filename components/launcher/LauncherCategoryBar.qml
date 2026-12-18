import QtQuick
import QtQuick.Layouts
import "../../theme"

Flickable {
    id: catBar
    required property var launcher
    readonly property bool shown: !catBar.launcher.isSearchMode
    opacity: shown ? 1.0 : 0.0
    enabled: shown
    Layout.fillWidth: true
    Layout.preferredHeight: shown ? 30 : 0
    Layout.bottomMargin: shown ? 0 : -12
    contentWidth: catRow.implicitWidth
    contentHeight: 30
    clip: true
    boundsBehavior: Flickable.StopAtBounds

    Behavior on Layout.preferredHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
    Behavior on Layout.bottomMargin { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
    Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

    Row {
        id: catRow
        spacing: 6
        height: 30

        Repeater {
            model: catBar.launcher.availableCategories

            delegate: Rectangle {
                id: catChip
                required property string modelData
                readonly property bool active: catBar.launcher.activeCategory === modelData

                height: 28
                width: catTxt.implicitWidth + 22
                radius: 14
                anchors.verticalCenter: parent.verticalCenter
                color: active
                    ? Theme.primaryContainer
                    : (catM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                border.width: active ? 1 : 0
                border.color: Theme.alpha(Theme.primary, 0.4)

                scale: catM.pressed ? 0.94 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    id: catTxt
                    anchors.centerIn: parent
                    text: catChip.modelData
                    color: catChip.active ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: catChip.active ? Font.DemiBold : Font.Medium
                }

                MouseArea {
                    id: catM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: catBar.launcher.activeCategory = catChip.modelData
                }
            }
        }
    }
}
