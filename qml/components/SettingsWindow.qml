import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import "../theme"
import "settings"

// Resizable in-process lazy Settings Window (created on demand by Shell.qml,
// destroyed + Core.trimHeap() on close so idle RAM stays near baseline).
Window {
    id: win

    property string activeTab: "general"
    signal closedDone()
    signal requestOpenOverlay(string name)
    signal requestOpenQsPage(string page)
    signal requestCapture(string mode)

    title: "expd Settings"
    width: 820
    height: 580
    minimumWidth: 640
    minimumHeight: 460
    color: Theme.surface
    visible: true

    onClosing: close => {
        close.accepted = false;
        win.closedDone();
    }

    readonly property bool hasCompositor: Boolean(Core.compositor && Core.compositor.available)
    readonly property string compositorLabel: (Core.compositor && Core.compositor.compositorName) ? String(Core.compositor.compositorName) : "Compositor"

    readonly property var tabs: {
        const list = [
            { id: "general", label: "General", icon: "settings" },
            { id: "appearance", label: "Appearance", icon: "themeSwitch" },
            { id: "barDock", label: "Bar & Dock", icon: "customize" },
            { id: "wallpapers", label: "Wallpapers", icon: "wallpaper" },
            { id: "templates", label: "Templates", icon: "brightness" },
            { id: "nightLight", label: "Night Light", icon: "moon" },
            { id: "screenshots", label: "Screenshots", icon: "apps" },
            { id: "power", label: "Power", icon: "powerProfile" }
        ];
        if (hasCompositor) {
            list.push({ id: "compositor", label: compositorLabel, icon: "customize" });
        }
        list.push({ id: "system", label: "System", icon: "sysmon" });
        return list;
    }

    readonly property int activeTabIndex: {
        for (let i = 0; i < tabs.length; i++) {
            if (tabs[i].id === activeTab) return i;
        }
        return 0;
    }

    function selectTab(tabId) {
        let id = String(tabId || "general");
        const low = id.toLowerCase();
        if (low === "bardock" || low === "dock" || low === "bar") id = "barDock";
        else if (low === "nightlight" || low === "night") id = "nightLight";
        else if (low === "screenshot" || low === "screenshots") id = "screenshots";
        else if (low === "template" || low === "templates") id = "templates";
        else if (low === "umbriel" || low === "compositor") id = "compositor";
        if (id === activeTab) return;
        activeTab = id;
        pageFade.restart();
    }

    Item {
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: {
            if (win.activeTab === "compositor" && compositorTab.recordingKeys) return;
            win.closedDone();
        }

        RowLayout {
            anchors.fill: parent
            spacing: 0

            // ── Left Sidebar ──
            Rectangle {
                Layout.fillHeight: true
                Layout.preferredWidth: 210
                color: Theme.surfaceContainerLow

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 6

                    // App title header
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: 6
                        Layout.bottomMargin: 10
                        spacing: 10

                        Rectangle {
                            Layout.preferredWidth: 32
                            Layout.preferredHeight: 32
                            radius: 10
                            color: Theme.primaryContainer

                            VectorIcon {
                                anchors.centerIn: parent
                                name: "settings"
                                iconSize: 17
                                color: Theme.fgPrimaryContainer
                            }
                        }

                        ColumnLayout {
                            spacing: 0
                            Text {
                                text: "Expressive"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 14
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: "Shell v2"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                        }
                    }

                    // Sidebar nav items with spring-gliding active pill
                    Item {
                        Layout.fillWidth: true
                        implicitHeight: win.tabs.length * 44 - 6

                        Rectangle {
                            id: activeNavPill
                            z: 0
                            width: parent.width
                            height: 38
                            radius: 19
                            color: Theme.primaryContainer
                            y: win.activeTabIndex * 44

                            Behavior on y {
                                SpringAnimation {
                                    spring: Motion.popSpring
                                    damping: Motion.popDamping
                                    epsilon: 0.4
                                }
                            }
                        }

                        Column {
                            z: 1
                            anchors.fill: parent
                            spacing: 6

                            Repeater {
                                model: win.tabs

                                delegate: Rectangle {
                                    id: navBtn
                                    required property var modelData
                                    readonly property bool selected: win.activeTab === modelData.id

                                    width: parent.width
                                    height: 38
                                    radius: 19
                                    color: "transparent"
                                    scale: navM.pressed ? 0.96 : 1.0

                                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                                    // Subtle hover tint (only when unselected; fades via opacity so it never flashes black)
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: parent.radius
                                        visible: !navBtn.selected
                                        color: Theme.alpha(Theme.fgSurface, 0.08)
                                        opacity: navM.containsMouse ? 1.0 : 0.0
                                        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
                                    }

                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 12
                                        spacing: 10

                                        VectorIcon {
                                            name: navBtn.modelData.icon
                                            iconSize: 16
                                            color: navBtn.selected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            text: navBtn.modelData.label
                                            color: navBtn.selected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                            font.family: Theme.fontSans
                                            font.pixelSize: 12
                                            font.weight: navBtn.selected ? Font.DemiBold : Font.Medium
                                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                                        }
                                    }

                                    MouseArea {
                                        id: navM
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: win.selectTab(navBtn.modelData.id)
                                    }
                                }
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }

                    // Live memory pill at bottom of sidebar
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 34
                        radius: 12
                        color: Theme.surfaceContainerHigh

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 6

                            Text {
                                text: "PSS"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                readonly property real pss: (Core.stats && Core.stats.pss !== undefined) ? Number(Core.stats.pss) : 0
                                text: pss > 0 ? (pss.toFixed(1) + " MiB") : "…"
                                color: Theme.primary
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                        }
                    }
                }
            }

            // Hairline divider
            Rectangle {
                Layout.fillHeight: true
                Layout.preferredWidth: 1
                color: Theme.alpha(Theme.outlineVariant, 0.45)
            }

            // ── Right Content Pane ──
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                ParallelAnimation {
                    id: pageFade
                    NumberAnimation { target: pageSlide; property: "y"; from: 10; to: 0; duration: 180; easing.type: Easing.OutCubic }
                    NumberAnimation { target: pageScroll; property: "opacity"; from: 0.25; to: 1.0; duration: 150; easing.type: Easing.OutQuad }
                }

                ScrollView {
                    id: pageScroll
                    anchors.fill: parent
                    contentWidth: availableWidth
                    clip: true
                    transform: Translate { id: pageSlide; y: 0 }

                    Binding {
                        target: pageScroll.contentItem
                        property: "interactive"
                        value: !(win.activeTab === "compositor" && compositorTab.draggingMonitor)
                    }

                    Item {
                        width: pageScroll.availableWidth
                        implicitHeight: tabHost.implicitHeight + 48

                        ColumnLayout {
                            id: tabHost
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 24
                            spacing: 16

                            GeneralTab {
                                visible: win.activeTab === "general"
                                Layout.fillWidth: true
                            }

                            AppearanceTab {
                                visible: win.activeTab === "appearance"
                                Layout.fillWidth: true
                            }

                            BarDockTab {
                                visible: win.activeTab === "barDock"
                                Layout.fillWidth: true
                            }

                            WallpapersTab {
                                visible: win.activeTab === "wallpapers"
                                Layout.fillWidth: true
                                onOpenPicker: win.requestOpenOverlay("wallpapers")
                            }

                            TemplatesTab {
                                visible: win.activeTab === "templates"
                                Layout.fillWidth: true
                                onOpenWallpapers: win.requestOpenOverlay("wallpapers")
                            }

                            NightLightTab {
                                visible: win.activeTab === "nightLight"
                                Layout.fillWidth: true
                            }

                            ScreenshotsTab {
                                visible: win.activeTab === "screenshots"
                                Layout.fillWidth: true
                                onStartCapture: mode => win.requestCapture(mode)
                            }

                            PowerTab {
                                visible: win.activeTab === "power"
                                Layout.fillWidth: true
                            }

                            CompositorTab {
                                id: compositorTab
                                visible: win.activeTab === "compositor"
                                Layout.fillWidth: true
                            }

                            SystemTab {
                                visible: win.activeTab === "system"
                                Layout.fillWidth: true
                                onOpenSysMon: win.requestOpenQsPage("sysmon")
                            }
                        }
                    }
                }
            }
        }
    }
}
