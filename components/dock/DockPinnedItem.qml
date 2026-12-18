import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"
import ".."

Item {
    id: pinnedItem
    required property var dockWin
    required property string modelData
    readonly property int winCount: pinnedItem.dockWin.appWindowCount(modelData)
    readonly property int activeDot: pinnedItem.dockWin.activeWindowDotIndex(modelData)
    readonly property bool running: winCount > 0
    readonly property bool focused: pinnedItem.dockWin.isAppFocused(modelData)
    readonly property bool isDropHover: pinnedItem.dockWin.dropTargetAppId === modelData
    readonly property bool isBeingDragged: DragState.active && DragState.kind === "dock-pinned" && DragState.appId === modelData

    Layout.preferredWidth: 40
    Layout.preferredHeight: 42

    Rectangle {
        id: iconBg
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        anchors.topMargin: 2
        width: 34
        height: 34
        radius: (pinnedMouse.containsMouse || pinnedItem.isDropHover) ? 12 : 17
        color: pinnedItem.isDropHover
            ? Theme.primaryContainer
            : (pinnedItem.focused
                ? Theme.primaryContainer
                : (pinnedMouse.containsMouse ? Theme.surfaceContainerHigh : "transparent"))
        border.width: pinnedItem.isDropHover ? 1.5 : 0
        border.color: Theme.primary

        opacity: pinnedItem.isBeingDragged ? 0.32 : 1.0
        scale: pinnedItem.isBeingDragged ? 0.72 : (pinnedMouse.pressed ? 0.88 : ((pinnedMouse.containsMouse || pinnedItem.isDropHover) ? 1.14 : 1.0))
        Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
        Behavior on scale {
            SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
        }
        Behavior on radius { NumberAnimation { duration: Motion.fast } }
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        AppIcon {
            anchors.centerIn: parent
            width: 24
            height: 24
            source: Umbriel.iconForAppId(pinnedItem.modelData, false)
            fallbackName: pinnedItem.dockWin.appDisplayName(pinnedItem.modelData)
            selected: pinnedItem.focused
            badgeRadius: 7
            fontPixelSize: 11
        }
        // Multi-window count badge (top-right) when > 1 window is open
        Rectangle {
            visible: pinnedItem.winCount > 1
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.topMargin: -3
            anchors.rightMargin: -4
            height: 15
            width: Math.max(15, pinnedBadgeTxt.implicitWidth + 7)
            radius: 7.5
            color: pinnedItem.focused ? Theme.primary : Theme.surfaceContainerHighest
            border.width: 1
            border.color: Theme.glassBorder

            Text {
                id: pinnedBadgeTxt
                anchors.centerIn: parent
                text: pinnedItem.winCount > 9 ? "9+" : String(pinnedItem.winCount)
                color: pinnedItem.focused ? Theme.fgPrimary : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 9
                font.weight: Font.Bold
            }
        }
    }

    // Active / running / multi-window indicator pills
    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 1
        spacing: 2

        Repeater {
            model: Math.min(3, pinnedItem.winCount)
            delegate: Rectangle {
                required property int index
                readonly property bool isDotActive: index === pinnedItem.activeDot
                height: 3
                width: pinnedItem.winCount > 1
                    ? (isDotActive ? (pinnedItem.focused ? 12 : 8) : 4)
                    : (pinnedItem.focused ? 16 : 6)
                radius: 2
                color: pinnedItem.winCount > 1
                    ? (isDotActive ? (pinnedItem.focused ? Theme.primary : Theme.alpha(Theme.primary, 0.72)) : Theme.fgSurfaceVariant)
                    : (pinnedItem.focused ? Theme.primary : Theme.fgSurfaceVariant)

                Behavior on width {
                    SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping }
                }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
        }
    }

    MouseArea {
        id: pinnedMouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        property real pressX: 0
        property real pressY: 0
        property bool dragStarted: false

        onEntered: pinnedItem.dockWin.schedulePreview(pinnedItem.modelData, pinnedItem)
        onExited: pinnedItem.dockWin.leavePreviewIcon()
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
                    pinnedItem.dockWin.beginDockAppDrag("dock-pinned", pinnedItem.modelData);
                }
            }
        }
        onClicked: mouse => {
            if (dragStarted) { dragStarted = false; return; }
            if (mouse.button === Qt.RightButton) {
                pinnedItem.dockWin.closePreviewNow();
                const pt = pinnedItem.mapToItem(null, pinnedItem.width / 2, 0);
                ShellState.openAppMenu(pinnedItem.modelData, pinnedItem.modelData, pt.x, pt.y, true);
            } else if (pinnedItem.winCount > 1) {
                pinnedItem.dockWin.cycleAppWindow(pinnedItem.modelData);
            } else {
                pinnedItem.dockWin.closePreviewNow();
                Umbriel.launchAppId(pinnedItem.modelData);
            }
        }
    }
}
