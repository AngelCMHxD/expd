import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    signal openTab(string tabId)

    readonly property var cfg: Core.config || ({})
    readonly property string sidebarMode: String(cfg.disabledSidebarMode || "dim")
    readonly property bool dockEnabled: String(cfg.dockMode || "popup") !== "off"
    readonly property bool nlEnabled: (Core.nightLight && Core.nightLight.enabled !== undefined)
        ? Boolean(Core.nightLight.enabled)
        : Boolean(cfg.nightLightEnabled)

    readonly property var mainModules: [
        {
            id: "topBar",
            tabId: "bar",
            icon: "topBar",
            label: "Top Bar",
            desc: "Status bar window, clock, workspaces, tray, and quick shade triggers",
            enabled: cfg.featureTopBar !== false
        },
        {
            id: "dock",
            tabId: "dock",
            icon: "dock",
            label: "Dock",
            desc: "Taskbar dock window (restores your last mode when re-enabled)",
            enabled: dockEnabled
        },
        {
            id: "wallpapers",
            tabId: "wallpapers",
            icon: "wallpaper",
            label: "Wallpapers",
            desc: "Background layers, video decoder, awww sync, and auto-rotation",
            enabled: cfg.featureWallpapers !== false
        },
        {
            id: "templates",
            tabId: "templates",
            icon: "template",
            label: "Templates",
            desc: "Noctalia-compatible app theme generation on wallpaper or dark mode changes",
            enabled: cfg.featureTemplates !== false
        },
        {
            id: "nightLight",
            tabId: "nightLight",
            icon: "moon",
            label: "Night Light",
            desc: "Cyclic color temperature schedule via wlr-gamma-control",
            enabled: nlEnabled
        },
        {
            id: "sounds",
            tabId: "sounds",
            icon: "sounds",
            label: "Sounds",
            desc: "Procedural UI feedback sounds and optional evdev input sounds",
            enabled: Boolean(cfg.soundsEnabled)
        },
        {
            id: "screenshots",
            tabId: "screenshots",
            icon: "screenshot",
            label: "Screenshots",
            desc: "Screenshot overlay, region recording, color picker, and sticky corners",
            enabled: cfg.featureScreenshots !== false
        },
        {
            id: "power",
            tabId: "power",
            icon: "bolt",
            label: "Power",
            desc: "Idle lock/suspend timers, screen locking, and power profile actions",
            enabled: cfg.featurePower !== false
        },
        {
            id: "plugins",
            tabId: "plugins",
            icon: "plugin",
            label: "Plugins",
            desc: "Master switch for plugin runners, hot-reload watcher, and plugin slots",
            enabled: cfg.featurePlugins !== false
        }
    ]

    readonly property var utilityModules: [
        {
            id: "desktopWidgets",
            icon: "apps",
            label: "Desktop Widgets",
            desc: "Interactive cards rendered on the wallpaper layer",
            enabled: Boolean(cfg.desktopWidgetsVisible)
        },
        {
            id: "notifications",
            icon: "bell",
            label: "Notifications",
            desc: "D-Bus notification daemon (org.freedesktop.Notifications) and popups",
            enabled: cfg.featureNotifications !== false
        },
        {
            id: "clipboard",
            icon: "folder",
            label: "Clipboard History",
            desc: "Native Wayland clipboard watcher and history popup",
            enabled: cfg.featureClipboard !== false
        },
        {
            id: "emoji",
            icon: "palette",
            label: "Emoji Picker",
            desc: "Searchable emoji overlay and quick paste action",
            enabled: cfg.featureEmoji !== false
        },
        {
            id: "osd",
            icon: "volume",
            label: "OSD Popups",
            desc: "On-screen indicators for volume, microphone, and brightness changes",
            enabled: cfg.featureOsd !== false
        },
        {
            id: "calendar",
            icon: "settings",
            label: "Google Calendar",
            desc: "GNOME Online Accounts sync, event dots, and agenda details",
            enabled: cfg.featureCalendar !== false
        }
    ]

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

    // Header
    ColumnLayout {
        spacing: 2
        Text {
            text: "Features"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Enable or disable shell modules and control how disabled tabs appear in the sidebar"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    // Sidebar display preference
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Text {
                    text: "Disabled features in sidebar"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }
                Text {
                    text: root.sidebarMode === "hide"
                        ? "Disabled tabs are hidden from the left sidebar. Toggle them back on from this page."
                        : "Disabled tabs stay visible in the left sidebar, slightly dimmed."
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }

            Rectangle {
                Layout.preferredHeight: 32
                Layout.preferredWidth: modeSegRow.implicitWidth + 6
                radius: 16
                color: Theme.surfaceContainerHigh
                border.width: 1
                border.color: Theme.alpha(Theme.outlineVariant, 0.35)

                RowLayout {
                    id: modeSegRow
                    anchors.centerIn: parent
                    spacing: 2

                    Repeater {
                        model: [
                            { id: "dim", label: "Dimmed" },
                            { id: "hide", label: "Hidden" }
                        ]
                        delegate: Rectangle {
                            required property var modelData
                            readonly property bool sel: root.sidebarMode === modelData.id
                            Layout.preferredHeight: 26
                            Layout.preferredWidth: mLbl.implicitWidth + 18
                            radius: 13
                            color: sel ? Theme.primary : "transparent"
                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                            Text {
                                id: mLbl
                                anchors.centerIn: parent
                                text: modelData.label
                                color: sel ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: sel ? Font.DemiBold : Font.Medium
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    Core.playSound("settingsButton", 0);
                                    Core.dispatch("config.set", { disabledSidebarMode: modelData.id });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Main Modules (each has its own sidebar tab)
    SettingCard {
        Text {
            text: "Main modules"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        Repeater {
            model: root.mainModules
            delegate: ColumnLayout {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                spacing: 12

                Rectangle {
                    visible: index > 0
                    Layout.fillWidth: true
                    Layout.preferredHeight: 1
                    color: Theme.alpha(Theme.outlineVariant, 0.28)
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    opacity: modelData.enabled ? 1.0 : 0.65
                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }

                    Rectangle {
                        Layout.preferredWidth: 34
                        Layout.preferredHeight: 34
                        radius: 11
                        color: modelData.enabled ? Theme.primaryContainer : Theme.surfaceContainerHigh
                        VectorIcon {
                            anchors.centerIn: parent
                            name: modelData.icon
                            iconSize: 16
                            color: modelData.enabled ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1
                        Text {
                            text: modelData.label
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 13
                            font.weight: Font.Medium
                        }
                        Text {
                            Layout.fillWidth: true
                            text: modelData.desc
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }

                    Rectangle {
                        visible: modelData.enabled || root.sidebarMode === "dim"
                        Layout.preferredHeight: 26
                        Layout.preferredWidth: openLbl.implicitWidth + 16
                        radius: 13
                        color: openM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                        Text {
                            id: openLbl
                            anchors.centerIn: parent
                            text: "Open →"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            font.weight: Font.Medium
                        }
                        MouseArea {
                            id: openM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Core.playSound("settingsButton", 0);
                                root.openTab(modelData.tabId);
                            }
                        }
                    }

                    TogglePill {
                        checked: Boolean(modelData.enabled)
                        onToggled: Core.dispatch("features.set", { id: modelData.id, enabled: !modelData.enabled })
                    }
                }
            }
        }
    }

    // Utility & integration features (no dedicated tab)
    SettingCard {
        Text {
            text: "Shell utilities & integrations"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        Repeater {
            model: root.utilityModules
            delegate: ColumnLayout {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                spacing: 12

                Rectangle {
                    visible: index > 0
                    Layout.fillWidth: true
                    Layout.preferredHeight: 1
                    color: Theme.alpha(Theme.outlineVariant, 0.28)
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    opacity: modelData.enabled ? 1.0 : 0.65
                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }

                    Rectangle {
                        Layout.preferredWidth: 34
                        Layout.preferredHeight: 34
                        radius: 11
                        color: modelData.enabled ? Theme.primaryContainer : Theme.surfaceContainerHigh
                        VectorIcon {
                            anchors.centerIn: parent
                            name: modelData.icon
                            iconSize: 16
                            color: modelData.enabled ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1
                        Text {
                            text: modelData.label
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 13
                            font.weight: Font.Medium
                        }
                        Text {
                            Layout.fillWidth: true
                            text: modelData.desc
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }

                    TogglePill {
                        checked: Boolean(modelData.enabled)
                        onToggled: Core.dispatch("features.set", { id: modelData.id, enabled: !modelData.enabled })
                    }
                }
            }
        }
    }
}
