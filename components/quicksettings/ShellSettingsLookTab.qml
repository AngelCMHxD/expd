import Quickshell.Widgets
import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: tabRoot
    signal openSubPage(string page)

    Layout.fillWidth: true
    spacing: 12

    // Profile picture path + smooth crossfading circular preview + file picker
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 5

        Text {
            text: "Profile picture"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            ClippingRectangle {
                Layout.preferredWidth: 38
                Layout.preferredHeight: 38
                radius: 19
                color: Theme.primaryContainer

                Text {
                    anchors.centerIn: parent
                    text: "󰀄"
                    color: Theme.fgPrimaryContainer
                    font.family: Theme.fontMono
                    font.pixelSize: 18
                    opacity: avatarPrevImg.status === Image.Ready ? 0.0 : 1.0
                    Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
                }

                Image {
                    id: avatarPrevImg
                    anchors.fill: parent
                    source: ShellState.resolvedUserAvatarPath ? ("file://" + ShellState.resolvedUserAvatarPath) : ""
                    fillMode: Image.PreserveAspectCrop
                    opacity: status === Image.Ready ? 1.0 : 0.0
                    Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
                    smooth: true
                    mipmap: true
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 38
                radius: 19
                color: Theme.surfaceContainerHigh
                border.width: avatarInput.activeFocus ? 1.5 : 1
                border.color: avatarInput.activeFocus ? Theme.primary : Theme.glassBorder

                TextInput {
                    id: avatarInput
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    clip: true
                    text: ShellState.userAvatarPath
                    onEditingFinished: {
                        const v = text.trim();
                        ShellState.userAvatarPath = v.length > 0 ? v : "~/.face";
                    }
                    Keys.onReturnPressed: {
                        focus = false;
                        editingFinished();
                    }
                }
            }

            Rectangle {
                Layout.preferredWidth: 36
                Layout.preferredHeight: 36
                radius: 18
                opacity: ShellState.hasZenity ? 1.0 : 0.48
                color: (ShellState.hasZenity && pickAvM.containsMouse) ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                scale: (ShellState.hasZenity && pickAvM.pressed) ? 0.9 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text { anchors.centerIn: parent; text: "󰉋"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                MouseArea {
                    id: pickAvM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: ShellState.hasZenity ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: ShellState.pickAvatarFile()
                }
            }
        }
    }

    // Wallpaper settings sub-menu button
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 42
        radius: 21
        color: wpSetBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            spacing: 10

            Text { text: "󰸉"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 16 }
            Text {
                Layout.fillWidth: true
                text: "Wallpaper"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Text {
                text: Wallpaper.autoRotate ? "Auto" : (Wallpaper.useAwww ? "awww" : "Static")
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
            Text { text: "󰅂"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
        }

        MouseArea {
            id: wpSetBtnM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: tabRoot.openSubPage("wallpaper_settings")
        }
    }

    // Taskbar tooltips mode (None / Name / Window)
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 44
        radius: 21
        color: Theme.surfaceContainerHigh
        z: 30

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 10
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: "Taskbar tooltips"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }

            A17Dropdown {
                currentValue: ShellState.dockTooltipMode
                options: [
                    { val: "none", label: "None" },
                    { val: "name", label: "Name" },
                    { val: "window", label: "Window" }
                ]
                onPicked: v => ShellState.dockTooltipMode = v
            }
        }
    }

    // App templates sub-menu button
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 42
        radius: 21
        color: tplBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            spacing: 10

            Text { text: "󰏘"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 16 }
            Text {
                Layout.fillWidth: true
                text: "App templates"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Text {
                text: ShellState.availableTemplates.length > 0 ? String(ShellState.availableTemplates.length) : ""
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
            Text { text: "󰅂"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
        }

        MouseArea {
            id: tplBtnM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: tabRoot.openSubPage("templates")
        }
    }

    // Light mode toggle (bottom of Look tab)
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 18
        color: Theme.surfaceContainerHigh

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            spacing: 10

            Text {
                Layout.fillWidth: true
                text: "Light mode"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }

            Rectangle {
                width: 44; height: 26; radius: 13
                color: !ShellState.darkMode ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    width: 20; height: 20; radius: 10
                    anchors.verticalCenter: parent.verticalCenter
                    x: !ShellState.darkMode ? parent.width - width - 3 : 3
                    color: !ShellState.darkMode ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: ShellState.darkMode = !ShellState.darkMode
        }
    }

    // Customize bar & Control Center button
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: custBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 10

            Text { text: "󰕮"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 16 }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Text {
                    text: "Customize bar & controls"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Text {
                    text: ShellState.qsTiles.length + " tiles · " + ShellState.topBarItems.length + " bar items"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
            }
            Text { text: "󰅂"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 16 }
        }

        MouseArea {
            id: custBtnM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: tabRoot.openSubPage("customize")
        }
    }
}
