import QtQuick
import QtQuick.Layouts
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
    readonly property var tuningMap: cfg.soundsTuning || ({})
    readonly property real glideRoughness: cfg.soundsGlideRoughness !== undefined ? Number(cfg.soundsGlideRoughness) : 1.0
    readonly property bool isGlideCustom: Math.abs(glideRoughness - 1.0) > 0.015
    readonly property var scrollCfg: cfg.soundsScroll || ({})
    readonly property string scrollStyle: (scrollCfg.style !== undefined && String(scrollCfg.style).length > 0) ? String(scrollCfg.style) : "ratchet"
    readonly property real scrollClickiness: scrollCfg.clickiness !== undefined ? Number(scrollCfg.clickiness) : 0.78
    readonly property real scrollDecay: scrollCfg.decay !== undefined ? Number(scrollCfg.decay) : 0.22
    readonly property real scrollDirPitch: scrollCfg.directionPitch !== undefined ? Number(scrollCfg.directionPitch) : 0.35
    readonly property real scrollSpeedAccent: scrollCfg.speedAccent !== undefined ? Number(scrollCfg.speedAccent) : 0.45
    readonly property bool scrollHorizontal: scrollCfg.horizontal !== undefined ? Boolean(scrollCfg.horizontal) : true
    readonly property bool isScrollCustom: scrollStyle !== "ratchet"
        || Math.abs(scrollClickiness - 0.78) > 0.015
        || Math.abs(scrollDecay - 0.22) > 0.015
        || Math.abs(scrollDirPitch - 0.35) > 0.015
        || Math.abs(scrollSpeedAccent - 0.45) > 0.015
        || !scrollHorizontal
    readonly property bool evdevDenied: Boolean(snd.evdevPermissionDenied)
    readonly property int evdevCount: Number(snd.evdevDeviceCount || 0)
    readonly property bool inputGroupConfigured: Boolean(snd.inputGroupConfigured)
    readonly property bool inputGroupGranting: Boolean(snd.inputGroupGranting)
    readonly property string inputGroupError: String(snd.inputGroupError || "")
    readonly property var customPacks: snd.customPacks || []
    property double _lastPreviewMs: 0
    property bool _scrollDirPreviewUp: true
    property int _scrollSpinStep: 0

    Timer {
        id: scrollSpinTimer
        interval: 34
        repeat: true
        onTriggered: {
            const s = root._scrollSpinStep;
            if (s >= 6) {
                stop();
                return;
            }
            const spd = Math.min(1.0, 0.2 + s * 0.16);
            Core.playSound("scrollWheel", 1.0 + spd);
            root._scrollSpinStep = s + 1;
        }
    }

    function previewScrollSpin() {
        if (!enabledVal) return;
        _scrollSpinStep = 1;
        Core.playSound("scrollWheel", 1.15);
        scrollSpinTimer.restart();
    }

    function eventOn(key) {
        return eventsMap[key] !== undefined ? Boolean(eventsMap[key]) : true;
    }

    function eventVol(key) {
        const t = tuningMap[key];
        return (t && t.volume !== undefined) ? Number(t.volume) : 1.0;
    }

    function eventPitch(key) {
        const t = tuningMap[key];
        return (t && t.pitch !== undefined) ? Number(t.pitch) : 1.0;
    }

    function pitchToSemitones(pitch) {
        const p = Math.max(0.5, Math.min(2.0, Number(pitch || 1.0)));
        return Math.round((12.0 * Math.log(p) / Math.LN2) * 2.0) / 2.0;
    }

    function semitonesToPitch(st) {
        return Math.pow(2.0, Number(st) / 12.0);
    }

    function formatSemitones(st) {
        const r = Math.round(st * 10) / 10;
        if (Math.abs(r) < 0.05) return "0 st";
        return (r > 0 ? "+" : "") + r + " st";
    }

    function isTuned(key) {
        if (key === "scrollWheel" && isScrollCustom) return true;
        if (key === "mouseMove" && isGlideCustom) return true;
        return Math.abs(eventVol(key) - 1.0) > 0.015 || Math.abs(eventPitch(key) - 1.0) > 0.015;
    }

    readonly property bool anyTuned: {
        const keys = ["mouseClick", "keyPress", "mouseMove", "scrollWheel", "panels", "tiles", "sliders", "toggles", "settingsButtons", "hover"];
        for (let i = 0; i < keys.length; i++) {
            if (isTuned(keys[i])) return true;
        }
        return false;
    }

    function previewThrottled(previewEv, pval) {
        if (!previewEv || !enabledVal) return;
        const now = Date.now();
        if (now - _lastPreviewMs < 110) return;
        _lastPreviewMs = now;
        Core.playSound(previewEv, pval);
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
        implicitHeight: permRow.implicitHeight + 24
        radius: 18
        color: Theme.alpha(Theme.primaryContainer, 0.42)
        border.width: 1
        border.color: Theme.alpha(Theme.primary, 0.4)

        RowLayout {
            id: permRow
            anchors.fill: parent
            anchors.margins: 12
            spacing: 12

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: root.inputGroupConfigured
                        ? "Added to the input group. Log out and back in for global keyboard & mouse sounds to take effect."
                        : "Global keyboard & mouse sounds require read access to /dev/input/event* (input group). Shell UI sounds still work normally."
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                }

                Text {
                    Layout.fillWidth: true
                    visible: !root.inputGroupConfigured && root.inputGroupError.length > 0
                    wrapMode: Text.WordWrap
                    text: root.inputGroupError
                    color: Theme.error
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
            }

            Rectangle {
                Layout.preferredHeight: 32
                Layout.preferredWidth: permBtnRow.implicitWidth + 22
                radius: 16
                color: root.inputGroupGranting
                    ? Theme.surfaceContainerHighest
                    : (permBtnM.containsMouse ? Qt.lighter(Theme.primary, 1.06) : Theme.primary)
                scale: (!root.inputGroupGranting && permBtnM.pressed) ? 0.96 : 1.0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                RowLayout {
                    id: permBtnRow
                    anchors.centerIn: parent
                    spacing: 6

                    Canvas {
                        id: permSpin
                        visible: root.inputGroupGranting
                        Layout.preferredWidth: 13
                        Layout.preferredHeight: 13
                        property color col: Theme.primary
                        onColChanged: requestPaint()
                        onVisibleChanged: if (visible) requestPaint()
                        Component.onCompleted: requestPaint()
                        onPaint: {
                            const ctx = getContext("2d");
                            ctx.clearRect(0, 0, width, height);
                            ctx.strokeStyle = col;
                            ctx.lineWidth = 1.8;
                            ctx.lineCap = "round";
                            ctx.beginPath();
                            ctx.arc(width / 2, height / 2, 4.5, 0, Math.PI * 1.45, false);
                            ctx.stroke();
                        }
                        RotationAnimation on rotation {
                            from: 0; to: 360; duration: 850
                            loops: Animation.Infinite
                            running: permSpin.visible
                        }
                    }

                    Text {
                        text: root.inputGroupGranting
                            ? "Configuring…"
                            : (root.inputGroupConfigured ? "Log out" : "Configure")
                        color: root.inputGroupGranting ? Theme.fgSurface : Theme.fgPrimary
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                }

                MouseArea {
                    id: permBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: !root.inputGroupGranting
                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        if (root.inputGroupConfigured) {
                            Core.dispatch("session.logout", {});
                        } else {
                            Core.dispatch("sounds.grantInputAccess", {});
                        }
                    }
                }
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
                onToggled: Core.dispatch("sound.setEnabled", { enabled: !root.enabledVal })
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
                    { label: "Scroll", ev: "scrollWheel",  val: 1.0 },
                    { label: "Panel",  ev: "panelExpand",  val: 0.0 },
                    { label: "Tile",   ev: "tileClick",    val: 0.0 },
                    { label: "Toggle", ev: "toggleSwitch", val: 1.0 },
                    { label: "Hover",  ev: "hover",        val: 0.0 }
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
                        onEntered: Core.playSound("hover", 0)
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
                Text { text: "Presets shape acoustic character; per-sound sliders fine-tune volume & pitch on top. Custom packs: ~/.config/expd/sounds/<pack>/"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; wrapMode: Text.WordWrap; Layout.fillWidth: true }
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
                    onEntered: Core.playSound("hover", 0)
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
                        onEntered: Core.playSound("hover", 0)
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

    // Individual Categories Card (with per-sound volume & pitch sliders)
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Sound categories & tuning"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }
                Text {
                    text: "Relative offsets applied over the active profile — pitch shifts tone & timbre (e.g. Tuku ↔ Tiki)"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                visible: root.anyTuned
                Layout.preferredHeight: 28
                Layout.preferredWidth: rstAllLbl.implicitWidth + 18
                radius: 14
                color: rstAllSetM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text {
                    id: rstAllLbl
                    anchors.centerIn: parent
                    text: "Reset all tuning"
                    color: rstAllSetM.containsMouse ? Theme.fgPrimaryContainer : Theme.primary
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: rstAllSetM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        Core.dispatch("sound.resetEventTuning", {});
                        Core.playSound("settingsButton", 0);
                    }
                }
            }
        }

        Repeater {
            model: [
                { key: "mouseClick",      label: "Mouse clicks",       desc: "Global pointer click down & subtle release via evdev", preview: "mouseClick",     pval: 1.0, lowHint: "Deep",   highHint: "Crisp" },
                { key: "keyPress",        label: "Keyboard typing",    desc: "Global key taps — slide pitch down for Tuku, up for Tiki", preview: "keyPress",  pval: 0.0, lowHint: "Tuku",   highHint: "Tiki" },
                { key: "mouseMove",       label: "Wood cursor glide",  desc: "Continuous velocity-modulated smooth wooden desk surface", preview: "",          pval: 0.0, lowHint: "Walnut", highHint: "Maple" },
                { key: "scrollWheel",     label: "Scroll wheel",       desc: "Global clicky mechanical wheel notches via evdev (supports hi-res & tilt)", preview: "scrollWheel", pval: 1.0, lowHint: "Deep", highHint: "Sharp" },
                { key: "panels",          label: "Panels & overlays",  desc: "Soft ascending/descending whoosh for shades, dock & launcher", preview: "panelExpand", pval: 0.0, lowHint: "Deep", highHint: "Airy" },
                { key: "tiles",           label: "Tiles & icons",      desc: "Tactile click for Quick Settings tiles, calendar, dock & launcher", preview: "tileClick", pval: 0.0, lowHint: "Warm", highHint: "Bright" },
                { key: "sliders",         label: "Sliders",            desc: "Rate-limited pitch-mapped ticks when dragging sliders", preview: "sliderDrag",    pval: 0.6, lowHint: "Low",    highHint: "High" },
                { key: "toggles",         label: "Toggles & switches", desc: "Two-note ascending ON / descending OFF micro-chime", preview: "toggleSwitch",     pval: 1.0, lowHint: "Low",    highHint: "High" },
                { key: "settingsButtons", label: "Settings buttons",   desc: "Subtle confirmation tap on Settings tabs, presets & buttons", preview: "settingsButton", pval: 0.0, lowHint: "Warm", highHint: "Crisp" },
                { key: "hover",           label: "Hover ticks",        desc: "Feather-light micro-tick when gliding across tiles, days & buttons", preview: "hover", pval: 0.0, lowHint: "Soft", highHint: "Crisp" }
            ]

            delegate: Rectangle {
                id: sEvCard
                required property var modelData
                readonly property bool isOn: root.eventOn(modelData.key)
                readonly property real evVol: root.eventVol(modelData.key)
                readonly property real evPitch: root.eventPitch(modelData.key)
                readonly property real evSt: root.pitchToSemitones(evPitch)
                readonly property bool tuned: root.isTuned(modelData.key)

                Layout.fillWidth: true
                implicitHeight: sEvCardCol.implicitHeight + 20
                radius: 14
                color: Theme.surfaceContainer
                border.width: tuned ? 1 : 0
                border.color: Theme.alpha(Theme.primary, 0.35)

                ColumnLayout {
                    id: sEvCardCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 10
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text {
                                text: sEvCard.modelData.label
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.Medium
                            }
                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: sEvCard.modelData.desc
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                            }
                        }

                        Rectangle {
                            visible: sEvCard.modelData.preview.length > 0
                            Layout.preferredHeight: 24
                            Layout.preferredWidth: sTestTxt.implicitWidth + 14
                            radius: 12
                            opacity: (root.enabledVal && sEvCard.isOn) ? 1.0 : 0.42
                            color: sTestM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                            Text {
                                id: sTestTxt
                                anchors.centerIn: parent
                                text: "Test"
                                color: sTestM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                            MouseArea {
                                id: sTestM
                                anchors.fill: parent
                                enabled: root.enabledVal && sEvCard.isOn
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: Core.playSound("hover", 0)
                                onClicked: Core.playSound(sEvCard.modelData.preview, sEvCard.modelData.pval)
                            }
                        }

                        Rectangle {
                            visible: sEvCard.tuned
                            Layout.preferredHeight: 24
                            Layout.preferredWidth: sRstTxt.implicitWidth + 14
                            radius: 12
                            color: sRstM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                            Text {
                                id: sRstTxt
                                anchors.centerIn: parent
                                text: "Reset"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                            MouseArea {
                                id: sRstM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    Core.dispatch("sound.resetEventTuning", { event: sEvCard.modelData.key });
                                    if (sEvCard.modelData.preview.length > 0) {
                                        Core.playSound(sEvCard.modelData.preview, sEvCard.modelData.pval);
                                    }
                                }
                            }
                        }

                        TogglePill {
                            checked: sEvCard.isOn
                            onToggled: Core.dispatch("sound.setEventEnabled", { event: sEvCard.modelData.key, enabled: !sEvCard.isOn })
                        }
                    }

                    // Side-by-side Volume + Pitch sliders
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 14
                        opacity: sEvCard.isOn ? 1.0 : 0.42
                        enabled: sEvCard.isOn

                        // Individual Volume
                        ColumnLayout {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            spacing: 2

                            RowLayout {
                                Layout.fillWidth: true
                                Text { text: "Volume"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10 }
                                Item { Layout.fillWidth: true }
                                Text {
                                    text: Math.round(sEvCard.evVol * 100) + "%"
                                    color: Math.abs(sEvCard.evVol - 1.0) > 0.015 ? Theme.primary : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 10
                                    font.weight: Font.DemiBold
                                }
                            }

                            M3ESlider {
                                id: evVolSlider
                                Layout.fillWidth: true
                                Layout.preferredHeight: 22
                                from: 0.0
                                to: 1.5
                                stepSize: 0.05
                                value: sEvCard.evVol
                                playDragSound: false
                                onMoved: {
                                    Core.dispatch("sound.setEventTuning", { event: sEvCard.modelData.key, volume: value });
                                    root.previewThrottled(sEvCard.modelData.preview, sEvCard.modelData.pval);
                                }
                                Binding {
                                    target: evVolSlider
                                    property: "value"
                                    value: sEvCard.evVol
                                    when: !evVolSlider.pressed
                                }
                            }
                        }

                        // Individual Pitch
                        ColumnLayout {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            spacing: 2

                            RowLayout {
                                Layout.fillWidth: true
                                Text {
                                    text: "Pitch (" + sEvCard.modelData.lowHint + " ↔ " + sEvCard.modelData.highHint + ")"
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 10
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: root.formatSemitones(sEvCard.evSt)
                                    color: Math.abs(sEvCard.evPitch - 1.0) > 0.015 ? Theme.primary : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 10
                                    font.weight: Font.DemiBold
                                }
                            }

                            M3ESlider {
                                id: evPitchSlider
                                Layout.fillWidth: true
                                Layout.preferredHeight: 22
                                from: -12.0
                                to: 12.0
                                stepSize: 0.5
                                value: sEvCard.evSt
                                playDragSound: false
                                onMoved: {
                                    Core.dispatch("sound.setEventTuning", {
                                        event: sEvCard.modelData.key,
                                        pitch: root.semitonesToPitch(value)
                                    });
                                    root.previewThrottled(sEvCard.modelData.preview, sEvCard.modelData.pval);
                                }
                                Binding {
                                    target: evPitchSlider
                                    property: "value"
                                    value: sEvCard.evSt
                                    when: !evPitchSlider.pressed
                                }
                            }
                        }
                    }

                    // Wood cursor glide surface roughness slider (0% Smooth .. 100% Textured)
                    ColumnLayout {
                        visible: sEvCard.modelData.key === "mouseMove"
                        Layout.fillWidth: true
                        Layout.topMargin: 2
                        spacing: 2
                        opacity: sEvCard.isOn ? 1.0 : 0.42
                        enabled: sEvCard.isOn

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                text: "Surface roughness (Smooth ↔ Textured)"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                text: Math.round(root.glideRoughness * 100) + "%"
                                color: root.isGlideCustom ? Theme.primary : Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                        }

                        M3ESlider {
                            id: glideRoughSlider
                            Layout.fillWidth: true
                            Layout.preferredHeight: 22
                            from: 0.0
                            to: 1.0
                            stepSize: 0.05
                            value: root.glideRoughness
                            playDragSound: false
                            onMoved: Core.dispatch("sound.setGlideRoughness", { roughness: value })
                            Binding {
                                target: glideRoughSlider
                                property: "value"
                                value: root.glideRoughness
                                when: !glideRoughSlider.pressed
                            }
                        }
                    }

                    // Extended mechanical scroll-wheel configurator
                    ColumnLayout {
                        visible: sEvCard.modelData.key === "scrollWheel"
                        Layout.fillWidth: true
                        Layout.topMargin: 2
                        spacing: 10
                        opacity: sEvCard.isOn ? 1.0 : 0.42
                        enabled: sEvCard.isOn

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: Theme.alpha(Theme.outlineVariant, 0.28)
                        }

                        // Wheel mechanism style selector
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 6
                            Text {
                                text: "Wheel mechanism"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                            GridLayout {
                                Layout.fillWidth: true
                                columns: 4
                                columnSpacing: 6
                                rowSpacing: 6
                                Repeater {
                                    model: [
                                        { id: "ratchet", label: "Ratchet", desc: "Sharp wheel click" },
                                        { id: "crown",   label: "Crown",   desc: "Watch-crown tick" },
                                        { id: "detent",  label: "Detent",  desc: "Heavy tactile notch" },
                                        { id: "crisp",   label: "Crisp",   desc: "Dry micro-snap" }
                                    ]
                                    delegate: Rectangle {
                                        id: scrStyleCard
                                        required property var modelData
                                        readonly property bool sel: root.scrollStyle === modelData.id
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 44
                                        radius: sel ? 12 : 10
                                        color: sel
                                            ? Theme.primaryContainer
                                            : (scrStyleM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                                        border.width: sel ? 1 : 0
                                        border.color: Theme.alpha(Theme.primary, 0.45)
                                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                                        ColumnLayout {
                                            anchors.fill: parent
                                            anchors.margins: 7
                                            spacing: 1
                                            Text {
                                                text: scrStyleCard.modelData.label
                                                color: scrStyleCard.sel ? Theme.fgPrimaryContainer : Theme.fgSurface
                                                font.family: Theme.fontSans
                                                font.pixelSize: 11
                                                font.weight: Font.DemiBold
                                            }
                                            Text {
                                                Layout.fillWidth: true
                                                elide: Text.ElideRight
                                                text: scrStyleCard.modelData.desc
                                                color: scrStyleCard.sel ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                                                font.family: Theme.fontSans
                                                font.pixelSize: 9
                                            }
                                        }
                                        MouseArea {
                                            id: scrStyleM
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onEntered: Core.playSound("hover", 0)
                                            onClicked: {
                                                Core.dispatch("sound.setScrollOptions", { style: scrStyleCard.modelData.id });
                                                Core.playSound("scrollWheel", 1.0);
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // 2x2 grid: Clickiness, Decay, Direction pitch, Speed accent
                        GridLayout {
                            Layout.fillWidth: true
                            columns: 2
                            columnSpacing: 14
                            rowSpacing: 8

                            // Clickiness
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                spacing: 2
                                RowLayout {
                                    Layout.fillWidth: true
                                    Text { text: "Clickiness (Soft ↔ Razor)"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10; elide: Text.ElideRight; Layout.fillWidth: true }
                                    Text {
                                        text: Math.round(root.scrollClickiness * 100) + "%"
                                        color: Math.abs(root.scrollClickiness - 0.78) > 0.015 ? Theme.primary : Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 10
                                        font.weight: Font.DemiBold
                                    }
                                }
                                M3ESlider {
                                    id: scrClickSlider
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 22
                                    from: 0.0; to: 1.0; stepSize: 0.05
                                    value: root.scrollClickiness
                                    playDragSound: false
                                    onMoved: {
                                        Core.dispatch("sound.setScrollOptions", { clickiness: value });
                                        root.previewThrottled("scrollWheel", 1.0);
                                    }
                                    Binding {
                                        target: scrClickSlider
                                        property: "value"
                                        value: root.scrollClickiness
                                        when: !scrClickSlider.pressed
                                    }
                                }
                            }

                            // Decay
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                spacing: 2
                                RowLayout {
                                    Layout.fillWidth: true
                                    Text { text: "Decay (Dry ↔ Resonant)"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10; elide: Text.ElideRight; Layout.fillWidth: true }
                                    Text {
                                        text: Math.round(root.scrollDecay * 100) + "%"
                                        color: Math.abs(root.scrollDecay - 0.22) > 0.015 ? Theme.primary : Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 10
                                        font.weight: Font.DemiBold
                                    }
                                }
                                M3ESlider {
                                    id: scrDecaySlider
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 22
                                    from: 0.0; to: 1.0; stepSize: 0.05
                                    value: root.scrollDecay
                                    playDragSound: false
                                    onMoved: {
                                        Core.dispatch("sound.setScrollOptions", { decay: value });
                                        root.previewThrottled("scrollWheel", 1.0);
                                    }
                                    Binding {
                                        target: scrDecaySlider
                                        property: "value"
                                        value: root.scrollDecay
                                        when: !scrDecaySlider.pressed
                                    }
                                }
                            }

                            // Direction pitch separation
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                spacing: 2
                                RowLayout {
                                    Layout.fillWidth: true
                                    Text { text: "Up / down pitch (Uniform ↔ ↑↓)"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10; elide: Text.ElideRight; Layout.fillWidth: true }
                                    Text {
                                        text: Math.round(root.scrollDirPitch * 100) + "%"
                                        color: Math.abs(root.scrollDirPitch - 0.35) > 0.015 ? Theme.primary : Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 10
                                        font.weight: Font.DemiBold
                                    }
                                }
                                M3ESlider {
                                    id: scrDirSlider
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 22
                                    from: 0.0; to: 1.0; stepSize: 0.05
                                    value: root.scrollDirPitch
                                    playDragSound: false
                                    onMoved: {
                                        Core.dispatch("sound.setScrollOptions", { directionPitch: value });
                                        root._scrollDirPreviewUp = !root._scrollDirPreviewUp;
                                        root.previewThrottled("scrollWheel", root._scrollDirPreviewUp ? 1.0 : -1.0);
                                    }
                                    Binding {
                                        target: scrDirSlider
                                        property: "value"
                                        value: root.scrollDirPitch
                                        when: !scrDirSlider.pressed
                                    }
                                }
                            }

                            // Speed accent
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                spacing: 2
                                RowLayout {
                                    Layout.fillWidth: true
                                    Text { text: "Fast-spin accent (Steady ↔ Dynamic)"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10; elide: Text.ElideRight; Layout.fillWidth: true }
                                    Text {
                                        text: Math.round(root.scrollSpeedAccent * 100) + "%"
                                        color: Math.abs(root.scrollSpeedAccent - 0.45) > 0.015 ? Theme.primary : Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 10
                                        font.weight: Font.DemiBold
                                    }
                                }
                                M3ESlider {
                                    id: scrSpeedSlider
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 22
                                    from: 0.0; to: 1.0; stepSize: 0.05
                                    value: root.scrollSpeedAccent
                                    playDragSound: false
                                    onMoved: {
                                        Core.dispatch("sound.setScrollOptions", { speedAccent: value });
                                        root.previewThrottled("scrollWheel", 1.85);
                                    }
                                    Binding {
                                        target: scrSpeedSlider
                                        property: "value"
                                        value: root.scrollSpeedAccent
                                        when: !scrSpeedSlider.pressed
                                    }
                                }
                            }
                        }

                        // Horizontal wheel toggle + Up / Down / Spin test buttons
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            Text {
                                text: "Horizontal / tilt wheel"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                            }

                            TogglePill {
                                checked: root.scrollHorizontal
                                onToggled: Core.dispatch("sound.setScrollOptions", { horizontal: !root.scrollHorizontal })
                            }

                            Item { Layout.fillWidth: true }

                            Repeater {
                                model: [
                                    { label: "↑ Up",   act: "up" },
                                    { label: "↓ Down", act: "down" },
                                    { label: "Spin",   act: "spin" }
                                ]
                                delegate: Rectangle {
                                    id: sScrBtn
                                    required property var modelData
                                    Layout.preferredHeight: 26
                                    Layout.preferredWidth: sScrLbl.implicitWidth + 16
                                    radius: 13
                                    opacity: root.enabledVal ? 1.0 : 0.45
                                    color: sScrM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
                                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                                    Text {
                                        id: sScrLbl
                                        anchors.centerIn: parent
                                        text: sScrBtn.modelData.label
                                        color: sScrM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 10
                                        font.weight: Font.Medium
                                    }
                                    MouseArea {
                                        id: sScrM
                                        anchors.fill: parent
                                        enabled: root.enabledVal
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onEntered: Core.playSound("hover", 0)
                                        onClicked: {
                                            if (sScrBtn.modelData.act === "up") Core.playSound("scrollWheel", 1.0);
                                            else if (sScrBtn.modelData.act === "down") Core.playSound("scrollWheel", -1.0);
                                            else root.previewScrollSpin();
                                        }
                                    }
                                }
                            }
                        }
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
                onToggled: Core.dispatch("sound.setMuteOptions", { muteInFullscreen: !root.muteFullscreen })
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
                onToggled: Core.dispatch("sound.setMuteOptions", { muteInDnd: !root.muteDnd })
            }
        }
    }
}
