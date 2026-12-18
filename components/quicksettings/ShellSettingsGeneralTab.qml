import Quickshell.Services.SystemTray
import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: tabRoot
    Layout.fillWidth: true
    spacing: 12

    // Taskbar mode 3-way M3E segmented control
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 5

        Text {
            text: "Taskbar mode"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            Repeater {
                model: [
                    { id: "always", label: "Fixed" },
                    { id: "popup", label: "Pop-up" },
                    { id: "off", label: "Off" }
                ]

                delegate: Rectangle {
                    required property var modelData
                    readonly property bool selected: ShellState.dockMode === modelData.id
                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    radius: selected ? 17 : 10
                    color: selected ? Theme.primary : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }

                    Text {
                        anchors.centerIn: parent
                        text: modelData.label
                        color: selected ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: selected ? Font.DemiBold : Font.Medium
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellState.dockMode = modelData.id
                    }
                }
            }
        }
    }

    // Shell toggles (24h clock + Desktop widgets + Polkit + Launcher sort)
    Column {
        Layout.fillWidth: true
        spacing: 3

        // 24-hour clock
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
                    text: "24-hour clock"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.use24HourClock ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.use24HourClock ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.use24HourClock ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.use24HourClock = !ShellState.use24HourClock
            }
        }

        // Auto-apply updates
        Rectangle {
            width: parent.width
            height: 46
            topLeftRadius: 6; topRightRadius: 6
            bottomLeftRadius: 6; bottomRightRadius: 6
            color: Theme.surfaceContainerHigh

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                Text {
                    Layout.fillWidth: true
                    text: "Auto-apply updates"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.autoApplyUpdates ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.autoApplyUpdates ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.autoApplyUpdates ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.autoApplyUpdates = !ShellState.autoApplyUpdates
            }
        }

        // Hide paused media on lockscreen
        Rectangle {
            width: parent.width
            height: 46
            topLeftRadius: 6; topRightRadius: 6
            bottomLeftRadius: 6; bottomRightRadius: 6
            color: Theme.surfaceContainerHigh

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                Text {
                    Layout.fillWidth: true
                    text: "Hide paused media on lockscreen"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.hidePausedLockMedia ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.hidePausedLockMedia ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.hidePausedLockMedia ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.hidePausedLockMedia = !ShellState.hidePausedLockMedia
            }
        }

        // Polkit authentication agent
        Rectangle {
            width: parent.width
            height: 46
            topLeftRadius: 6; topRightRadius: 6
            bottomLeftRadius: 6; bottomRightRadius: 6
            color: Theme.surfaceContainerHigh

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                Text {
                    Layout.fillWidth: true
                    text: "Polkit authentication agent"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.polkitEnabled ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.polkitEnabled ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.polkitEnabled ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.polkitEnabled = !ShellState.polkitEnabled
            }
        }

        Rectangle {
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
                    text: "Sort launcher by most opened"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.launcherSortByUsage ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.launcherSortByUsage ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.launcherSortByUsage ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.launcherSortByUsage = !ShellState.launcherSortByUsage
            }
        }

        Rectangle {
            width: parent.width
            height: 46
            topLeftRadius: 6; topRightRadius: 6
            bottomLeftRadius: 18; bottomRightRadius: 18
            color: Theme.surfaceContainerHigh

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                Text {
                    Layout.fillWidth: true
                    text: "Media pill visualizer"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.mediaVisualizer ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.mediaVisualizer ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.mediaVisualizer ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.mediaVisualizer = !ShellState.mediaVisualizer
            }
        }
    }

    // Toggle "Hide from bar" option in tray context menu
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 12
            Text {
                Layout.fillWidth: true
                text: "Show 'Hide from bar' in tray menu"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 24
                radius: 12
                color: ShellState.showHideFromBarOption ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: ShellState.showHideFromBarOption ? (parent.width - width - 3) : 3
                    width: 18; height: 18; radius: 9
                    color: ShellState.showHideFromBarOption ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: ShellState.showHideFromBarOption = !ShellState.showHideFromBarOption
        }
    }

    // Hidden tray apps management (only shown when tray apps are running or hidden)
    ColumnLayout {
        visible: (SystemTray.items.values.length > 0 || ShellState.hiddenTrayIds.length > 0)
        Layout.fillWidth: true
        spacing: 4

        Text {
            text: "Background tray icons"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        Flow {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: SystemTray.items

                delegate: Rectangle {
                    required property var modelData
                    readonly property string tid: String(modelData.id || modelData.title || "")
                    readonly property bool shown: !ShellState.isTrayHidden(tid)

                    height: 28
                    width: trayChipRow.implicitWidth + 16
                    radius: 14
                    color: shown ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    opacity: shown ? 1.0 : 0.65
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Row {
                        id: trayChipRow
                        anchors.centerIn: parent
                        spacing: 6
                        Image {
                            width: 14; height: 14
                            anchors.verticalCenter: parent.verticalCenter
                            source: modelData.icon || ""
                            smooth: true
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: String(modelData.title || modelData.id || "App").replace(/_status_icon_\d+$/i, "").replace(/_/g, " ").trim() || "App"
                            color: shown ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: shown ? Font.DemiBold : Font.Normal
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellState.toggleHideTray(tid)
                    }
                }
            }
        }
    }
}
