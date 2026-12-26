import QtQuick
import QtQuick.Layouts
import "../../theme"
import ".."
import "../plugins"

ClippingRect {
    id: card
    required property var widgetData
    property bool editMode: false
    property bool selected: false
    property bool barsRevealed: true
    signal requestEdit()

    readonly property string wUid: widgetData.uid || ""
    readonly property string wType: widgetData.type || "clock"
    readonly property bool isPluginWidget: String(wType).startsWith("plugin:")
    readonly property var pluginSlotInfo: {
        if (!isPluginWidget) return null;
        const parts = String(wType).slice(7).split(":");
        if (parts.length !== 2) return { available: false, width: 0, height: 0 };
        const items = (Core.plugins && Core.plugins.items) ? Core.plugins.items : null;
        const rec = items ? items[parts[0]] : null;
        if (!rec || rec.status !== "ok" || !rec.widgetSlots) return { available: false, width: 0, height: 0 };
        for (let i = 0; i < rec.widgetSlots.length; i++) {
            const ws = rec.widgetSlots[i];
            if (String(ws.id || "") === parts[1]) {
                return {
                    available: true,
                    width: Math.max(80, Number(ws.width || 244)),
                    height: Math.max(60, Number(ws.height || 136))
                };
            }
        }
        return { available: false, width: 0, height: 0 };
    }
    readonly property bool isAvailable: !isPluginWidget || Boolean(pluginSlotInfo && pluginSlotInfo.available)

    readonly property var sm: Core.sysmon || ({})
    readonly property var bat: Core.battery || ({})
    readonly property var pwr: Core.power || ({})
    readonly property var net: Core.network || ({})
    readonly property var bt: Core.bluetooth || ({})
    readonly property var aud: Core.audio || ({})
    readonly property var notif: Core.notifications || ({})
    readonly property var cal: Core.calendar || ({})
    readonly property int warnPct: (Core.config && Core.config.batteryWarnThreshold !== undefined) ? Number(Core.config.batteryWarnThreshold) : 20

    function formatRate(kbps) {
        const v = Number(kbps || 0);
        if (v >= 1024) return (v / 1024).toFixed(1) + " MB/s";
        return v.toFixed(1) + " kB/s";
    }

    function todayEvents() {
        const now = new Date();
        const key = now.getFullYear() + "-" + String(now.getMonth() + 1).padStart(2, "0") + "-" + String(now.getDate()).padStart(2, "0");
        const list = (cal && cal.events) ? cal.events : [];
        const out = [];
        for (let i = 0; i < list.length && out.length < 3; i++) {
            if (list[i].date === key) out.push(list[i]);
        }
        return out;
    }

    function componentForType(t) {
        if (String(t || "").startsWith("plugin:")) return compPlugin;
        switch (t) {
        case "clock": return compClock;
        case "sysmon": return compSysmon;
        case "media": return compMedia;
        case "agenda": return compAgenda;
        case "battery": return compBattery;
        case "quicktoggles": return compQuickToggles;
        case "storage": return compStorage;
        case "audio": return compAudio;
        case "mediacard": return compMediaCard;
        case "calendar": return compCalendar;
        case "clock_digital": return compDigitalClock;
        case "clock_analog": return compAnalogClock;
        case "notifications": return compNotifications;
        default: return compClock;
        }
    }

    visible: isAvailable
    width: isPluginWidget
        ? (pluginSlotInfo ? pluginSlotInfo.width : 0)
        : (wType === "mediacard" ? 340
            : ((wType === "notifications" || wType === "quicktoggles") ? 286
                : ((wType === "media" || wType === "calendar") ? 268
                    : (wType === "clock_analog" ? 208 : 244))))
    height: isPluginWidget
        ? (pluginSlotInfo ? pluginSlotInfo.height : 0)
        : (wType === "clock" ? 286
            : (wType === "calendar" ? 266
                : (wType === "notifications" ? 216
                    : (wType === "clock_analog" ? 208
                        : (wType === "agenda" ? 186
                            : (wType === "mediacard" ? 174
                                : (wType === "sysmon" ? 148
                                    : ((wType === "storage" || wType === "quicktoggles") ? 144
                                        : (wType === "battery" ? 112
                                            : (wType === "clock_digital" ? 124 : 136))))))))))
    radius: Theme.radiusExtraLarge
    color: Theme.glassSurface
    border.width: editMode ? (selected ? 2 : 1.2) : 1
    border.color: editMode ? (selected ? Theme.primary : Theme.alpha(Theme.primary, 0.45)) : Theme.glassBorder
    contentUnderBorder: false
    Behavior on color { ColorAnimation { duration: Motion.medium } }
    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

    TapHandler {
        enabled: !card.editMode
        acceptedButtons: Qt.RightButton
        onTapped: card.requestEdit()
    }

    // Single lazy Loader: instantiates ONLY this widget's subtree (1x instead of 13x).
    Loader {
        anchors.fill: parent
        sourceComponent: card.componentForType(card.wType)
    }

    // 0. PLUGIN WIDGET
    Component {
        id: compPlugin
        PluginWidgetSlot {
            slotTypeRef: card.wType
            instanceUid: card.wUid
            editMode: card.editMode
        }
    }

    // 1. CLOCK & ACTIONS
    Component {
        id: compClock
        ClockActionsWidget {
            editMode: card.editMode
        }
    }

    // 2. SYSTEM MONITOR
    Component {
        id: compSysmon
        ColumnLayout {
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
                    text: Math.round(Number(card.sm.cpuPercent || 0)) + "%" + (card.sm.hasCpuTemp ? (" · " + card.sm.cpuTempC + "°C") : "")
                    color: Theme.primary; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold
                }
            }

            RowLayout {
                visible: Boolean(card.sm.hasGpu)
                Layout.fillWidth: true
                Text { text: "󰢮  GPU"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; Layout.fillWidth: true }
                Text {
                    text: Math.round(Number(card.sm.gpuPercent || 0)) + "%" + (card.sm.hasGpuTemp ? (" · " + card.sm.gpuTempC + "°C") : "")
                    color: Theme.secondary; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Text { text: "󰍛  RAM"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; Layout.fillWidth: true }
                Text {
                    text: Number(card.sm.memUsedGiB || 0).toFixed(1) + " / " + Number(card.sm.memTotalGiB || 0).toFixed(1) + " GiB"
                    color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Text { text: "󰇚  Net"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; Layout.fillWidth: true }
                Text {
                    text: card.formatRate(card.sm.netRxKBps) + " · ↑ " + card.formatRate(card.sm.netTxKBps)
                    color: Theme.tertiary; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium
                }
            }
        }
    }

    // 3. NOW PLAYING
    Component {
        id: compMedia
        NowPlayingWidget {
            editMode: card.editMode
        }
    }

    // 4. AGENDA
    Component {
        id: compAgenda
        ColumnLayout {
            id: agendaCol
            anchors.fill: parent
            anchors.margins: 16
            spacing: 8

            readonly property var events: card.todayEvents()

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Text { text: "󰃭"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 14 }
                Text { text: "Today"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
            }

            Text {
                visible: agendaCol.events.length === 0
                text: Boolean(card.cal.connected) ? "No events scheduled" : "Connect Google Calendar"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }

            Repeater {
                model: agendaCol.events
                delegate: RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 6
                    Rectangle { Layout.preferredWidth: 3; Layout.preferredHeight: 22; radius: 1.5; color: modelData.color || Theme.primary }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        Text { Layout.fillWidth: true; elide: Text.ElideRight; text: String(modelData.summary || ""); color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
                        Text { Layout.fillWidth: true; elide: Text.ElideRight; text: String(modelData.all_day ? "All day" : (modelData.time || "")); color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 9 }
                    }
                }
            }

            Item { Layout.fillHeight: true }
        }
    }

    // 5. BATTERY & POWER
    Component {
        id: compBattery
        ColumnLayout {
            id: batCol
            anchors.fill: parent
            anchors.margins: 16
            spacing: 10

            readonly property bool hasBat: Boolean(card.bat.hasBattery)
            readonly property int pct: card.bat.percent !== undefined ? Number(card.bat.percent) : 100
            readonly property bool charging: Boolean(card.bat.charging)
            readonly property bool hasPpd: Boolean(card.pwr.available)
            readonly property string activeProfile: String(card.pwr.active || "balanced")

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text {
                    text: batCol.charging ? "󰂄" : "󰁹"
                    color: batCol.charging ? Theme.primary : (batCol.pct <= card.warnPct ? Theme.error : Theme.primary)
                    font.family: Theme.fontMono; font.pixelSize: 18
                }
                Text {
                    Layout.fillWidth: true
                    text: batCol.hasBat ? (batCol.pct + "%") : "AC Power"
                    color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 16; font.weight: Font.Bold
                }
                Text {
                    visible: batCol.hasBat
                    text: batCol.charging ? "Charging" : "Discharging"
                    color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10
                }
            }

            Rectangle {
                visible: batCol.hasBat
                Layout.fillWidth: true
                Layout.preferredHeight: 8
                radius: 4
                color: Theme.surfaceContainerHighest
                clip: true
                Rectangle {
                    width: card.barsRevealed ? (parent.width * Math.max(0.02, Math.min(1, batCol.pct / 100))) : 0
                    height: parent.height
                    radius: 4
                    color: batCol.pct <= 10 ? Theme.error : Theme.primary
                    Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 4
                enabled: !card.editMode
                visible: batCol.hasPpd

                Repeater {
                    model: [
                        { id: "power-saver", label: "Saver" },
                        { id: "balanced",    label: "Bal" },
                        { id: "performance", label: "Perf" }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool sel: batCol.activeProfile === modelData.id
                        Layout.fillWidth: true; Layout.preferredHeight: 26; radius: 13
                        color: sel ? Theme.primary : (ppM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        scale: ppM.pressed ? 0.92 : 1.0
                        Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Text {
                            anchors.centerIn: parent; text: modelData.label
                            color: sel ? Theme.fgPrimary : Theme.fgSurface
                            font.family: Theme.fontSans; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium
                        }
                        MouseArea {
                            id: ppM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                            onClicked: Core.dispatch("power.setProfile", { profile: modelData.id })
                        }
                    }
                }
            }
        }
    }

    // 6. QUICK TOGGLES (2x2 M3 Expressive)
    Component {
        id: compQuickToggles
        GridLayout {
            anchors.fill: parent
            anchors.margins: 12
            columns: 2
            columnSpacing: 8
            rowSpacing: 8
            enabled: !card.editMode

            Repeater {
                model: ["wifi", "bt", "dnd", "theme"]
                delegate: Rectangle {
                    id: qtTile
                    required property string modelData
                    readonly property bool isOn: {
                        if (modelData === "wifi") return Boolean(card.net.wifiEnabled);
                        if (modelData === "bt") return Boolean(card.bt.powered);
                        if (modelData === "dnd") return Boolean(card.notif.dnd);
                        return Theme.darkMode;
                    }
                    readonly property string tileIcon: {
                        if (modelData === "wifi") return isOn ? "󰤨" : "󰤭";
                        if (modelData === "bt") return isOn ? "󰂯" : "󰂲";
                        if (modelData === "dnd") return isOn ? "󰂛" : "󰂚";
                        return Theme.darkMode ? "󰖔" : "󰖨";
                    }
                    readonly property string tileLabel: {
                        if (modelData === "wifi") return "Wi-Fi";
                        if (modelData === "bt") return "Bluetooth";
                        if (modelData === "dnd") return "DND";
                        return "Theme";
                    }
                    readonly property string tileSub: {
                        if (modelData === "wifi") return isOn ? (String(card.net.activeSsid || "").length > 0 ? String(card.net.activeSsid) : "On") : "Off";
                        if (modelData === "bt") return isOn ? (String(card.bt.connectedName || "").length > 0 ? String(card.bt.connectedName) : "On") : "Off";
                        if (modelData === "dnd") return isOn ? "Silenced" : "Off";
                        return Theme.darkMode ? "Dark" : "Light";
                    }

                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    radius: qtM.pressed ? 12 : (isOn ? 16 : Math.round(height / 2))
                    color: isOn ? Theme.primary : Theme.alpha(Theme.surfaceContainerHighest, 0.72)
                    border.width: isOn ? 0 : 1
                    border.color: Theme.alpha(Theme.outlineVariant, 0.35)
                    scale: qtM.pressed ? 0.93 : 1.0

                    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
                    Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.005 } }
                    Behavior on color { ColorAnimation { duration: Motion.medium; easing.type: Easing.OutCubic } }

                    Rectangle {
                        anchors.fill: parent
                        radius: qtTile.radius
                        color: qtTile.isOn ? Theme.fgPrimary : Theme.fgSurface
                        opacity: qtM.pressed ? 0.14 : (qtM.containsMouse ? 0.08 : 0.0)
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 8

                        Rectangle {
                            Layout.preferredWidth: 28
                            Layout.preferredHeight: 28
                            radius: 14
                            color: qtTile.isOn
                                ? Theme.alpha(Theme.fgPrimary, 0.18)
                                : Theme.alpha(Theme.fgSurface, 0.09)
                            Behavior on color { ColorAnimation { duration: Motion.medium; easing.type: Easing.OutCubic } }

                            Text {
                                anchors.centerIn: parent
                                text: qtTile.tileIcon
                                color: qtTile.isOn ? Theme.fgPrimary : Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 14
                                Behavior on color { ColorAnimation { duration: Motion.medium; easing.type: Easing.OutCubic } }
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: -1

                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: qtTile.tileLabel
                                color: qtTile.isOn ? Theme.fgPrimary : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                Behavior on color { ColorAnimation { duration: Motion.medium; easing.type: Easing.OutCubic } }
                            }
                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: qtTile.tileSub
                                color: qtTile.isOn
                                    ? Theme.alpha(Theme.fgPrimary, 0.78)
                                    : Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                                Behavior on color { ColorAnimation { duration: Motion.medium; easing.type: Easing.OutCubic } }
                            }
                        }
                    }

                    MouseArea {
                        id: qtM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (qtTile.modelData === "wifi") Core.dispatch("network.toggleWifi");
                            else if (qtTile.modelData === "bt") Core.dispatch("bluetooth.togglePower");
                            else if (qtTile.modelData === "dnd") Core.dispatch("notifications.toggleDnd");
                            else if (qtTile.modelData === "theme") Core.dispatch("config.set", { darkMode: !Theme.darkMode });
                        }
                    }
                }
            }
        }
    }

    // 7. STORAGE & RAM
    Component {
        id: compStorage
        ColumnLayout {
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
                    Text { text: Number(card.sm.diskUsedGB || 0).toFixed(0) + " / " + Number(card.sm.diskTotalGB || 0).toFixed(0) + " GB (" + Math.round(Number(card.sm.diskPercent || 0)) + "%)"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium }
                }
                Rectangle {
                    Layout.fillWidth: true; Layout.preferredHeight: 6; radius: 3; color: Theme.surfaceContainerHighest; clip: true
                    Rectangle {
                        width: card.barsRevealed ? (parent.width * Math.min(1, Number(card.sm.diskPercent || 0) / 100)) : 0; height: parent.height; radius: 3; color: Theme.primary
                        Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true; spacing: 3
                RowLayout {
                    Layout.fillWidth: true
                    Text { text: "Memory"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10; Layout.fillWidth: true }
                    Text { text: Number(card.sm.memUsedGiB || 0).toFixed(1) + " / " + Number(card.sm.memTotalGiB || 0).toFixed(1) + " GiB (" + Math.round(Number(card.sm.memPercent || 0)) + "%)"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium }
                }
                Rectangle {
                    Layout.fillWidth: true; Layout.preferredHeight: 6; radius: 3; color: Theme.surfaceContainerHighest; clip: true
                    Rectangle {
                        width: card.barsRevealed ? (parent.width * Math.min(1, Number(card.sm.memPercent || 0) / 100)) : 0; height: parent.height; radius: 3; color: Theme.tertiary
                        Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: String(card.sm.uptimeText || "")
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
            }
        }
    }

    // 8. AUDIO
    Component {
        id: compAudio
        ColumnLayout {
            id: audCol
            anchors.fill: parent
            anchors.margins: 16
            spacing: 10
            enabled: !card.editMode

            readonly property real vol: card.aud.volume !== undefined ? Number(card.aud.volume) : 0
            readonly property bool muted: Boolean(card.aud.muted)
            readonly property bool micMuted: Boolean(card.aud.micMuted)

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text { text: audCol.muted ? "󰝟" : "󰕾"; color: audCol.muted ? Theme.error : Theme.primary; font.family: Theme.fontMono; font.pixelSize: 16 }
                Text { Layout.fillWidth: true; text: "Volume"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
                Text { text: Math.round(audCol.vol * 100) + "%"; color: Theme.primary; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Bold }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 14
                radius: 7
                color: Theme.surfaceContainerHighest
                clip: true
                Rectangle {
                    width: card.barsRevealed ? (parent.width * Math.max(0.02, Math.min(1, audCol.vol))) : 0
                    height: parent.height
                    radius: 7
                    color: audCol.muted ? Theme.outlineVariant : Theme.primary
                    Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    function applyVol(mx) { Core.dispatch("audio.setVolume", { volume: Math.max(0, Math.min(1, mx / width)) }); }
                    onPressed: mouse => applyVol(mouse.x)
                    onPositionChanged: mouse => { if (pressed) applyVol(mouse.x); }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Rectangle {
                    Layout.fillWidth: true; Layout.preferredHeight: 30; radius: 15
                    color: audCol.muted ? Theme.error : Theme.surfaceContainerHigh
                    Text { anchors.centerIn: parent; text: audCol.muted ? "Unmute" : "Mute"; color: audCol.muted ? Theme.fgError : Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("audio.toggleMute") }
                }
                Rectangle {
                    Layout.fillWidth: true; Layout.preferredHeight: 30; radius: 15
                    color: audCol.micMuted ? Theme.error : Theme.surfaceContainerHigh
                    Text { anchors.centerIn: parent; text: audCol.micMuted ? "Mic Off" : "Mic On"; color: audCol.micMuted ? Theme.fgError : Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("audio.toggleMicMute") }
                }
            }
        }
    }

    // 9. STYLIZED MEDIA CARD
    Component {
        id: compMediaCard
        StylizedMediaWidget {
            editMode: card.editMode
            barsRevealed: card.barsRevealed
            cardVisible: card.visible
        }
    }

    // 10. FULL CALENDAR
    Component {
        id: compCalendar
        FullCalendarWidget {
            editMode: card.editMode
        }
    }

    // 11. DIGITAL CLOCK
    Component {
        id: compDigitalClock
        ColumnLayout {
            id: digCol
            anchors.fill: parent
            anchors.margins: 16
            spacing: 6

            property string digTimeShort: ""
            property string digDateLine: ""

            function refreshDigClock() {
                const d = new Date();
                const use24 = Boolean(Core.config && Core.config.use24hClock);
                const days = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
                const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
                let h = d.getHours();
                const m = String(d.getMinutes()).padStart(2, "0");
                if (use24) digTimeShort = String(h).padStart(2, "0") + ":" + m;
                else {
                    const ampm = h >= 12 ? "PM" : "AM";
                    h = h % 12;
                    if (h === 0) h = 12;
                    digTimeShort = h + ":" + m + " " + ampm;
                }
                digDateLine = days[d.getDay()] + " · " + months[d.getMonth()] + " " + d.getDate();
            }

            Timer {
                interval: 1000
                running: card.visible
                repeat: true
                triggeredOnStart: true
                onTriggered: digCol.refreshDigClock()
            }

            Item { Layout.fillHeight: true }

            Text {
                Layout.alignment: Qt.AlignHCenter
                text: digCol.digTimeShort
                color: Theme.primary
                font.family: Theme.fontSans
                font.pixelSize: 38
                font.weight: Font.Bold
                Behavior on color { ColorAnimation { duration: Motion.medium } }
            }

            Rectangle {
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredHeight: 24
                Layout.preferredWidth: digDateTxt.implicitWidth + 20
                radius: 12
                color: Theme.primaryContainer
                Text {
                    id: digDateTxt
                    anchors.centerIn: parent
                    text: digCol.digDateLine
                    color: Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
            }

            Item { Layout.fillHeight: true }
        }
    }

    // 12. ANALOG CLOCK
    Component {
        id: compAnalogClock
        AnalogClockWidget {
            cardVisible: card.visible
        }
    }

    // 13. NOTIFICATIONS FEED
    Component {
        id: compNotifications
        NotificationsFeedWidget {
            active: true
            editMode: card.editMode
        }
    }
}
