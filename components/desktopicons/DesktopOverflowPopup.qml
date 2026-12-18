import QtQuick
import Quickshell
import Quickshell.Wayland
import "../../theme"
import "../../services"

PanelWindow {
    id: ovWin
    required property var iconsLayer
    required property var win
    required property var desktopIconModel
    screen: ovWin.iconsLayer.modelData
    visible: ovWin.iconsLayer.overflowWindowVisible

    anchors { top: true; bottom: true; left: true; right: true }
    exclusiveZone: 0
    color: "transparent"

    WlrLayershell.namespace: "expressive-shade"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: ovWin.iconsLayer.overflowOpen ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

    property var draggingItem: null
    property real dragGhostX: 0
    property real dragGhostY: 0

    MouseArea {
        anchors.fill: parent
        onClicked: ovWin.iconsLayer.closeOverflowMenu()
    }

    Rectangle {
        id: ovCard
        readonly property real targetX: Math.max(12, Math.min(ovWin.width - width - 12, ovWin.win.overflowX - width + ovWin.iconsLayer.cellW))
        readonly property real targetY: Math.max(42, Math.min(ovWin.height - height - 12, ovWin.win.overflowY - height - 8))
        x: targetX
        y: targetY
        width: 248
        height: Math.min(340, ovCol.implicitHeight + 16)
        radius: 18
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.glassBorder
        clip: true

        transformOrigin: Item.BottomRight
        state: ovWin.iconsLayer.overflowOpen ? "open" : "closed"
        opacity: 0.0
        scale: 0.88
        transform: Translate { id: ovTranslate; y: 8 }

        states: [
            State {
                name: "open"
                PropertyChanges { target: ovCard; opacity: ovWin.draggingItem ? 0.25 : 1.0; scale: 1.0 }
                PropertyChanges { target: ovTranslate; y: 0 }
            },
            State {
                name: "closed"
                PropertyChanges { target: ovCard; opacity: 0.0; scale: 0.88 }
                PropertyChanges { target: ovTranslate; y: 8 }
            }
        ]

        transitions: [
            Transition {
                from: "closed"; to: "open"
                ParallelAnimation {
                    NumberAnimation { target: ovCard; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                    SpringAnimation { target: ovCard; property: "scale"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                    SpringAnimation { target: ovTranslate; property: "y"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                }
            },
            Transition {
                from: "open"; to: "closed"
                ParallelAnimation {
                    NumberAnimation { target: ovCard; property: "opacity"; duration: 100; easing.type: Easing.OutQuad }
                    NumberAnimation { target: ovCard; property: "scale"; duration: 110; easing.type: Easing.InCubic }
                    NumberAnimation { target: ovTranslate; property: "y"; duration: 110; easing.type: Easing.InCubic }
                }
            }
        ]

        focus: ovWin.iconsLayer.overflowOpen
        Keys.onEscapePressed: ovWin.iconsLayer.closeOverflowMenu()

        MouseArea { anchors.fill: parent }

        Column {
            id: ovCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 8
            spacing: 6

            Row {
                width: parent.width
                spacing: 6
                Text {
                    width: parent.width - openDirBtn.width - 6
                    anchors.verticalCenter: parent.verticalCenter
                    text: ovWin.win.overflowCount + " hidden on desktop"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                Rectangle {
                    id: openDirBtn
                    height: 22; width: openDirTxt.implicitWidth + 12; radius: 11
                    color: odM.containsMouse ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text { id: openDirTxt; anchors.centerIn: parent; text: "Folder"; color: odM.containsMouse ? Theme.fgPrimary : Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium }
                    MouseArea { id: odM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { ovWin.iconsLayer.closeOverflowMenu(); DesktopIcons.openDesktopFolder(); } }
                }
            }

            ListView {
                id: ovListView
                width: parent.width
                height: Math.min(280, contentHeight)
                clip: true
                spacing: 3
                model: ovWin.iconsLayer.overflowItems
                interactive: false
                boundsBehavior: Flickable.StopAtBounds

                WheelHandler {
                    onWheel: event => {
                        const maxY = Math.max(0, ovListView.contentHeight - ovListView.height);
                        ovListView.contentY = Math.max(0, Math.min(maxY, ovListView.contentY - event.angleDelta.y * 0.6));
                    }
                }

                delegate: Rectangle {
                    id: ovRow
                    required property var modelData
                    width: ListView.view.width
                    height: 36
                    radius: 10
                    color: ovRowM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 8; anchors.rightMargin: 8; spacing: 8

                        Image {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 22; height: 22
                            source: modelData.iconSource || ""
                            fillMode: modelData.isThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                            smooth: true
                        }

                        Text {
                            width: parent.width - 36
                            anchors.verticalCenter: parent.verticalCenter
                            elide: Text.ElideRight
                            text: modelData.label
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.Medium
                        }
                    }

                    MouseArea {
                        id: ovRowM
                        anchors.fill: parent
                        hoverEnabled: true
                        preventStealing: true
                        cursorShape: ovWin.draggingItem === modelData ? Qt.ClosedHandCursor : Qt.PointingHandCursor
                        property real pressX: 0
                        property real pressY: 0
                        property bool moved: false

                        onPressed: mouse => {
                            const pt = mapToItem(ovWin.contentItem, mouse.x, mouse.y);
                            pressX = pt.x; pressY = pt.y;
                            moved = false;
                        }
                        onPositionChanged: mouse => {
                            if (!pressed) return;
                            const pt = mapToItem(ovWin.contentItem, mouse.x, mouse.y);
                            if (!moved && Math.hypot(pt.x - pressX, pt.y - pressY) < 6) return;
                            moved = true;
                            ovWin.draggingItem = modelData;
                            ovWin.dragGhostX = pt.x - ovWin.iconsLayer.cellW / 2;
                            ovWin.dragGhostY = pt.y - ovWin.iconsLayer.cellH / 2;
                        }
                        onReleased: mouse => {
                            if (moved && ovWin.draggingItem) {
                                const pt = mapToItem(ovWin.contentItem, mouse.x, mouse.y);
                                const dropX = pt.x - ovWin.iconsLayer.cellW / 2;
                                const dropY = pt.y - ovWin.iconsLayer.cellH / 2;
                                const item = ovWin.draggingItem;
                                ovWin.draggingItem = null;
                                ovWin.iconsLayer.closeOverflowMenu();

                                // Place into target slot (if slot is occupied, displace that icon into overflow)
                                const maxX = Math.max(ovWin.iconsLayer.gridOriginX, ovWin.win.width - ovWin.iconsLayer.cellW - 8);
                                const maxY = Math.max(ovWin.iconsLayer.gridOriginY, ovWin.win.height - ovWin.iconsLayer.cellH - 8);
                                let nx = Math.max(8, Math.min(maxX, Math.round(dropX)));
                                let ny = Math.max(4, Math.min(maxY, Math.round(dropY)));
                                if (ShellState.desktopIconsSnapGrid) {
                                    const c = Math.max(0, Math.round((nx - ovWin.iconsLayer.gridOriginX) / ovWin.iconsLayer.gridStepX));
                                    const r = Math.max(0, Math.round((ny - ovWin.iconsLayer.gridOriginY) / ovWin.iconsLayer.gridStepY));
                                    nx = Math.min(maxX, ovWin.iconsLayer.gridOriginX + c * ovWin.iconsLayer.gridStepX);
                                    ny = Math.min(maxY, ovWin.iconsLayer.gridOriginY + r * ovWin.iconsLayer.gridStepY);
                                    for (let i = 0; i < ovWin.desktopIconModel.count; i++) {
                                        const row = ovWin.desktopIconModel.get(i);
                                        if (Math.abs(row.ix - nx) < ovWin.iconsLayer.gridStepX * 0.5 && Math.abs(row.iy - ny) < ovWin.iconsLayer.gridStepY * 0.5) {
                                            ShellState.removeDesktopIconPos(row.name);
                                            if (ovWin.iconsLayer.displacedNames.indexOf(row.name) === -1) {
                                                ovWin.iconsLayer.displacedNames = [...ovWin.iconsLayer.displacedNames, row.name];
                                            }
                                            break;
                                        }
                                    }
                                }
                                ovWin.iconsLayer.displacedNames = ovWin.iconsLayer.displacedNames.filter(n => n !== item.name);
                                ShellState.setDesktopIconPos(item.name, nx, ny);
                                ovWin.iconsLayer.selectedNames = [item.name];
                                return;
                            }
                            ovWin.draggingItem = null;
                        }
                        onDoubleClicked: {
                            ovWin.iconsLayer.closeOverflowMenu();
                            DesktopIcons.openItem(modelData);
                        }
                    }
                }
            }
        }
    }

    // Wiggly drag ghost when dragging an item out of the overflow list onto the desktop
    Rectangle {
        visible: ovWin.draggingItem !== null
        x: ovWin.dragGhostX
        y: ovWin.dragGhostY
        width: ovWin.iconsLayer.cellW
        height: ovWin.iconsLayer.cellH
        radius: Theme.radiusMedium
        color: Theme.alpha(Theme.primaryContainer, 0.72)
        border.width: 1
        border.color: Theme.primary

        Behavior on x { SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
        Behavior on y { SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }

        Column {
            anchors.fill: parent
            anchors.margins: 6
            spacing: 5
            Image {
                anchors.horizontalCenter: parent.horizontalCenter
                width: ovWin.iconsLayer.imgSize; height: ovWin.iconsLayer.imgSize
                source: ovWin.draggingItem ? (ovWin.draggingItem.iconSource || "") : ""
                fillMode: (ovWin.draggingItem && ovWin.draggingItem.isThumb) ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                smooth: true
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                text: ovWin.draggingItem ? ovWin.draggingItem.label : ""
                color: "#FFFFFF"
                font.family: Theme.fontSans
                font.pixelSize: ovWin.iconsLayer.labelSize
                font.weight: Font.Medium
            }
        }
    }

}
