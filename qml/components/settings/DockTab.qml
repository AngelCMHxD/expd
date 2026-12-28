import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property string dockMode: String(cfg.dockMode || "popup")
    readonly property string dockTooltips: String(cfg.dockTooltips || "name")
    readonly property bool dockAllMonitors: Boolean(cfg.dockAllMonitors)
    readonly property string launcherMonitor: String(cfg.launcherMonitor || "primary")
    readonly property var pinnedApps: cfg.pinnedApps || []

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        signal toggled()

        Layout.preferredWidth: 46
        Layout.preferredHeight: 26
        radius: 13
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Rectangle {
            width: 20
            height: 20
            radius: 10
            y: 3
            x: tp.checked ? 23 : 3
            color: tp.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                const next = !tp.checked;
                tp.toggled();
                Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
            }
        }
    }

    component SettingCard: Rectangle {
        default property alias body: col.data
        Layout.fillWidth: true
        radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1
        border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        clip: true
        Behavior on implicitHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14
            spacing: 12
        }
    }

    ColumnLayout {
        spacing: 2
        Text {
            text: "Dock"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Taskbar visibility mode, tooltips, and pinned applications"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    SettingCard {
        Text {
            text: "Dock mode"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: [
                    { id: "popup", label: "Pop-up", desc: "Reveal on bottom hover" },
                    { id: "always", label: "Always visible", desc: "Reserve screen space" },
                    { id: "off", label: "Hidden", desc: "Disable taskbar" }
                ]

                delegate: Rectangle {
                    id: modeCard
                    required property var modelData
                    readonly property bool sel: root.dockMode === modelData.id
                    Layout.fillWidth: true
                    Layout.preferredHeight: 62
                    radius: sel ? 18 : 12
                    color: sel
                        ? Theme.primaryContainer
                        : (modeM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    border.width: sel ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.45)

                    Behavior on radius { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    ColumnLayout {
                        anchors.centerIn: parent
                        spacing: 2
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: modeCard.modelData.label
                            color: modeCard.sel ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: modeCard.modelData.desc
                            color: modeCard.sel ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }
                    }

                    MouseArea {
                        id: modeM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            Core.playSound("settingsButton", 0);
                            Core.dispatch("dock.setMode", { mode: modeCard.modelData.id });
                        }
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "Taskbar tooltips"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [{ id: "none", label: "None" }, { id: "name", label: "Name" }, { id: "window", label: "Window" }]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.dockTooltips === modelData.id
                    Layout.preferredHeight: 28; Layout.preferredWidth: ttTxt.implicitWidth + 18; radius: 14
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { id: ttTxt; anchors.centerIn: parent; text: modelData.label; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Core.playSound("settingsButton", 0);
                            Core.dispatch("config.set", { dockTooltips: modelData.id });
                        }
                    }
                }
            }
        }
    }

    SettingCard {
        Text {
            text: "Multi-monitor"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Show dock on all monitors"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Spawn the taskbar on secondary displays as well as the primary screen"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.dockAllMonitors
                onToggled: Core.dispatch("config.set", { dockAllMonitors: !root.dockAllMonitors })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Launcher monitor"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Text {
                    text: "Open launcher on the primary screen or follow your active monitor"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [{ id: "primary", label: "Primary" }, { id: "active", label: "Active monitor" }]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.launcherMonitor === modelData.id
                    Layout.preferredHeight: 28; Layout.preferredWidth: lmTxt.implicitWidth + 18; radius: 14
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { id: lmTxt; anchors.centerIn: parent; text: modelData.label; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Core.playSound("settingsButton", 0);
                            Core.dispatch("config.set", { launcherMonitor: modelData.id });
                        }
                    }
                }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            Text {
                Layout.fillWidth: true
                text: "Pinned apps"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Text {
                text: root.pinnedApps.length + " pinned"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: root.pinnedApps

                delegate: Rectangle {
                    id: pinRow
                    required property string modelData
                    Layout.fillWidth: true
                    Layout.preferredHeight: 42
                    radius: 12
                    color: Theme.surfaceContainerHigh

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 10

                        AppIcon {
                            width: 24
                            height: 24
                            appId: pinRow.modelData
                            fallbackName: pinRow.modelData
                        }

                        Text {
                            Layout.fillWidth: true
                            text: pinRow.modelData
                            elide: Text.ElideRight
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                        }

                        Rectangle {
                            Layout.preferredWidth: 26
                            Layout.preferredHeight: 26
                            radius: 13
                            color: rmM.containsMouse ? Theme.alpha(Theme.error, 0.18) : "transparent"

                            VectorIcon {
                                anchors.centerIn: parent
                                name: "close"
                                iconSize: 11
                                color: rmM.containsMouse ? Theme.error : Theme.fgSurfaceVariant
                            }

                            MouseArea {
                                id: rmM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: Core.playSound("hover", 0)
                                onClicked: {
                                    Core.playSound("settingsButton", 0);
                                    Core.dispatch("dock.unpinApp", { appId: pinRow.modelData });
                                }
                            }
                        }
                    }
                }
            }

            Text {
                visible: root.pinnedApps.length === 0
                text: "No pinned apps yet. Right-click any app in the launcher or dock to pin it."
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }
    }
}
