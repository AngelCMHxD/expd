import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Item {
    id: toolbarOverlay
    required property var editor
    required property var widgetsRepeater
    anchors.fill: parent
    z: 60

    // Top Floating Desktop Widgets Toolbar
    Rectangle {
        id: toolbar
        z: 60
        anchors.top: parent.top
        anchors.topMargin: 12
        anchors.horizontalCenter: parent.horizontalCenter
        height: 44
        width: Math.min(parent.width - 24, toolRow.implicitWidth + 16)
        radius: 16
        color: Theme.alpha(Theme.surfaceContainer, 0.94)
        border.width: 1
        border.color: Theme.glassBorder

        MouseArea { anchors.fill: parent }

        RowLayout {
            id: toolRow
            anchors.fill: parent
            anchors.leftMargin: 10
            anchors.rightMargin: 8
            spacing: 6

            // Title
            Text { text: "󰍜"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 14 }
            Text {
                text: "Desktop Widgets"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }

            // Widget type dropdown trigger
            Rectangle {
                id: typeBtn
                Layout.preferredHeight: 30
                Layout.preferredWidth: 148
                radius: 10
                color: Theme.surfaceContainerHigh
                border.width: 1
                border.color: toolbarOverlay.editor.typeMenuOpen ? Theme.primary : Theme.glassBorder

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 8
                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: ShellState.allDesktopWidgetTypes[toolbarOverlay.editor.addTypeIdx].label
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                    Text { text: "󰅀"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 12 }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        toolbarOverlay.editor.gridMenuOpen = false;
                        toolbarOverlay.editor.typeMenuOpen = !toolbarOverlay.editor.typeMenuOpen;
                    }
                }
            }

            // Add (+) button
            Rectangle {
                Layout.preferredWidth: 30
                Layout.preferredHeight: 30
                radius: 10
                color: Theme.primary
                Text { anchors.centerIn: parent; text: "󰐕"; color: Theme.fgPrimary; font.family: Theme.fontMono; font.pixelSize: 16 }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const t = ShellState.allDesktopWidgetTypes[toolbarOverlay.editor.addTypeIdx].type;
                        ShellState.addDesktopWidget(t);
                        if (ShellState.desktopWidgets.length > 0) {
                            const uid = ShellState.desktopWidgets[ShellState.desktopWidgets.length - 1].uid;
                            toolbarOverlay.editor.justAddedUid = uid;
                            toolbarOverlay.editor.selectedUid = uid;
                        }
                    }
                }
            }

            // Separator
            Rectangle { width: 1; height: 20; color: Theme.glassBorder }

            // Duplicate selected
            Rectangle {
                Layout.preferredWidth: 30; Layout.preferredHeight: 30; radius: 10
                opacity: toolbarOverlay.editor.selectedWidget ? 1.0 : 0.4
                color: dupM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text { anchors.centerIn: parent; text: "󰆏"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                MouseArea {
                    id: dupM; anchors.fill: parent; hoverEnabled: true; enabled: toolbarOverlay.editor.selectedWidget !== null
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const src = toolbarOverlay.editor.selectedWidget;
                        ShellState.addDesktopWidget(src.type);
                        const uid = ShellState.desktopWidgets[ShellState.desktopWidgets.length - 1].uid;
                        const sz = toolbarOverlay.editor.widgetSize(src.type);
                        const nx = Math.min(Math.max(0, toolbarOverlay.editor.width - sz.w), toolbarOverlay.editor.snapVal(Number(src.x || 24) + 24));
                        const ny = Math.min(Math.max(0, toolbarOverlay.editor.height - sz.h), toolbarOverlay.editor.snapVal(Number(src.y || 52) + 24));
                        ShellState.moveDesktopWidget(uid, nx, ny);
                        toolbarOverlay.editor.justAddedUid = uid;
                        toolbarOverlay.editor.selectedUid = uid;
                    }
                }
            }

            // Bring forward (layer up)
            Rectangle {
                Layout.preferredWidth: 30; Layout.preferredHeight: 30; radius: 10
                opacity: (toolbarOverlay.editor.selectedIdx >= 0 && toolbarOverlay.editor.selectedIdx < ShellState.desktopWidgets.length - 1) ? 1.0 : 0.4
                color: upM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text { anchors.centerIn: parent; text: "󰜷"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                MouseArea {
                    id: upM; anchors.fill: parent; hoverEnabled: true
                    enabled: toolbarOverlay.editor.selectedIdx >= 0 && toolbarOverlay.editor.selectedIdx < ShellState.desktopWidgets.length - 1
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ShellState.reorderDesktopWidget(toolbarOverlay.editor.selectedIdx, toolbarOverlay.editor.selectedIdx + 1)
                }
            }

            // Send backward (layer down)
            Rectangle {
                Layout.preferredWidth: 30; Layout.preferredHeight: 30; radius: 10
                opacity: toolbarOverlay.editor.selectedIdx > 0 ? 1.0 : 0.4
                color: dnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text { anchors.centerIn: parent; text: "󰜮"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                MouseArea {
                    id: dnM; anchors.fill: parent; hoverEnabled: true
                    enabled: toolbarOverlay.editor.selectedIdx > 0
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ShellState.reorderDesktopWidget(toolbarOverlay.editor.selectedIdx, toolbarOverlay.editor.selectedIdx - 1)
                }
            }

            // Center horizontally
            Rectangle {
                Layout.preferredWidth: 30; Layout.preferredHeight: 30; radius: 10
                opacity: toolbarOverlay.editor.selectedWidget ? 1.0 : 0.4
                color: chM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text { anchors.centerIn: parent; text: "󰘟"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                MouseArea {
                    id: chM; anchors.fill: parent; hoverEnabled: true; enabled: toolbarOverlay.editor.selectedWidget !== null
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const sz = toolbarOverlay.editor.widgetSize(toolbarOverlay.editor.selectedWidget.type);
                        const cx = toolbarOverlay.editor.snapVal((toolbarOverlay.editor.width - sz.w) / 2);
                        ShellState.moveDesktopWidget(toolbarOverlay.editor.selectedUid, cx, toolbarOverlay.editor.selectedWidget.y);
                    }
                }
            }

            // Center vertically
            Rectangle {
                Layout.preferredWidth: 30; Layout.preferredHeight: 30; radius: 10
                opacity: toolbarOverlay.editor.selectedWidget ? 1.0 : 0.4
                color: cvM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text { anchors.centerIn: parent; text: "󰘠"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                MouseArea {
                    id: cvM; anchors.fill: parent; hoverEnabled: true; enabled: toolbarOverlay.editor.selectedWidget !== null
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const sz = toolbarOverlay.editor.widgetSize(toolbarOverlay.editor.selectedWidget.type);
                        const cy = toolbarOverlay.editor.snapVal((toolbarOverlay.editor.height - sz.h) / 2);
                        ShellState.moveDesktopWidget(toolbarOverlay.editor.selectedUid, toolbarOverlay.editor.selectedWidget.x, cy);
                    }
                }
            }

            // Delete selected (Shift+click deletes all)
            Rectangle {
                Layout.preferredWidth: 30; Layout.preferredHeight: 30; radius: 10
                opacity: ShellState.desktopWidgets.length > 0 ? (toolbarOverlay.editor.selectedWidget ? 1.0 : 0.7) : 0.4
                color: delSelM.containsMouse ? Theme.error : Theme.alpha(Theme.error, 0.25)
                Text { anchors.centerIn: parent; text: "󰆴"; color: delSelM.containsMouse ? Theme.fgError : Theme.error; font.family: Theme.fontMono; font.pixelSize: 14 }
                MouseArea {
                    id: delSelM; anchors.fill: parent; hoverEnabled: true; enabled: ShellState.desktopWidgets.length > 0
                    cursorShape: Qt.PointingHandCursor
                    onClicked: mouse => {
                        if (mouse.modifiers & Qt.ShiftModifier) {
                            for (let i = 0; i < toolbarOverlay.widgetsRepeater.count; i++) {
                                const it = toolbarOverlay.widgetsRepeater.itemAt(i);
                                if (it && it.animateOutAndRemove) it.animateOutAndRemove();
                            }
                            toolbarOverlay.editor.selectedUid = "";
                            return;
                        }
                        if (!toolbarOverlay.editor.selectedWidget) return;
                        if (toolbarOverlay.editor.selectedIdx >= 0) {
                            const it = toolbarOverlay.widgetsRepeater.itemAt(toolbarOverlay.editor.selectedIdx);
                            if (it && it.animateOutAndRemove) {
                                it.animateOutAndRemove();
                                return;
                            }
                        }
                        const uid = toolbarOverlay.editor.selectedUid;
                        ShellState.removeDesktopWidget(uid);
                        toolbarOverlay.editor.selectedUid = ShellState.desktopWidgets.length > 0 ? ShellState.desktopWidgets[0].uid : "";
                    }
                }
            }

            // Separator
            Rectangle { width: 1; height: 20; color: Theme.glassBorder }

            // Grid toggle
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: gridLbl.implicitWidth + 18
                radius: 10
                color: toolbarOverlay.editor.showGrid ? Theme.primary : Theme.surfaceContainerHigh
                Text {
                    id: gridLbl
                    anchors.centerIn: parent
                    text: "Grid"
                    color: toolbarOverlay.editor.showGrid ? Theme.fgPrimary : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: toolbarOverlay.editor.showGrid = !toolbarOverlay.editor.showGrid
                }
            }

            // Grid size dropdown trigger
            Rectangle {
                id: gridSzBtn
                Layout.preferredHeight: 30
                Layout.preferredWidth: 54
                radius: 10
                color: Theme.surfaceContainerHigh
                border.width: 1
                border.color: toolbarOverlay.editor.gridMenuOpen ? Theme.primary : Theme.glassBorder

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 9
                    anchors.rightMargin: 6
                    Text { Layout.fillWidth: true; text: toolbarOverlay.editor.gridSize; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11 }
                    Text { text: "󰅀"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 12 }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        toolbarOverlay.editor.typeMenuOpen = false;
                        toolbarOverlay.editor.gridMenuOpen = !toolbarOverlay.editor.gridMenuOpen;
                    }
                }
            }

            // Done button
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: doneTxt.implicitWidth + 20
                radius: 10
                color: Theme.primary
                Text {
                    id: doneTxt
                    anchors.centerIn: parent
                    text: "Done"
                    color: Theme.fgPrimary
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ShellState.editingDesktopWidgets = false
                }
            }
        }
    }

    // Widget Type Dropdown Menu
    Rectangle {
        z: 70
        opacity: toolbarOverlay.editor.typeMenuOpen ? 1.0 : 0.0
        visible: opacity > 0.01
        scale: toolbarOverlay.editor.typeMenuOpen ? 1.0 : 0.92
        transformOrigin: Item.TopLeft
        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
        anchors.top: toolbar.bottom
        anchors.topMargin: 6
        x: toolbar.x + typeBtn.x
        width: 168
        height: typeMenuCol.implicitHeight + 10
        radius: 12
        color: Theme.alpha(Theme.surfaceContainerHigh, 0.96)
        border.width: 1
        border.color: Theme.glassBorder

        Column {
            id: typeMenuCol
            anchors.fill: parent
            anchors.margins: 5
            spacing: 3

            Repeater {
                model: ShellState.allDesktopWidgetTypes
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    width: typeMenuCol.width
                    height: 30
                    radius: 8
                    color: index === toolbarOverlay.editor.addTypeIdx ? Theme.primaryContainer : (tmM.containsMouse ? Theme.surfaceContainerHighest : "transparent")
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 8; anchors.rightMargin: 8; spacing: 8
                        Text { text: modelData.icon; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 13 }
                        Text { Layout.fillWidth: true; text: modelData.label; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11 }
                    }
                    MouseArea {
                        id: tmM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                        onClicked: { toolbarOverlay.editor.addTypeIdx = index; toolbarOverlay.editor.typeMenuOpen = false; }
                    }
                }
            }
        }
    }

    // Grid Size Dropdown Menu
    Rectangle {
        z: 70
        opacity: toolbarOverlay.editor.gridMenuOpen ? 1.0 : 0.0
        visible: opacity > 0.01
        scale: toolbarOverlay.editor.gridMenuOpen ? 1.0 : 0.92
        transformOrigin: Item.TopLeft
        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
        anchors.top: toolbar.bottom
        anchors.topMargin: 6
        x: toolbar.x + gridSzBtn.x
        width: 64
        height: gridMenuCol.implicitHeight + 10
        radius: 12
        color: Theme.alpha(Theme.surfaceContainerHigh, 0.96)
        border.width: 1
        border.color: Theme.glassBorder

        Column {
            id: gridMenuCol
            anchors.fill: parent
            anchors.margins: 5
            spacing: 3

            Repeater {
                model: [8, 16, 24, 32]
                delegate: Rectangle {
                    required property int modelData
                    width: gridMenuCol.width
                    height: 28
                    radius: 8
                    color: modelData === toolbarOverlay.editor.gridSize ? Theme.primaryContainer : (gmM.containsMouse ? Theme.surfaceContainerHighest : "transparent")
                    Text { anchors.centerIn: parent; text: modelData; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11 }
                    MouseArea {
                        id: gmM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                        onClicked: { toolbarOverlay.editor.gridSize = modelData; toolbarOverlay.editor.gridMenuOpen = false; }
                    }
                }
            }
        }
    }
}
