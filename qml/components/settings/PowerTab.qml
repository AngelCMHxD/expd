import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property var pwr: Core.power || ({})
    readonly property bool hasBattery: Boolean(Core.battery && Core.battery.hasBattery)
    readonly property bool hasProfiles: Boolean(pwr.available)
    readonly property string activeProfile: String(pwr.active || "balanced")
    readonly property var availableProfiles: (pwr.profiles && pwr.profiles.length > 0)
        ? pwr.profiles
        : ["power-saver", "balanced", "performance"]
    readonly property int warnPct: Number(cfg.batteryWarnThreshold || 20)
    readonly property int lockSec: Number(cfg.idleLockSec !== undefined ? cfg.idleLockSec : 300)
    readonly property int lockGraceSec: Number(cfg.idleLockGraceSec !== undefined ? cfg.idleLockGraceSec : 0)
    readonly property int suspendSec: Number(cfg.idleSuspendSec !== undefined ? cfg.idleSuspendSec : 900)
    readonly property bool experimentalLock: Boolean(cfg.experimentalLock)
    readonly property bool lockRequirePassword: cfg.lockRequirePassword !== undefined ? Boolean(cfg.lockRequirePassword) : true
    readonly property string secondaryLockDisplay: String(cfg.secondaryLockDisplay || "clock")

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

    // Master feature toggle
    SettingCard {
        id: powerMasterCard
        readonly property bool featureOn: !Core.config || Core.config.featurePower !== false
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { text: "Enable Power Management"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
                Text { text: powerMasterCard.featureOn ? "Idle lock/suspend timers and power profiles are active" : "Idle timers, auto-lock on sleep, and power actions are paused"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            TogglePill {
                checked: powerMasterCard.featureOn
                onToggled: Core.dispatch("features.set", { id: "power", enabled: !powerMasterCard.featureOn })
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { text: "Power profile"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: root.hasProfiles ? ("Current: " + root.activeProfile) : "power-profiles-daemon unavailable"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            RowLayout {
                visible: root.hasProfiles
                spacing: 4
                Repeater {
                    model: root.availableProfiles
                    delegate: Rectangle {
                        required property string modelData
                        readonly property bool sel: root.activeProfile === modelData
                        readonly property string label: modelData === "power-saver" ? "Power Saver"
                            : (modelData === "performance" ? "Performance"
                                : (modelData === "balanced" ? "Balanced" : modelData))
                        Layout.preferredHeight: 28
                        Layout.preferredWidth: ppTxt.implicitWidth + 18
                        radius: 14
                        color: sel ? Theme.primary : (ppBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Text {
                            id: ppTxt
                            anchors.centerIn: parent
                            text: parent.label
                            color: parent.sel ? Theme.fgPrimary : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: parent.sel ? Font.DemiBold : Font.Medium
                        }
                        MouseArea {
                            id: ppBtnM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Core.playSound("tileClick", 0);
                                Core.dispatch("power.setProfile", { profile: modelData });
                            }
                        }
                    }
                }
            }
        }
    }

    SettingCard {
        ColumnLayout {
            visible: root.hasBattery
            Layout.fillWidth: true
            spacing: 12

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
        }

        RowLayout {
            id: lockRow
            Layout.fillWidth: true
            spacing: 6
            readonly property var presets: [{ l: "Off", v: 0 }, { l: "2m", v: 120 }, { l: "5m", v: 300 }, { l: "10m", v: 600 }, { l: "15m", v: 900 }]
            readonly property bool isCustom: root.lockSec > 0 && presets.every(p => p.v !== root.lockSec)

            Text { text: "Auto-lock after"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12 }
            Item { Layout.fillWidth: true }
            Repeater {
                model: lockRow.presets
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.lockSec === modelData.v
                    Layout.preferredHeight: 26; Layout.preferredWidth: lt.implicitWidth + 14; radius: 13
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text { id: lt; anchors.centerIn: parent; text: modelData.l; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { idleLockSec: modelData.v }) }
                }
            }
            Rectangle {
                Layout.preferredWidth: 50
                Layout.preferredHeight: 26
                radius: 13
                color: lockRow.isCustom ? Theme.primaryContainer : (lockCustomEdit.activeFocus ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                border.width: (lockCustomEdit.activeFocus || lockRow.isCustom) ? 1.5 : 1
                border.color: (lockCustomEdit.activeFocus || lockRow.isCustom) ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.45)
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Row {
                    anchors.centerIn: parent
                    spacing: 1
                    TextInput {
                        id: lockCustomEdit
                        width: 24
                        horizontalAlignment: TextInput.AlignRight
                        text: root.lockSec > 0 ? String(Math.round(root.lockSec / 60)) : ""
                        color: lockRow.isCustom ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                        maximumLength: 3
                        selectByMouse: true
                        validator: IntValidator { bottom: 1; top: 240 }
                        onEditingFinished: {
                            const n = parseInt(text, 10);
                            if (!isNaN(n) && n >= 1 && n <= 240) {
                                Core.dispatch("config.set", { idleLockSec: n * 60 });
                            }
                        }
                        Keys.onReturnPressed: { focus = false; editingFinished(); }
                    }
                    Text {
                        text: "m"
                        color: lockRow.isCustom ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                    }
                }
            }
        }

        RowLayout {
            id: graceRow
            visible: root.lockSec > 0
            Layout.fillWidth: true
            spacing: 6
            opacity: root.experimentalLock ? 0.55 : 1.0
            readonly property var presets: [{ l: "Off", v: 0 }, { l: "3s", v: 3 }, { l: "5s", v: 5 }, { l: "10s", v: 10 }]

            ColumnLayout {
                spacing: 0
                Text { text: "Auto-lock grace period"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12 }
                Text {
                    visible: root.experimentalLock
                    text: "Not used by experimental session lock"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
            }
            Item { Layout.fillWidth: true }
            Repeater {
                model: graceRow.presets
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.lockGraceSec === modelData.v
                    Layout.preferredHeight: 26; Layout.preferredWidth: gt.implicitWidth + 14; radius: 13
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text { id: gt; anchors.centerIn: parent; text: modelData.l; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; enabled: !root.experimentalLock; cursorShape: root.experimentalLock ? Qt.ArrowCursor : Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { idleLockGraceSec: modelData.v }) }
                }
            }
        }

        RowLayout {
            id: suspendRow
            Layout.fillWidth: true
            spacing: 6
            readonly property var presets: [{ l: "Off", v: 0 }, { l: "5m", v: 300 }, { l: "15m", v: 900 }, { l: "30m", v: 1800 }, { l: "1h", v: 3600 }]
            readonly property bool isCustom: root.suspendSec > 0 && presets.every(p => p.v !== root.suspendSec)

            Text { text: "Auto-suspend after"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12 }
            Item { Layout.fillWidth: true }
            Repeater {
                model: suspendRow.presets
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.suspendSec === modelData.v
                    Layout.preferredHeight: 26; Layout.preferredWidth: st.implicitWidth + 14; radius: 13
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text { id: st; anchors.centerIn: parent; text: modelData.l; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { idleSuspendSec: modelData.v }) }
                }
            }
            Rectangle {
                Layout.preferredWidth: 50
                Layout.preferredHeight: 26
                radius: 13
                color: suspendRow.isCustom ? Theme.primaryContainer : (suspendCustomEdit.activeFocus ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                border.width: (suspendCustomEdit.activeFocus || suspendRow.isCustom) ? 1.5 : 1
                border.color: (suspendCustomEdit.activeFocus || suspendRow.isCustom) ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.45)
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Row {
                    anchors.centerIn: parent
                    spacing: 1
                    TextInput {
                        id: suspendCustomEdit
                        width: 24
                        horizontalAlignment: TextInput.AlignRight
                        text: root.suspendSec > 0 ? String(Math.round(root.suspendSec / 60)) : ""
                        color: suspendRow.isCustom ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                        maximumLength: 3
                        selectByMouse: true
                        validator: IntValidator { bottom: 1; top: 240 }
                        onEditingFinished: {
                            const n = parseInt(text, 10);
                            if (!isNaN(n) && n >= 1 && n <= 240) {
                                Core.dispatch("config.set", { idleSuspendSec: n * 60 });
                            }
                        }
                        Keys.onReturnPressed: { focus = false; editingFinished(); }
                    }
                    Text {
                        text: "m"
                        color: suspendRow.isCustom ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Secondary monitors on lock"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Text {
                    text: "What to show on secondary screens while locked"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Repeater {
                model: [
                    { l: "Clock", v: "clock" },
                    { l: "Wallpaper", v: "wallpaper" },
                    { l: "Full", v: "mirror" },
                    { l: "Black", v: "black" }
                ]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.secondaryLockDisplay === modelData.v
                    Layout.preferredHeight: 26; Layout.preferredWidth: sldTxt.implicitWidth + 14; radius: 13
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text {
                        id: sldTxt
                        anchors.centerIn: parent
                        text: modelData.l
                        color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: sel ? Font.DemiBold : Font.Medium
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("config.set", { secondaryLockDisplay: modelData.v })
                    }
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
                    text: "Require password on lock screen"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "When off, the lock screen acts as a curtain and unlocks immediately on Enter, Space, or click."
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            TogglePill {
                checked: root.lockRequirePassword
                onToggled: Core.dispatch("config.set", { lockRequirePassword: !root.lockRequirePassword })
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
                    text: "Use the compositor-enforced ext-session-lock-v1 protocol instead of the Qt/QML overlay lock. More secure against input leaks, but if the locker crashes or disconnects the compositor may remain on a blank screen."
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
