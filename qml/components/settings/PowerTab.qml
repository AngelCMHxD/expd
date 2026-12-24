import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property var pwr: Core.power || ({})
    readonly property bool hasProfiles: Boolean(pwr.available)
    readonly property string activeProfile: String(pwr.active || "balanced")
    readonly property int warnPct: Number(cfg.batteryWarnThreshold || 20)
    readonly property int lockSec: Number(cfg.idleLockSec !== undefined ? cfg.idleLockSec : 300)
    readonly property int suspendSec: Number(cfg.idleSuspendSec !== undefined ? cfg.idleSuspendSec : 900)
    readonly property bool experimentalLock: Boolean(cfg.experimentalLock)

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
            onClicked: tp.toggled()
        }
    }

    component SettingCard: Rectangle {
        default property alias body: col.data
        Layout.fillWidth: true; radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1; border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        clip: true
        Behavior on implicitHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        ColumnLayout { id: col; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 14; spacing: 12 }
    }

    ColumnLayout {
        spacing: 2
        Text { text: "Power"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 22; font.weight: Font.DemiBold }
        Text { text: "Battery alerts, idle timers, and power profile"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text { text: "Power profile"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: root.hasProfiles ? ("Current: " + root.activeProfile) : "power-profiles-daemon unavailable"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 30; Layout.preferredWidth: cycTxt.implicitWidth + 20; radius: 15
                color: cycM.containsMouse ? Theme.primary : Theme.primaryContainer
                opacity: root.hasProfiles ? 1.0 : 0.45
                Text { id: cycTxt; anchors.centerIn: parent; text: "Cycle profile"; color: cycM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold }
                MouseArea { id: cycM; anchors.fill: parent; enabled: root.hasProfiles; hoverEnabled: true; cursorShape: root.hasProfiles ? Qt.PointingHandCursor : Qt.ArrowCursor; onClicked: Core.dispatch("power.cycle", {}) }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            Text { text: "Low battery warning threshold"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            Item { Layout.fillWidth: true }
            Text { text: root.warnPct + "%"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 12; font.weight: Font.DemiBold }
        }
        M3ESlider {
            Layout.fillWidth: true
            from: 5; to: 40; stepSize: 1
            value: root.warnPct
            onMoved: Core.dispatch("config.set", { batteryWarnThreshold: Math.round(value) })
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "Auto-lock after"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12 }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [{ l: "Off", v: 0 }, { l: "2m", v: 120 }, { l: "5m", v: 300 }, { l: "10m", v: 600 }, { l: "15m", v: 900 }]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.lockSec === modelData.v
                    Layout.preferredHeight: 26; Layout.preferredWidth: lt.implicitWidth + 14; radius: 13
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { id: lt; anchors.centerIn: parent; text: modelData.l; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { idleLockSec: modelData.v }) }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "Auto-suspend after"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12 }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [{ l: "Off", v: 0 }, { l: "5m", v: 300 }, { l: "15m", v: 900 }, { l: "30m", v: 1800 }, { l: "1h", v: 3600 }]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.suspendSec === modelData.v
                    Layout.preferredHeight: 26; Layout.preferredWidth: st.implicitWidth + 14; radius: 13
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { id: st; anchors.centerIn: parent; text: modelData.l; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { idleSuspendSec: modelData.v }) }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    Layout.fillWidth: true
                    text: "Experimental lock screen"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Use native ext-session-lock-v1 locker instead of Qt/QML (may lock to a blank screen if it disconnects)"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            TogglePill {
                checked: root.experimentalLock
                onToggled: Core.dispatch("config.set", { experimentalLock: !root.experimentalLock })
            }
        }
    }
}
