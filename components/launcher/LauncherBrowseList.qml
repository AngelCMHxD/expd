import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import "../../theme"
import "../../services"
import ".."

ListView {
    id: browseList
    required property var launcher
    required property var appsModel
    readonly property bool shown: !browseList.launcher.isSearchMode && browseList.launcher.listViewMode
    visible: opacity > 0.01
    opacity: shown ? 1.0 : 0.0
    anchors.fill: parent
    anchors.rightMargin: 6
    clip: true
    spacing: 4
    model: browseList.appsModel
    boundsBehavior: Flickable.StopAtBounds

    Behavior on opacity { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }

    displaced: Transition {
        NumberAnimation { properties: "x,y"; duration: 140; easing.type: Easing.OutCubic }
    }

    ScrollBar.vertical: ScrollBar {
        policy: ScrollBar.AsNeeded
        width: 5
        contentItem: Rectangle { implicitWidth: 5; radius: 3; color: Theme.primary; opacity: 0.75 }
        background: Item {}
    }

    delegate: Rectangle {
        id: bRow
        required property string appId
        required property string appName
        required property string appIcon
        required property string appDesc
        required property string appCat
        required property int index
        readonly property bool isSelected: index === browseList.launcher.selectedIdx

        width: browseList.width - 8
        height: 48
        radius: Theme.radiusMedium
        color: isSelected
            ? Theme.alpha(Theme.primaryContainer, 0.85)
            : (bRowM.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.8) : "transparent")
        scale: bRowM.pressed ? 0.97 : 1.0
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 12

            AppIcon {
                Layout.preferredWidth: 30
                Layout.preferredHeight: 30
                source: bRow.appIcon
                fallbackName: bRow.appName
                selected: bRow.isSelected
                badgeRadius: 9
                fontPixelSize: 14
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: bRow.appName
                    color: bRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }
                Text {
                    Layout.fillWidth: true
                    visible: bRow.appDesc.length > 0
                    elide: Text.ElideRight
                    text: bRow.appDesc
                    color: bRow.isSelected ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }

            Rectangle {
                Layout.preferredHeight: 20
                Layout.preferredWidth: bCatTxt.implicitWidth + 12
                radius: 10
                color: Theme.alpha(Theme.surfaceContainerHighest, 0.8)
                Text {
                    id: bCatTxt
                    anchors.centerIn: parent
                    text: bRow.appCat
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
            }
        }

        MouseArea {
            id: bRowM
            anchors.fill: parent
            hoverEnabled: true
            preventStealing: Boolean(pressedButtons & Qt.LeftButton)
            cursorShape: Qt.PointingHandCursor
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            property real pressX: 0
            property real pressY: 0
            property bool dragStarted: false

            onPressed: mouse => {
                if (mouse.button === Qt.LeftButton) {
                    pressX = mouse.x;
                    pressY = mouse.y;
                    dragStarted = false;
                }
            }
            onPositionChanged: mouse => {
                if ((mouse.buttons & Qt.LeftButton) && !dragStarted) {
                    if (Math.hypot(mouse.x - pressX, mouse.y - pressY) >= 8) {
                        dragStarted = true;
                        browseList.launcher.beginAppDrag(bRow.appId, bRow.appName, bRow.appIcon);
                        return;
                    }
                }
                const pt = mapToItem(null, mouse.x, mouse.y);
                if (browseList.launcher.lastMouseX < 0) { browseList.launcher.lastMouseX = pt.x; browseList.launcher.lastMouseY = pt.y; return; }
                if (Math.abs(pt.x - browseList.launcher.lastMouseX) > 1.5 || Math.abs(pt.y - browseList.launcher.lastMouseY) > 1.5) {
                    browseList.launcher.lastMouseX = pt.x;
                    browseList.launcher.lastMouseY = pt.y;
                    browseList.launcher.selectedIdx = bRow.index;
                }
            }
            onClicked: mouse => {
                if (dragStarted) { dragStarted = false; return; }
                if (mouse.button === Qt.RightButton) {
                    const pt = bRow.mapToItem(null, mouse.x, mouse.y);
                    ShellState.openAppMenu(bRow.appId, bRow.appName, pt.x, pt.y, false);
                } else {
                    browseList.launcher.launchById(bRow.appId);
                }
            }
        }
    }
}
