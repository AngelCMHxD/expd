import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: shellSettingsPage
    property bool cardOpen: false
    signal openSubPage(string page)

    property string settingsTab: "general"
    property string displayedSettingsTab: "general"
    property int settingsTabDir: 1

    function switchSettingsTab(nextTab) {
        if (nextTab === settingsTab) return;
        const order = ["general", "desktop", "power", "look", "system"];
        const curIdx = order.indexOf(settingsTab);
        const nextIdx = order.indexOf(nextTab);
        settingsTabDir = (nextIdx >= curIdx) ? 1 : -1;
        settingsTab = nextTab;
        settingsTabAnim.restart();
    }

    function resetToGeneral() {
        settingsTab = "general";
        displayedSettingsTab = "general";
        settingsTabSlide.x = 0;
        settingsTabCol.opacity = 1.0;
    }

    Layout.fillWidth: true
    spacing: 12

    // Category tabs with gliding pill
    Rectangle {
        id: settingsTabBar
        Layout.fillWidth: true
        Layout.preferredHeight: 34
        radius: 17
        color: Theme.surfaceContainerHigh

        readonly property var tabList: [
            { id: "general", label: "General" },
            { id: "desktop", label: "Desktop" },
            { id: "power",   label: "Power" },
            { id: "look",    label: "Look" },
            { id: "system",  label: "System" }
        ]
        readonly property int activeTabIdx: {
            for (let i = 0; i < tabList.length; i++) {
                if (tabList[i].id === shellSettingsPage.settingsTab) return i;
            }
            return 0;
        }
        readonly property var activeTabItem: tabRepeater.itemAt(activeTabIdx)

        // Gliding pill behind tabs (computed from bar width so it's never 0 on first open)
        readonly property real tabW: Math.max(0, (width - 6 - 3 * (tabList.length - 1)) / tabList.length)
        Rectangle {
            z: 0
            y: 3
            height: parent.height - 6
            x: 3 + settingsTabBar.activeTabIdx * (settingsTabBar.tabW + 3)
            width: settingsTabBar.tabW
            radius: 14
            color: Theme.primary

            Behavior on x {
                enabled: shellSettingsPage.cardOpen
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.3 }
            }
        }

        RowLayout {
            z: 1
            anchors.fill: parent
            anchors.margins: 3
            spacing: 3

            Repeater {
                id: tabRepeater
                model: settingsTabBar.tabList
                delegate: Item {
                    required property var modelData
                    readonly property bool sel: shellSettingsPage.displayedSettingsTab === modelData.id
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    Text {
                        anchors.centerIn: parent
                        text: modelData.label
                        color: sel ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: sel ? Font.DemiBold : Font.Medium
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: shellSettingsPage.switchSettingsTab(modelData.id)
                    }
                }
            }
        }
    }

    // Animated tab content container
    Item {
        Layout.fillWidth: true
        Layout.preferredHeight: settingsTabCol.implicitHeight
        clip: true

        SequentialAnimation {
            id: settingsTabAnim

            ParallelAnimation {
                NumberAnimation {
                    target: settingsTabSlide
                    property: "x"
                    to: -shellSettingsPage.settingsTabDir * 24
                    duration: 100
                    easing.type: Easing.InCubic
                }
                NumberAnimation {
                    target: settingsTabCol
                    property: "opacity"
                    to: 0.0
                    duration: 90
                    easing.type: Easing.InQuad
                }
            }

            ScriptAction {
                script: {
                    shellSettingsPage.displayedSettingsTab = shellSettingsPage.settingsTab;
                    settingsTabSlide.x = shellSettingsPage.settingsTabDir * 24;
                }
            }

            ParallelAnimation {
                NumberAnimation {
                    target: settingsTabSlide
                    property: "x"
                    to: 0
                    duration: 160
                    easing.type: Easing.OutCubic
                }
                NumberAnimation {
                    target: settingsTabCol
                    property: "opacity"
                    to: 1.0
                    duration: 150
                    easing.type: Easing.OutQuad
                }
            }
        }

        ColumnLayout {
            id: settingsTabCol
            anchors.left: parent.left
            anchors.right: parent.right
            spacing: 12
            transform: Translate { id: settingsTabSlide; x: 0 }

            ShellSettingsGeneralTab {
                visible: shellSettingsPage.displayedSettingsTab === "general"
            }

            ShellSettingsDesktopTab {
                visible: shellSettingsPage.displayedSettingsTab === "desktop"
            }

            ShellSettingsPowerTab {
                visible: shellSettingsPage.displayedSettingsTab === "power"
            }

            ShellSettingsLookTab {
                visible: shellSettingsPage.displayedSettingsTab === "look"
                onOpenSubPage: page => shellSettingsPage.openSubPage(page)
            }

            ShellSettingsSystemTab {
                visible: shellSettingsPage.displayedSettingsTab === "system"
            }
        }
    }
}
