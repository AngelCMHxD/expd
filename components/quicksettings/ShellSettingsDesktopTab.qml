import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: tabRoot
    Layout.fillWidth: true
    spacing: 12

    // Desktop tab: Widgets & Icons toggles + Edit button
    Column {
        Layout.fillWidth: true
        spacing: 3

        // Desktop widgets
        Rectangle {
            width: parent.width
            height: 46
            topLeftRadius: 18; topRightRadius: 18
            bottomLeftRadius: 6; bottomRightRadius: 6
            color: Theme.surfaceContainerHigh

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                Text {
                    Layout.fillWidth: true
                    text: "Desktop widgets"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.desktopWidgetsVisible ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.desktopWidgetsVisible ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.desktopWidgetsVisible ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.desktopWidgetsVisible = !ShellState.desktopWidgetsVisible
            }
        }

        // Desktop icons
        Rectangle {
            width: parent.width
            height: 46
            topLeftRadius: 6; topRightRadius: 6
            bottomLeftRadius: ShellState.desktopIconsVisible ? 6 : 18
            bottomRightRadius: ShellState.desktopIconsVisible ? 6 : 18
            color: Theme.surfaceContainerHigh

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                Text {
                    Layout.fillWidth: true
                    text: "Desktop icons"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.desktopIconsVisible ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.desktopIconsVisible ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.desktopIconsVisible ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.desktopIconsVisible = !ShellState.desktopIconsVisible
            }
        }

        // Snap desktop icons to grid
        Rectangle {
            visible: ShellState.desktopIconsVisible
            width: parent.width
            height: 46
            radius: 6
            color: Theme.surfaceContainerHigh

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                Text {
                    Layout.fillWidth: true
                    text: "Snap icons to grid"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.desktopIconsSnapGrid ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.desktopIconsSnapGrid ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.desktopIconsSnapGrid ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.desktopIconsSnapGrid = !ShellState.desktopIconsSnapGrid
            }
        }

        // Prevent desktop icons from being placed under desktop widgets
        Rectangle {
            visible: ShellState.desktopIconsVisible
            width: parent.width
            height: 46
            radius: 6
            color: Theme.surfaceContainerHigh

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                Text {
                    Layout.fillWidth: true
                    text: "Avoid desktop widgets"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.desktopIconsAvoidWidgets ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.desktopIconsAvoidWidgets ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.desktopIconsAvoidWidgets ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.desktopIconsAvoidWidgets = !ShellState.desktopIconsAvoidWidgets
            }
        }

        // Desktop icon scale
        Rectangle {
            visible: ShellState.desktopIconsVisible
            width: parent.width
            height: 46
            topLeftRadius: 6; topRightRadius: 6
            bottomLeftRadius: 18; bottomRightRadius: 18
            color: Theme.surfaceContainerHigh

            SettingChipRow {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                label: "Icon size"
                currentValue: ShellState.desktopIconScale
                options: [
                    { val: 0.8,  label: "S" },
                    { val: 1.0,  label: "M" },
                    { val: 1.25, label: "L" },
                    { val: 1.5,  label: "XL" }
                ]
                onPicked: v => ShellState.desktopIconScale = v
            }
        }
    }

    // Edit desktop widgets button
    Rectangle {
        visible: ShellState.desktopWidgetsVisible
        Layout.fillWidth: true
        Layout.preferredHeight: 42
        radius: 21
        color: editDwBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            spacing: 10
            Text { text: "󰖲"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 16 }
            Text {
                Layout.fillWidth: true
                text: ShellState.editingDesktopWidgets ? "Done editing desktop widgets" : "Edit desktop widgets"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Text { text: "󰅂"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
        }

        MouseArea {
            id: editDwBtnM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                ShellState.editingDesktopWidgets = !ShellState.editingDesktopWidgets;
                if (ShellState.editingDesktopWidgets) ShellState.closeOverlay();
            }
        }
    }
}
