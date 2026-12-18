import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: tabRoot
    Layout.fillWidth: true
    spacing: 12

    // Missing swayidle banner with one-click install
    InstallDepBanner {
        visible: !ShellState.hasSwayidle
        message: "Install `swayidle` to enable idle auto-lock & sleep"
        packages: ["swayidle"]
        label: "swayidle"
    }

    // Auto-lock toggle (Power tab) — disabled when swayidle is missing
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 18
        color: Theme.surfaceContainerHigh
        opacity: ShellState.hasSwayidle ? 1.0 : 0.48

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            spacing: 10

            Text {
                Layout.fillWidth: true
                text: ShellState.hasSwayidle ? "Auto-lock" : "Auto-lock (install swayidle)"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }

            Rectangle {
                width: 44; height: 26; radius: 13
                color: (ShellState.hasSwayidle && ShellState.idleEnabled) ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    width: 20; height: 20; radius: 10
                    anchors.verticalCenter: parent.verticalCenter
                    x: (ShellState.hasSwayidle && ShellState.idleEnabled) ? parent.width - width - 3 : 3
                    color: (ShellState.hasSwayidle && ShellState.idleEnabled) ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            enabled: ShellState.hasSwayidle
            cursorShape: ShellState.hasSwayidle ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: {
                ShellState.idleEnabled = !ShellState.idleEnabled;
                ShellState.caffeineRemainingSec = 0;
                ShellState.caffeineModeIndex = ShellState.idleEnabled ? 0 : 4;
            }
        }
    }

    // Idle & Auto-lock settings (swayidle) — greyed out with tooltip if swayidle is not installed
    Rectangle {
        id: idleCard
        Layout.fillWidth: true
        Layout.preferredHeight: idleCfgCol.implicitHeight + 20
        radius: 18
        color: Theme.surfaceContainerHigh
        opacity: ShellState.hasSwayidle ? 1.0 : 0.48

        MouseArea {
            id: idleDisabledHover
            visible: !ShellState.hasSwayidle
            anchors.fill: parent
            hoverEnabled: true
            z: 5
        }

        // Tooltip when swayidle is missing
        Rectangle {
            visible: !ShellState.hasSwayidle && idleDisabledHover.containsMouse
            z: 10
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.top
            anchors.bottomMargin: 4
            width: Math.min(parent.width, idleTipTxt.implicitWidth + 18)
            height: idleTipTxt.implicitHeight + 10
            radius: 10
            color: Theme.surfaceContainerHighest
            border.width: 1
            border.color: Theme.glassBorder

            Text {
                id: idleTipTxt
                anchors.centerIn: parent
                textFormat: Text.StyledText
                text: Theme.formatCode("Install `swayidle` to enable idle auto-lock & sleep")
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: Font.Medium
            }
        }

        ColumnLayout {
            id: idleCfgCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 10
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text { text: "󰒲"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text {
                    Layout.fillWidth: true
                    text: "Idle auto-lock & sleep"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }

                Rectangle {
                    Layout.preferredWidth: 38
                    Layout.preferredHeight: 22
                    radius: 11
                    color: (ShellState.hasSwayidle && ShellState.idleEnabled) ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Rectangle {
                        width: 16; height: 16; radius: 8
                        anchors.verticalCenter: parent.verticalCenter
                        x: (ShellState.hasSwayidle && ShellState.idleEnabled) ? 19 : 3
                        color: (ShellState.hasSwayidle && ShellState.idleEnabled) ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: ShellState.hasSwayidle
                        cursorShape: ShellState.hasSwayidle ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: ShellState.idleEnabled = !ShellState.idleEnabled
                    }
                }
            }

            // Lock timeout chips
            SettingChipRow {
                visible: ShellState.hasSwayidle && ShellState.idleEnabled
                label: "Lock"
                allowCustom: true
                customFactor: 60
                customSuffix: "m"
                customMin: 1
                customMax: 240
                currentValue: ShellState.idleLockSec
                options: [
                    { val: 120,  label: "2m" },
                    { val: 300,  label: "5m" },
                    { val: 600,  label: "10m" },
                    { val: 1800, label: "30m" },
                    { val: 0,    label: "Off" }
                ]
                onPicked: v => ShellState.idleLockSec = v
            }

            // Suspend timeout chips
            SettingChipRow {
                visible: ShellState.hasSwayidle && ShellState.idleEnabled
                label: "Sleep"
                allowCustom: true
                customFactor: 60
                customSuffix: "m"
                customMin: 1
                customMax: 240
                currentValue: ShellState.idleSleepSec
                options: [
                    { val: 600,  label: "10m" },
                    { val: 900,  label: "15m" },
                    { val: 1800, label: "30m" },
                    { val: 3600, label: "1h" },
                    { val: 0,    label: "Off" }
                ]
                onPicked: v => ShellState.idleSleepSec = v
            }
            // Caffeine loop durations (3 compact minute inputs)
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    text: "Caffeine (minutes)"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }

                Repeater {
                    model: [
                        { idx: 1, val: Math.round(ShellState.caffeineDuration1 / 60) },
                        { idx: 2, val: Math.round(ShellState.caffeineDuration2 / 60) },
                        { idx: 3, val: Math.round(ShellState.caffeineDuration3 / 60) }
                    ]
                    delegate: Rectangle {
                        Layout.preferredWidth: 44
                        Layout.preferredHeight: 26
                        radius: 8
                        color: Theme.surfaceContainer
                        border.width: 1
                        border.color: cafInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.55)

                        TextInput {
                            id: cafInput
                            anchors.fill: parent
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            text: String(modelData.val)
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            selectByMouse: true
                            validator: IntValidator { bottom: 1; top: 999 }
                            onEditingFinished: {
                                const mins = parseInt(text, 10);
                                if (!isNaN(mins) && mins > 0) {
                                    const secs = mins * 60;
                                    if (modelData.idx === 1) ShellState.caffeineDuration1 = secs;
                                    else if (modelData.idx === 2) ShellState.caffeineDuration2 = secs;
                                    else if (modelData.idx === 3) ShellState.caffeineDuration3 = secs;
                                } else {
                                    text = String(modelData.val);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Battery warning & critical notification thresholds
    Rectangle {
        id: batteryCard
        Layout.fillWidth: true
        Layout.preferredHeight: batCfgCol.implicitHeight + 20
        radius: 18
        color: Theme.surfaceContainerHigh

        ColumnLayout {
            id: batCfgCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 10
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text { text: "󰁹"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text {
                    Layout.fillWidth: true
                    text: "Battery alerts"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }

                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: ShellState.batteryAlertsEnabled ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: ShellState.batteryAlertsEnabled ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: ShellState.batteryAlertsEnabled ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellState.batteryAlertsEnabled = !ShellState.batteryAlertsEnabled
                    }
                }
            }

            SettingChipRow {
                visible: ShellState.batteryAlertsEnabled
                label: "Low"
                allowCustom: true
                customFactor: 1
                customSuffix: "%"
                customMin: 2
                customMax: 50
                currentValue: ShellState.batteryWarnThreshold
                options: [
                    { val: 15, label: "15%" },
                    { val: 20, label: "20%" },
                    { val: 25, label: "25%" },
                    { val: 30, label: "30%" },
                    { val: 40, label: "40%" }
                ]
                onPicked: v => {
                    ShellState.batteryWarnThreshold = v;
                    if (ShellState.batteryCriticalThreshold >= v) {
                        ShellState.batteryCriticalThreshold = Math.max(1, v - 5);
                    }
                }
            }

            SettingChipRow {
                visible: ShellState.batteryAlertsEnabled
                label: "Critical"
                allowCustom: true
                customFactor: 1
                customSuffix: "%"
                customMin: 1
                customMax: 30
                currentValue: ShellState.batteryCriticalThreshold
                activeColor: Theme.error
                activeFgColor: Theme.fgError
                options: [
                    { val: 1,  label: "1%" },
                    { val: 5,  label: "5%" },
                    { val: 10, label: "10%" },
                    { val: 15, label: "15%" },
                    { val: 20, label: "20%" }
                ]
                onPicked: v => {
                    ShellState.batteryCriticalThreshold = v;
                    if (ShellState.batteryWarnThreshold <= v) {
                        ShellState.batteryWarnThreshold = Math.min(50, v + 5);
                    }
                }
            }
        }
    }
}
