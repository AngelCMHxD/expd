import QtQuick
import QtQuick.Controls
import "../../theme"
import "../../services"
import ".."

GridView {
    id: appGrid
    required property var launcher
    required property var appsModel
    readonly property bool shown: !appGrid.launcher.isSearchMode && !appGrid.launcher.listViewMode
    visible: opacity > 0.01
    opacity: shown ? 1.0 : 0.0
    anchors.fill: parent
    anchors.rightMargin: 6
    clip: true
    cellWidth: Math.floor(width / 6)
    cellHeight: 88
    model: appGrid.appsModel
    boundsBehavior: Flickable.StopAtBounds

    Behavior on opacity { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }

    add: Transition {
        ParallelAnimation {
            NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: 130; easing.type: Easing.OutCubic }
            NumberAnimation { property: "scale"; from: 0.72; to: 1.0; duration: 180; easing.type: Easing.OutBack; easing.overshoot: 1.25 }
        }
    }
    remove: Transition {
        ParallelAnimation {
            NumberAnimation { property: "opacity"; to: 0.0; duration: 90; easing.type: Easing.InCubic }
            NumberAnimation { property: "scale"; to: 0.72; duration: 90; easing.type: Easing.InCubic }
        }
    }
    move: Transition {
        ParallelAnimation {
            NumberAnimation { properties: "x,y"; duration: 160; easing.type: Easing.OutCubic }
            NumberAnimation { property: "opacity"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
            NumberAnimation { property: "scale"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
        }
    }
    displaced: Transition {
        ParallelAnimation {
            NumberAnimation { properties: "x,y"; duration: 160; easing.type: Easing.OutCubic }
            NumberAnimation { property: "opacity"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
            NumberAnimation { property: "scale"; to: 1.0; duration: 120; easing.type: Easing.OutCubic }
        }
    }

    ScrollBar.vertical: ScrollBar {
        policy: ScrollBar.AsNeeded
        width: 5
        contentItem: Rectangle { implicitWidth: 5; radius: 3; color: Theme.primary; opacity: 0.75 }
        background: Item {}
    }

    // Standalone gliding selection highlight
    Rectangle {
        id: gridHighlight
        z: -1
        readonly property bool active: appGrid.shown && appGrid.appsModel.count > 0 && appGrid.launcher.selectedIdx >= 0 && appGrid.launcher.selectedIdx < appGrid.appsModel.count
        visible: opacity > 0.01
        opacity: active ? 1.0 : 0.0
        property real animX: (appGrid.launcher.selectedIdx % 6) * appGrid.cellWidth + 4
        property real animY: Math.floor(appGrid.launcher.selectedIdx / 6) * appGrid.cellHeight + 4
        Behavior on animX { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
        Behavior on animY { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
        Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }

        x: animX
        y: animY - appGrid.contentY
        width: Math.max(0, appGrid.cellWidth - 8)
        height: appGrid.cellHeight - 8
        radius: Theme.radiusMedium
        color: Theme.alpha(Theme.primaryContainer, 0.85)
    }

    delegate: Item {
        id: appCell
        required property string appId
        required property string appName
        required property string appIcon
        required property int index
        readonly property bool isSelected: index === appGrid.launcher.selectedIdx
        readonly property bool isBeingDragged: DragState.active && DragState.kind === "launcher-app" && DragState.appId === appId

        width: appGrid.cellWidth
        height: appGrid.cellHeight

        Rectangle {
            anchors.fill: parent
            anchors.margins: 4
            radius: appCell.isBeingDragged ? 20 : Theme.radiusMedium
            color: (!appCell.isSelected && cellMouse.containsMouse)
                ? Theme.alpha(Theme.surfaceContainerHigh, 0.8)
                : "transparent"

            opacity: appCell.isBeingDragged ? 0.32 : 1.0
            scale: appCell.isBeingDragged ? 0.68 : (cellMouse.pressed ? 0.92 : (cellMouse.containsMouse ? 1.05 : 1.0))
            Behavior on opacity { NumberAnimation { duration: 130; easing.type: Easing.OutQuad } }
            Behavior on radius { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Column {
                anchors.centerIn: parent
                width: parent.width - 8
                spacing: 6

                AppIcon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 42
                    height: 42
                    source: appCell.appIcon
                    fallbackName: appCell.appName
                    selected: appCell.isSelected
                    badgeRadius: 12
                    fontPixelSize: 19
                }

                Item {
                    id: labelClip
                    width: parent.width
                    height: nameText.implicitHeight
                    clip: true

                    readonly property bool isTruncated: nameText.implicitWidth > width + 1
                    readonly property real overflow: isTruncated ? (Math.max(nameText.implicitWidth, nameText.paintedWidth) - width + 6) : 0
                    readonly property bool shouldMarquee: isTruncated && (appCell.isSelected || cellMouse.containsMouse)

                    onShouldMarqueeChanged: {
                        if (!shouldMarquee) {
                            marqueeAnim.stop();
                            nameText.x = 0;
                        }
                    }

                    Text {
                        id: nameText
                        x: 0
                        width: labelClip.shouldMarquee ? implicitWidth : labelClip.width
                        horizontalAlignment: labelClip.shouldMarquee ? Text.AlignLeft : Text.AlignHCenter
                        elide: labelClip.shouldMarquee ? Text.ElideNone : Text.ElideRight
                        text: appCell.appName
                        color: appCell.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: appCell.isSelected ? Font.DemiBold : Font.Normal
                    }

                    SequentialAnimation {
                        id: marqueeAnim
                        running: labelClip.shouldMarquee
                        loops: Animation.Infinite
                        PauseAnimation { duration: 350 }
                        NumberAnimation { target: nameText; property: "x"; to: -labelClip.overflow; duration: Math.max(800, labelClip.overflow * 28); easing.type: Easing.InOutSine }
                        PauseAnimation { duration: 700 }
                        NumberAnimation { target: nameText; property: "x"; to: 0; duration: Math.max(600, labelClip.overflow * 20); easing.type: Easing.InOutSine }
                        PauseAnimation { duration: 400 }
                    }
                }
            }
        }

        MouseArea {
            id: cellMouse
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
                        appGrid.launcher.beginAppDrag(appCell.appId, appCell.appName, appCell.appIcon);
                        return;
                    }
                }
                const pt = mapToItem(null, mouse.x, mouse.y);
                if (appGrid.launcher.lastMouseX < 0) { appGrid.launcher.lastMouseX = pt.x; appGrid.launcher.lastMouseY = pt.y; return; }
                if (Math.abs(pt.x - appGrid.launcher.lastMouseX) > 1.5 || Math.abs(pt.y - appGrid.launcher.lastMouseY) > 1.5) {
                    appGrid.launcher.lastMouseX = pt.x;
                    appGrid.launcher.lastMouseY = pt.y;
                    appGrid.launcher.selectedIdx = appCell.index;
                }
            }
            onClicked: mouse => {
                if (dragStarted) { dragStarted = false; return; }
                if (mouse.button === Qt.RightButton) {
                    const pt = appCell.mapToItem(null, mouse.x, mouse.y);
                    ShellState.openAppMenu(appCell.appId, appCell.appName, pt.x, pt.y, false);
                } else {
                    appGrid.launcher.launchById(appCell.appId);
                }
            }
        }
    }
}
