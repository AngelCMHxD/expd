import Quickshell.Widgets
import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ClippingRectangle {
    id: card
    required property var widgetData
    property bool editMode: false
    property bool selected: false
    property bool barsRevealed: true

    readonly property string wUid: widgetData.uid || ""
    readonly property string wType: widgetData.type || "clock"

    width: wType === "mediacard" ? 340
        : (wType === "notifications" ? 284
            : ((wType === "media" || wType === "calendar") ? 268
                : (wType === "clock_analog" ? 208 : 244)))
    height: wType === "clock" ? 286
        : (wType === "calendar" ? 266
            : (wType === "notifications" ? 216
                : (wType === "clock_analog" ? 208
                    : (wType === "agenda" ? 186
                        : (wType === "mediacard" ? 174
                            : (wType === "sysmon" ? 148
                                : ((wType === "storage" || wType === "quicktoggles") ? 144
                                    : (wType === "battery" ? 112
                                        : (wType === "clock_digital" ? 124 : 136)))))))))
    radius: Theme.radiusExtraLarge
    color: Theme.glassSurface
    border.width: editMode ? (selected ? 2 : 1.2) : 1
    border.color: editMode ? (selected ? Theme.primary : Theme.alpha(Theme.primary, 0.45)) : Theme.glassBorder
    contentUnderBorder: false
    Behavior on color { ColorAnimation { duration: Theme.themeAnimMs } }
    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

    TapHandler {
        enabled: !card.editMode
        acceptedButtons: Qt.RightButton
        onTapped: ShellState.editingDesktopWidgets = true
    }


    ClockActionsWidget {
        visible: card.wType === "clock"
        editMode: card.editMode
    }

    // 2. SYSTEM MONITOR
    ColumnLayout {
        visible: card.wType === "sysmon"
        anchors.fill: parent
        anchors.margins: 16
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "󰘚"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 14 }
            Text { text: "System"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
        }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "󰓅  CPU"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; Layout.fillWidth: true }
            Text {
                text: SystemMonitor.cpuPercent + "%" + (SystemMonitor.hasCpuTemp ? (" · " + SystemMonitor.cpuTempC + "°C") : "")
                color: Theme.primary; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold
            }
        }

        RowLayout {
            visible: SystemMonitor.hasGpu
            Layout.fillWidth: true
            Text { text: "󰢮  GPU"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; Layout.fillWidth: true }
            Text {
                text: SystemMonitor.gpuPercent + "%" + (SystemMonitor.hasGpuTemp ? (" · " + SystemMonitor.gpuTempC + "°C") : "")
                color: Theme.secondary; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "󰍛  RAM"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; Layout.fillWidth: true }
            Text {
                text: SystemMonitor.memUsedGiB.toFixed(1) + " / " + SystemMonitor.memTotalGiB.toFixed(1) + " GiB"
                color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "󰇚  Net"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; Layout.fillWidth: true }
            Text {
                text: SystemMonitor.formatRate(SystemMonitor.netRxKBps) + " · ↑ " + SystemMonitor.formatRate(SystemMonitor.netTxKBps)
                color: Theme.tertiary; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium
            }
        }
    }


    NowPlayingWidget {
        visible: card.wType === "media"
        editMode: card.editMode
    }

    // 4. AGENDA
    ColumnLayout {
        visible: card.wType === "agenda"
        anchors.fill: parent
        anchors.margins: 16
        spacing: 8

        readonly property var todayEvents: {
            const now = new Date();
            return CalendarEvents.eventsForDate(now.getFullYear(), now.getMonth(), now.getDate()).slice(0, 3);
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "󰃭"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 14 }
            Text { text: "Today"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
        }

        Text {
            visible: parent.todayEvents.length === 0
            text: CalendarEvents.status === "ok" ? "No events scheduled" : "Connect Google Calendar"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
        }

        Repeater {
            model: parent.todayEvents
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 6
                Rectangle { width: 3; height: 22; radius: 1.5; color: modelData.color || Theme.primary }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    Text { Layout.fillWidth: true; elide: Text.ElideRight; text: modelData.title; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
                    Text { Layout.fillWidth: true; elide: Text.ElideRight; text: modelData.time; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 9 }
                }
            }
        }

        Item { Layout.fillHeight: true }
    }

    // 5. BATTERY & POWER
    ColumnLayout {
        visible: card.wType === "battery"
        anchors.fill: parent
        anchors.margins: 16
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: SystemStatus.batteryCharging ? "󰂄" : "󰁹"
                color: SystemStatus.batteryCharging ? Theme.primary : (SystemStatus.batteryPercent <= ShellState.batteryWarnThreshold ? Theme.error : Theme.primary)
                font.family: Theme.fontMono; font.pixelSize: 18
            }
            Text {
                Layout.fillWidth: true
                text: SystemStatus.hasBattery ? (SystemStatus.batteryPercent + "%") : "AC Power"
                color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 16; font.weight: Font.Bold
            }
            Text {
                visible: SystemStatus.hasBattery
                text: SystemStatus.batteryCharging ? "Charging" : "Discharging"
                color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10
            }
        }

        Rectangle {
            visible: SystemStatus.hasBattery
            Layout.fillWidth: true
            Layout.preferredHeight: 8
            radius: 4
            color: Theme.surfaceContainerHighest
            clip: true
            Rectangle {
                width: card.barsRevealed ? (parent.width * Math.max(0.02, Math.min(1, SystemStatus.batteryPercent / 100))) : 0
                height: parent.height
                radius: 4
                color: SystemStatus.batteryPercent <= ShellState.batteryCriticalThreshold ? Theme.error : Theme.primary
                Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 4
            enabled: !card.editMode
            visible: SystemStatus.hasPowerProfiles

            Repeater {
                model: [
                    { id: "power-saver", label: "Saver" },
                    { id: "balanced",    label: "Bal" },
                    { id: "performance", label: "Perf" }
                ]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: SystemStatus.powerProfile === modelData.id
                    Layout.fillWidth: true; Layout.preferredHeight: 26; radius: 13
                    color: sel ? Theme.primary : (ppM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    scale: ppM.pressed ? 0.92 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text {
                        anchors.centerIn: parent; text: modelData.label
                        color: sel ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium
                    }
                    MouseArea { id: ppM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: SystemStatus.setPowerProfile(modelData.id) }
                }
            }
        }
    }

    // 6. QUICK TOGGLES (2x2)
    GridLayout {
        visible: card.wType === "quicktoggles"
        anchors.fill: parent
        anchors.margins: 14
        columns: 2
        columnSpacing: 8
        rowSpacing: 8
        enabled: !card.editMode

        Repeater {
            model: [
                { key: "wifi",  icon: "󰤨", label: "Wi-Fi", on: SystemStatus.wifiEnabled },
                { key: "bt",    icon: "󰂯", label: "Bluetooth", on: SystemStatus.btPowered },
                { key: "dnd",   icon: "󰂚", label: "DND", on: ShellState.dnd },
                { key: "theme", icon: ShellState.darkMode ? "󰖔" : "󰖨", label: ShellState.darkMode ? "Dark" : "Light", on: ShellState.darkMode }
            ]
            delegate: Rectangle {
                required property var modelData
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 14
                color: modelData.on ? Theme.primaryContainer : (qtM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                scale: qtM.pressed ? 0.94 : (qtM.containsMouse ? 1.02 : 1.0)
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                RowLayout {
                    anchors.fill: parent; anchors.leftMargin: 10; anchors.rightMargin: 8; spacing: 6
                    Text { text: modelData.icon; color: modelData.on ? Theme.fgPrimaryContainer : Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                    Text { Layout.fillWidth: true; elide: Text.ElideRight; text: modelData.label; color: modelData.on ? Theme.fgPrimaryContainer : Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
                }
                MouseArea {
                    id: qtM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (modelData.key === "wifi") SystemStatus.toggleWifi();
                        else if (modelData.key === "bt") SystemStatus.toggleBt();
                        else if (modelData.key === "dnd") ShellState.dnd = !ShellState.dnd;
                        else if (modelData.key === "theme") ShellState.darkMode = !ShellState.darkMode;
                    }
                }
            }
        }
    }

    // 7. STORAGE & RAM
    ColumnLayout {
        visible: card.wType === "storage"
        anchors.fill: parent
        anchors.margins: 16
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "󰋊"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 14 }
            Text { text: "Storage & RAM"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
        }

        ColumnLayout {
            Layout.fillWidth: true; spacing: 3
            RowLayout {
                Layout.fillWidth: true
                Text { text: "Root /"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10; Layout.fillWidth: true }
                Text { text: SystemMonitor.diskUsedGB.toFixed(0) + " / " + SystemMonitor.diskTotalGB.toFixed(0) + " GB (" + SystemMonitor.diskPercent + "%)"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium }
            }
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 6; radius: 3; color: Theme.surfaceContainerHighest; clip: true
                Rectangle {
                    width: card.barsRevealed ? (parent.width * Math.min(1, SystemMonitor.diskPercent / 100)) : 0; height: parent.height; radius: 3; color: Theme.primary
                    Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true; spacing: 3
            RowLayout {
                Layout.fillWidth: true
                Text { text: "Memory"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10; Layout.fillWidth: true }
                Text { text: SystemMonitor.memUsedGiB.toFixed(1) + " / " + SystemMonitor.memTotalGiB.toFixed(1) + " GiB (" + SystemMonitor.memPercent + "%)"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium }
            }
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 6; radius: 3; color: Theme.surfaceContainerHighest; clip: true
                Rectangle {
                    width: card.barsRevealed ? (parent.width * Math.min(1, SystemMonitor.memPercent / 100)) : 0; height: parent.height; radius: 3; color: Theme.tertiary
                    Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }

        Text {
            Layout.fillWidth: true
            elide: Text.ElideRight
            text: SystemMonitor.uptimeText
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
        }
    }

    // 8. AUDIO
    ColumnLayout {
        visible: card.wType === "audio"
        anchors.fill: parent
        anchors.margins: 16
        spacing: 10
        enabled: !card.editMode

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text { text: SystemStatus.muted ? "󰝟" : "󰕾"; color: SystemStatus.muted ? Theme.error : Theme.primary; font.family: Theme.fontMono; font.pixelSize: 16 }
            Text { Layout.fillWidth: true; text: "Volume"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
            Text { text: Math.round(SystemStatus.volume * 100) + "%"; color: Theme.primary; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Bold }
        }

        Rectangle {
            id: volTrack
            Layout.fillWidth: true
            Layout.preferredHeight: 14
            radius: 7
            color: Theme.surfaceContainerHighest
            clip: true
            Rectangle {
                width: card.barsRevealed ? (parent.width * Math.max(0.02, Math.min(1, SystemStatus.volume))) : 0
                height: parent.height
                radius: 7
                color: SystemStatus.muted ? Theme.outlineVariant : Theme.primary
                Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                function applyVol(mx) { SystemStatus.setVolume(Math.max(0, Math.min(1, mx / width))); }
                onPressed: mouse => applyVol(mouse.x)
                onPositionChanged: mouse => { if (pressed) applyVol(mouse.x); }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 30; radius: 15
                color: SystemStatus.muted ? Theme.error : Theme.surfaceContainerHigh
                Text { anchors.centerIn: parent; text: SystemStatus.muted ? "Unmute" : "Mute"; color: SystemStatus.muted ? Theme.fgError : Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: SystemStatus.toggleMute() }
            }
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 30; radius: 15
                color: SystemStatus.micMuted ? Theme.error : Theme.surfaceContainerHigh
                Text { anchors.centerIn: parent; text: SystemStatus.micMuted ? "Mic Off" : "Mic On"; color: SystemStatus.micMuted ? Theme.fgError : Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: SystemStatus.toggleMicMute() }
            }
        }
    }


    StylizedMediaWidget {
        visible: card.wType === "mediacard"
        editMode: card.editMode
        barsRevealed: card.barsRevealed
        cardVisible: card.visible
    }

    FullCalendarWidget {
        visible: card.wType === "calendar"
        editMode: card.editMode
    }

    // 11. DIGITAL CLOCK WIDGET
    ColumnLayout {
        visible: card.wType === "clock_digital"
        anchors.fill: parent
        anchors.margins: 16
        spacing: 6

        Item { Layout.fillHeight: true }

        Text {
            Layout.alignment: Qt.AlignHCenter
            text: SystemStatus.timeShort
            color: Theme.primary
            font.family: Theme.fontSans
            font.pixelSize: 38
            font.weight: Font.Bold
            Behavior on color { ColorAnimation { duration: Theme.themeAnimMs } }
        }

        Rectangle {
            Layout.alignment: Qt.AlignHCenter
            height: 24
            width: digDateTxt.implicitWidth + 20
            radius: 12
            color: Theme.primaryContainer
            Text {
                id: digDateTxt
                anchors.centerIn: parent
                text: SystemStatus.weekdayFull + " · " + SystemStatus.monthDay
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
        }

        Item { Layout.fillHeight: true }
    }


    AnalogClockWidget {
        visible: card.wType === "clock_analog"
        cardVisible: card.visible
    }

    NotificationsFeedWidget {
        visible: card.wType === "notifications"
        active: card.wType === "notifications"
        editMode: card.editMode
    }
}
