import QtQuick
import Quickshell
import Quickshell.Wayland
import "../../theme"
import "../../services"

PanelWindow {
    id: ctxWin
    required property var iconsLayer
    screen: ctxWin.iconsLayer.modelData
    visible: ctxWin.iconsLayer.menuWindowVisible

    anchors { top: true; bottom: true; left: true; right: true }
    exclusiveZone: 0
    color: "transparent"

    WlrLayershell.namespace: "expressive-shade"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: ctxWin.iconsLayer.menuOpen ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

    MouseArea {
        anchors.fill: parent
        onClicked: ctxWin.iconsLayer.closeContextMenu()
    }

    Rectangle {
        id: ctxCard
        readonly property bool openLeft: (ctxWin.iconsLayer.menuX + width + 10) > ctxWin.width
        readonly property bool openUp: (ctxWin.iconsLayer.menuY + height + 10) > ctxWin.height

        x: openLeft
            ? Math.max(10, ctxWin.iconsLayer.menuX - width)
            : Math.min(ctxWin.width - width - 10, ctxWin.iconsLayer.menuX)
        y: openUp
            ? Math.max(42, ctxWin.iconsLayer.menuY - height)
            : Math.min(ctxWin.height - height - 10, ctxWin.iconsLayer.menuY)
        width: 224
        height: ctxCol.implicitHeight + 12
        radius: 18
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.glassBorder
        clip: true

        transformOrigin: openLeft
            ? (openUp ? Item.BottomRight : Item.TopRight)
            : (openUp ? Item.BottomLeft : Item.TopLeft)
        state: ctxWin.iconsLayer.menuOpen ? "open" : "closed"
        opacity: 0.0
        scale: 0.88
        transform: Translate { id: ctxTranslate; y: ctxCard.openUp ? 8 : -8 }

        states: [
            State {
                name: "open"
                PropertyChanges { target: ctxCard; opacity: 1.0; scale: 1.0 }
                PropertyChanges { target: ctxTranslate; y: 0 }
            },
            State {
                name: "closed"
                PropertyChanges { target: ctxCard; opacity: 0.0; scale: 0.88 }
                PropertyChanges { target: ctxTranslate; y: ctxCard.openUp ? 8 : -8 }
            }
        ]

        transitions: [
            Transition {
                from: "closed"; to: "open"
                ParallelAnimation {
                    NumberAnimation { target: ctxCard; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                    SpringAnimation { target: ctxCard; property: "scale"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                    SpringAnimation { target: ctxTranslate; property: "y"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                }
            },
            Transition {
                from: "open"; to: "closed"
                ParallelAnimation {
                    NumberAnimation { target: ctxCard; property: "opacity"; duration: 100; easing.type: Easing.OutQuad }
                    NumberAnimation { target: ctxCard; property: "scale"; duration: 110; easing.type: Easing.InCubic }
                    NumberAnimation { target: ctxTranslate; property: "y"; duration: 110; easing.type: Easing.InCubic }
                }
            }
        ]

        focus: ctxWin.iconsLayer.menuOpen
        Keys.onEscapePressed: ctxWin.iconsLayer.closeContextMenu()

        MouseArea { anchors.fill: parent }

        Column {
            id: ctxCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 6
            spacing: 2

            Repeater {
                model: ctxWin.iconsLayer.menuItem ? [
                    { id: "open",    icon: "󰏌", label: ctxWin.iconsLayer.selectedNames.length > 1 ? ("Open (" + ctxWin.iconsLayer.selectedNames.length + ")") : "Open", danger: false, checked: false },
                    { id: "folder",  icon: "󰉋", label: "Open Desktop folder", danger: false, checked: false },
                    { id: "refresh", icon: "󰑐", label: "Refresh", danger: false, checked: false },
                    { id: "trash",   icon: "󰆴", label: ctxWin.iconsLayer.selectedNames.length > 1 ? ("Move to Trash (" + ctxWin.iconsLayer.selectedNames.length + ")") : "Move to Trash", danger: true, checked: false }
                ] : [
                    { id: "folder",      icon: "󰉋", label: "Open Desktop folder", danger: false, checked: false },
                    { id: "refresh",     icon: "󰑐", label: "Refresh", danger: false, checked: false },
                    { id: "toggleIcons", icon: "󰀻", label: "Show desktop icons", danger: false, checked: ShellState.desktopIconsVisible },
                    { id: "toggleGrid",  icon: "󰋁", label: "Snap icons to grid", danger: false, checked: ShellState.desktopIconsSnapGrid },
                    { id: "editWidgets", icon: "󰖲", label: ShellState.editingDesktopWidgets ? "Done editing widgets" : "Edit desktop widgets", danger: false, checked: ShellState.editingDesktopWidgets }
                ]
                delegate: Rectangle {
                    required property var modelData
                    width: ctxCol.width
                    height: 36
                    radius: 12
                    color: rowM.containsMouse
                        ? (modelData.danger ? Theme.error : Theme.surfaceContainerHighest)
                        : "transparent"
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 10
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.icon
                            color: rowM.containsMouse && modelData.danger ? Theme.fgError : (modelData.danger ? Theme.error : Theme.fgSurface)
                            font.family: Theme.fontMono
                            font.pixelSize: 15
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                        }
                        Text {
                            width: parent.width - 46
                            elide: Text.ElideRight
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.label
                            color: rowM.containsMouse && modelData.danger ? Theme.fgError : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                        }
                        Text {
                            visible: modelData.checked
                            anchors.verticalCenter: parent.verticalCenter
                            text: "󰄬"
                            color: Theme.primary
                            font.family: Theme.fontMono
                            font.pixelSize: 14
                        }
                    }

                    MouseArea {
                        id: rowM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const it = ctxWin.iconsLayer.menuItem;
                            const sel = ctxWin.iconsLayer.selectedNames.slice();
                            ctxWin.iconsLayer.closeContextMenu();
                            if (modelData.id === "open") {
                                const targets = (DesktopIcons.items || []).filter(x => sel.indexOf(x.name) !== -1);
                                for (const t of (targets.length > 0 ? targets : [it])) DesktopIcons.openItem(t);
                            } else if (modelData.id === "folder") {
                                DesktopIcons.openDesktopFolder();
                            } else if (modelData.id === "refresh") {
                                DesktopIcons.refresh();
                            } else if (modelData.id === "toggleIcons") {
                                ShellState.desktopIconsVisible = !ShellState.desktopIconsVisible;
                            } else if (modelData.id === "toggleGrid") {
                                ShellState.desktopIconsSnapGrid = !ShellState.desktopIconsSnapGrid;
                            } else if (modelData.id === "editWidgets") {
                                if (!ShellState.desktopWidgetsVisible) ShellState.desktopWidgetsVisible = true;
                                ShellState.editingDesktopWidgets = !ShellState.editingDesktopWidgets;
                            } else if (modelData.id === "trash") {
                                const targets = (DesktopIcons.items || []).filter(x => sel.indexOf(x.name) !== -1);
                                for (const t of (targets.length > 0 ? targets : [it])) DesktopIcons.trashItem(t);
                                ctxWin.iconsLayer.selectedNames = [];
                            }
                        }
                    }
                }
            }
        }
    }

}
