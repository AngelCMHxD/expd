import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property var snd: Core.sounds || ({})
    readonly property bool enabledVal: Boolean(cfg.soundsEnabled)
    readonly property real volumeVal: cfg.soundsVolume !== undefined ? Number(cfg.soundsVolume) : 0.45
    readonly property string profileVal: String(cfg.soundsProfile || "tactile")
    readonly property bool muteFullscreen: cfg.soundsMuteFullscreen !== undefined ? Boolean(cfg.soundsMuteFullscreen) : true
    readonly property bool muteDnd: cfg.soundsMuteDnd !== undefined ? Boolean(cfg.soundsMuteDnd) : true
    readonly property var eventsMap: cfg.soundsEvents || ({})
    readonly property bool evdevDenied: Boolean(snd.evdevPermissionDenied)
    readonly property int evdevCount: Number(snd.evdevDeviceCount || 0)
    readonly property var customPacks: snd.customPacks || []
    property bool cmdCopied: false

    Timer {
        id: copiedReset
        interval: 1600
        onTriggered: root.cmdCopied = false
    }

    function eventOn(key) {
        return eventsMap[key] !== undefined ? Boolean(eventsMap[key]) : true;
    }

    readonly property var builtInProfiles: [
        { id: "tactile",    label: "Tactile",    desc: "Warm polished wood & soft resonant body" },
        { id: "expressive", label: "Expressive", desc: "Crystalline glass harmonics & M3E chimes" },
        { id: "minimal",    label: "Minimal",    desc: "Ultra-subtle low-profile micro-taps" },
        { id: "mechanical", label: "Mechanical", desc: "Deep PBT key thock & crisp tactile detents" }
    ]

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        property bool enabledPill: true
        signal toggled()
        Layout.preferredWidth: 46
        Layout.preferredHeight: 26
        radius: 13
        opacity: enabledPill ? 1.0 : 0.45
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }
        Rectangle {
            width: 20; height: 20; radius: 10; y: 3
            x: tp.checked ? 23 : 3
            color: tp.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
        }
        MouseArea {
            anchors.fill: parent
            enabled: tp.enabledPill
            cursorShape: tp.enabledPill ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: tp.toggled()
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
            text: "Shell Sounds"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Real-time procedural DSP audio feedback and smooth wood-surface cursor glide"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    // Evdev permission banner
    Rectangle {
        visible: root.evdevDenied
        Layout.fillWidth: true
        implicitHeight: permCol.implicitHeight + 24
        radius: 18
        color: Theme.alpha(Theme.primaryContainer, 0.42)
        border.width: 1
        border.color: Theme.alpha(Theme.primary, 0.4)

        ColumnLayout {
            id: permCol
            anchors.fill: parent
            anchors.margins: 12
            spacing: 8

            Text {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: "Global keyboard & mouse sounds require read access to /dev/input/event*. Shell UI sounds still work normally."
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 30
                    radius: 10
                    color: Theme.surfaceContainer
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.leftMargin: 10
                        text: "sudo usermod -aG input $USER"
                        color: Theme.primary
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                    }
                }

                Rectangle {
                    Layout.preferredHeight: 30
                    Layout.preferredWidth: cpyLbl.implicitWidth + 20
                    radius: 15
                    color: root.cmdCopied ? Theme.primary : Theme.surfaceContainerHigh
                    Text {
                        id: cpyLbl
                        anchors.centerIn: parent
                        text: root.cmdCopied ? "Copied" : "Copy command"
                        color: root.cmdCopied ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Core.copyToClipboard("sudo usermod -aG input $USER");
                            root.cmdCopied = true;
                            copiedReset.restart();
                            Core.playSound("settingsButton", 0);
                        }
                    }
                }
            }

            Text {
                text: "Log out and back in after running this command so the new group membership takes effect."
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
            }
        }
    }

    // Master enable + volume
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Enable Shell Sounds"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: root.enabledVal
                        ? ("PipeWire RT stream active" + (root.evdevCount > 0 ? (" · " + root.evdevCount + " input device(s)") : ""))
                        : "Stream closed when off (0% CPU, zero PipeWire footprint)"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.enabledVal
                onToggled: {
                    const next = !root.enabledVal;
                    Core.dispatch("sound.setEnabled", { enabled: next });
                    if (next) Core.playSound("toggleSwitch", 1.0);
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "Effect volume"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            Item { Layout.fillWidth: true }
            Text { text: Math.round(root.volumeVal * 100) + "%"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 12; font.weight: Font.DemiBold }
        }

        M3ESlider {
            Layout.fillWidth: true
            from: 0.0
            to: 1.0
            stepSize: 0.01
            value: root.volumeVal
            onMoved: Core.dispatch("sound.setVolume", { volume: value })
        }

        // Quick live preview strip
        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "Preview"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [
                    { label: "Click",  ev: "mouseClick",   val: 1.0 },
                    { label: "Key",    ev: "keyPress",     val: 0.0 },
                    { label: "Panel",  ev: "panelExpand",  val: 0.0 },
                    { label: "Tile",   ev: "tileClick",    val: 0.0 },
                    { label: "Toggle", ev: "toggleSwitch", val: 1.0 }
                ]
                delegate: Rectangle {
                    id: prevBtn
                    required property var modelData
                    Layout.preferredHeight: 26
                    Layout.preferredWidth: prevLbl.implicitWidth + 16
                    radius: 13
                    opacity: root.enabledVal ? 1.0 : 0.45
                    color: prevM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text {
                        id: prevLbl
                        anchors.centerIn: parent
                        text: prevBtn.modelData.label
                        color: prevM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.Medium
                    }
                    MouseArea {
                        id: prevM
                        anchors.fill: parent
                        enabled: root.enabledVal
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.playSound(prevBtn.modelData.ev, prevBtn.modelData.val)
                    }
                }
            }
        }
    }

    // Sound profile & custom packs
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text { text: "Sound profile"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
                Text { text: "Built-in DSP synthesizers or custom packs from ~/.config/expd/sounds/<pack>/"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: refLbl.implicitWidth + 18
                radius: 14
                color: refM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text { id: refLbl; anchors.centerIn: parent; text: "Rescan packs"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium }
                MouseArea {
                    id: refM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        Core.dispatch("sound.refreshPacks", {});
                        Core.playSound("settingsButton", 0);
                    }
                }
            }
        }

        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: 8
            rowSpacing: 8

            Repeater {
                model: root.builtInProfiles
                delegate: Rectangle {
                    id: pCard
                    required property var modelData
                    readonly property bool sel: root.profileVal === modelData.id
                    Layout.fillWidth: true
                    Layout.preferredHeight: 58
                    radius: sel ? 16 : 12
                    color: sel
                        ? Theme.primaryContainer
                        : (pCardM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    border.width: sel ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.45)
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on radius { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 10
                        spacing: 2
                        Text {
                            text: pCard.modelData.label
                            color: pCard.sel ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: pCard.modelData.desc
                            color: pCard.sel ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }
                    }

                    MouseArea {
                        id: pCardM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Core.dispatch("sound.setProfile", { profile: pCard.modelData.id });
                            Core.playSound("tileClick", 0);
                        }
                    }
                }
            }
        }

        Flow {
            visible: root.customPacks.length > 0
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: root.customPacks
                delegate: Rectangle {
                    id: cpPill
                    required property string modelData
                    readonly property bool sel: root.profileVal === modelData
                    height: 30
                    width: cpTxt.implicitWidth + 22
                    radius: 15
                    color: sel ? Theme.primary : Theme.surfaceContainerHigh
                    Text {
                        id: cpTxt
                        anchors.centerIn: parent
                        text: "★ " + cpPill.modelData
                        color: cpPill.sel ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Core.dispatch("sound.setProfile", { profile: cpPill.modelData });
                            Core.playSound("tileClick", 0);
                        }
                    }
                }
            }
        }
    }

    // Individual Categories Card
    SettingCard {
        Text {
            text: "Sound categories"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        Repeater {
            model: [
                { key: "mouseClick",      label: "Mouse clicks",       desc: "Global pointer click down & subtle release via evdev" },
                { key: "keyPress",        label: "Keyboard typing",    desc: "Global key taps with distinct Space/Enter and Backspace/Esc tones" },
                { key: "mouseMove",       label: "Wood cursor glide",  desc: "Continuous velocity-modulated smooth wooden desk surface sound" },
                { key: "panels",          label: "Panels & overlays",  desc: "Soft ascending/descending whoosh for Quick Settings, Calendar, Dock, Launcher" },
                { key: "tiles",           label: "Tiles & icons",      desc: "Tactile click for Quick Settings tiles, calendar days, dock & launcher items" },
                { key: "sliders",         label: "Sliders",            desc: "Rate-limited pitch-mapped ticks when dragging volume, brightness & settings sliders" },
                { key: "toggles",         label: "Toggles & switches", desc: "Two-note ascending ON / descending OFF micro-chime" },
                { key: "settingsButtons", label: "Settings buttons",   desc: "Subtle confirmation tap on Settings tabs, presets, and action buttons" }
            ]

            delegate: RowLayout {
                id: sEvRow
                required property var modelData
                readonly property bool isOn: root.eventOn(modelData.key)
                Layout.fillWidth: true
                spacing: 12

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text {
                        text: sEvRow.modelData.label
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }
                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: sEvRow.modelData.desc
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                    }
                }

                TogglePill {
                    checked: sEvRow.isOn
                    onToggled: {
                        const next = !sEvRow.isOn;
                        Core.dispatch("sound.setEventEnabled", { event: sEvRow.modelData.key, enabled: next });
                        Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                    }
                }
            }
        }
    }

    // Smart muting
    SettingCard {
        Text {
            text: "Smart muting"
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
                Text { text: "Mute in fullscreen"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: "Automatically silence UI and input sounds during fullscreen games or videos"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.muteFullscreen
                onToggled: {
                    const next = !root.muteFullscreen;
                    Core.dispatch("sound.setMuteOptions", { muteInFullscreen: next });
                    Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text { text: "Mute in Do Not Disturb"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: "Automatically pause shell sounds while Do Not Disturb is active"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.muteDnd
                onToggled: {
                    const next = !root.muteDnd;
                    Core.dispatch("sound.setMuteOptions", { muteInDnd: next });
                    Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                }
            }
        }
    }
}
