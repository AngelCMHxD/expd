import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"
import ".."

Item {
    id: runItem
    required property var dockWin
    required property string modelData
    readonly property int winCount: runItem.dockWin.appWindowCount(modelData)
    readonly property int activeDot: runItem.dockWin.activeWindowDotIndex(modelData)
    readonly property bool focused: runItem.dockWin.isAppFocused(modelData)
    readonly property bool isDropHover: runItem.dockWin.dropTargetAppId === modelData
    readonly property bool isBeingDragged: DragState.active && DragState.kind === "dock-running" && DragState.appId === modelData

    Layout.preferredWidth: 40
    Layout.preferredHeight: 42

    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        anchors.topMargin: 2
        width: 34
        height: 34
        radius: (runMouse.containsMouse || runItem.isDropHover) ? 12 : 17
        color: runItem.isDropHover
            ? Theme.primaryContainer
            : (runItem.focused
                ? Theme.secondaryContainer
                : (runMouse.containsMouse ? Theme.surfaceContainerHigh : "transparent"))
        border.width: runItem.isDropHover ? 1.5 : 0
        border.color: Theme.primary

        opacity: runItem.isBeingDragged ? 0.32 : 1.0
        scale: runItem.isBeingDragged ? 0.72 : (runMouse.pressed ? 0.88 : ((runMouse.containsMouse || runItem.isDropHover) ? 1.14 : 1.0))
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
            source: Umbriel.iconForAppId(runItem.modelData, false)
            fallbackName: runItem.dockWin.appDisplayName(runItem.modelData)
            selected: runItem.focused
            badgeRadius: 7
            fontPixelSize: 11
        }
        // Multi-window count badge (top-right) when > 1 window is open
        Rectangle {
            visible: runItem.winCount > 1
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.topMargin: -3
            anchors.rightMargin: -4
            height: 15
            width: Math.max(15, runBadgeTxt.implicitWidth + 7)
            radius: 7.5
            color: runItem.focused ? Theme.primary : Theme.surfaceContainerHighest
            border.width: 1
            border.color: Theme.glassBorder

            Text {
                id: runBadgeTxt
                anchors.centerIn: parent
                text: runItem.winCount > 9 ? "9+" : String(runItem.winCount)
                color: runItem.focused ? Theme.fgPrimary : Theme.fgSurface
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
            model: Math.min(3, Math.max(1, runItem.winCount))
            delegate: Rectangle {
                required property int index
                readonly property bool isDotActive: index === runItem.activeDot
                height: 3
                width: runItem.winCount > 1
                    ? (isDotActive ? (runItem.focused ? 12 : 8) : 4)
                    : (runItem.focused ? 16 : 6)
                radius: 2
                color: runItem.winCount > 1
                    ? (isDotActive ? (runItem.focused ? Theme.primary : Theme.alpha(Theme.primary, 0.72)) : Theme.fgSurfaceVariant)
                    : (runItem.focused ? Theme.primary : Theme.fgSurfaceVariant)

                Behavior on width {
                    SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping }
                }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
        }
    }

    MouseArea {
        id: runMouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        property real pressX: 0
        property real pressY: 0
        property bool dragStarted: false

        onEntered: runItem.dockWin.schedulePreview(runItem.modelData, runItem)
        onExited: runItem.dockWin.leavePreviewIcon()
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
                    runItem.dockWin.beginDockAppDrag("dock-running", runItem.modelData);
                }
            }
        }
        onClicked: mouse => {
            if (dragStarted) { dragStarted = false; return; }
            if (mouse.button === Qt.RightButton) {
                runItem.dockWin.closePreviewNow();
                const pt = runItem.mapToItem(null, runItem.width / 2, 0);
                ShellState.openAppMenu(runItem.modelData, runItem.modelData, pt.x, pt.y, true);
            } else if (runItem.winCount > 1) {
                runItem.dockWin.cycleAppWindow(runItem.modelData);
            } else {
                runItem.dockWin.closePreviewNow();
                const wid = runItem.dockWin.firstWindowId(runItem.modelData);
                if (wid) Umbriel.focusWindow(wid);
            }
        }
    }
}
