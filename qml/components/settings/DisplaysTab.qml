import QtQuick
import QtQuick.Layouts
import "../../theme"
import ".."

ColumnLayout {
    id: root
    spacing: 16

    property bool draggingMonitor: false
    property string expandedModeOut: ""

    readonly property var umb: Core.umbriel || ({})
    readonly property var compCfg: Core.compositor || ({})
    readonly property var wlrDisp: Core.displays || ({})
    readonly property bool isUmbriel: String(umb.compositorId || (compCfg.compositorId || "")) === "umbriel"
        && Boolean(compCfg.available)
    readonly property bool wlrAvailable: Boolean(wlrDisp.available)
    readonly property var outputsList: isUmbriel
        ? ((compCfg.outputs && compCfg.outputs.length !== undefined) ? compCfg.outputs : [])
        : ((wlrDisp.outputs && wlrDisp.outputs.length !== undefined) ? wlrDisp.outputs : [])
    readonly property var enabledOutputsForLayout: {
        if (isUmbriel) return outputsList;
        const out = [];
        for (let i = 0; i < outputsList.length; i++) {
            if (outputsList[i] && outputsList[i].enabled !== false) out.push(outputsList[i]);
        }
        return out;
    }
    readonly property int enabledCount: enabledOutputsForLayout.length
    readonly property bool pendingConfirm: !isUmbriel && Boolean(wlrDisp.pending_confirm)
    readonly property int confirmSeconds: Number(wlrDisp.confirm_seconds || 0)
    readonly property bool kanshiRunning: !isUmbriel && Boolean(wlrDisp.kanshi_running)
    readonly property bool persistEnabled: wlrDisp.persist_enabled !== undefined ? Boolean(wlrDisp.persist_enabled) : true
    readonly property string statusMsg: isUmbriel
        ? ""
        : String(wlrDisp.status_msg || "")
    readonly property string errorMsg: isUmbriel
        ? (compCfg.ok === false ? String(compCfg.error || "") : "")
        : String(wlrDisp.error_msg || "")

    onVisibleChanged: {
        if (visible) {
            if (isUmbriel) Core.dispatch("compositor.read", {});
            else Core.dispatch("displays.refresh", {});
        } else {
            expandedModeOut = "";
        }
    }

    component SettingCard: Rectangle {
        default property alias body: col.data
        property string title: ""
        Layout.fillWidth: true
        radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1
        border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        clip: true
        Behavior on implicitHeight { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14
            spacing: 10

            Text {
                visible: title.length > 0
                text: title
                color: Theme.primary
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
                Layout.bottomMargin: 2
            }
        }
    }

    component DispToggle: Rectangle {
        id: dt
        property bool checked: false
        property bool enabled: true
        signal toggled(bool next)
        opacity: enabled ? 1.0 : 0.42
        Layout.preferredWidth: 44
        Layout.preferredHeight: 24
        radius: 12
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }
        Rectangle {
            width: 18; height: 18; radius: 9; y: 3
            x: dt.checked ? 23 : 3
            color: dt.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
        }
        MouseArea {
            anchors.fill: parent
            enabled: dt.enabled
            cursorShape: dt.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: {
                const next = !dt.checked;
                dt.toggled(next);
                Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
            }
        }
    }

    component DispSegRow: ColumnLayout {
        id: dsr
        property string label: ""
        property var options: []
        property string currentValue: ""
        signal selected(string value)
        Layout.fillWidth: true
        spacing: 6

        Text {
            text: dsr.label
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.Medium
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6
            Repeater {
                model: dsr.options
                delegate: Rectangle {
                    required property var modelData
                    readonly property string optId: (typeof modelData === "object" && modelData !== null) ? String(modelData.id) : String(modelData)
                    readonly property string optLabel: (typeof modelData === "object" && modelData !== null) ? String(modelData.label) : String(modelData)
                    readonly property bool active: dsr.currentValue === optId
                    height: 28
                    width: Math.max(46, segT.implicitWidth + 20)
                    radius: 14
                    color: active ? Theme.primaryContainer : (sM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    border.width: active ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.45)
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text {
                        id: segT
                        anchors.centerIn: parent
                        text: optLabel
                        color: active ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: active ? Font.DemiBold : Font.Medium
                    }
                    MouseArea {
                        id: sM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: if (optId !== dsr.currentValue) dsr.selected(optId)
                    }
                }
            }
        }
    }

    // Header
    RowLayout {
        Layout.fillWidth: true
        spacing: 12
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text {
                text: "Displays"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 22
                font.weight: Font.DemiBold
            }
            Text {
                text: root.isUmbriel
                    ? "Monitor arrangement, resolution, scale, VRR, and HDR (Umbriel)"
                    : "Monitor arrangement, resolution, scale, and VRR via wlr-output-management"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 12
            }
        }
    }

    // 15-second auto-revert confirmation banner (wlr-output-management)
    Rectangle {
        visible: root.pendingConfirm
        Layout.fillWidth: true
        implicitHeight: confirmCol.implicitHeight + 24
        radius: 16
        color: Theme.primaryContainer
        border.width: 1.5
        border.color: Theme.primary

        ColumnLayout {
            id: confirmCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 12
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    Text {
                        text: "Keep these display settings?"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: "Reverting automatically in " + root.confirmSeconds + "s if not confirmed"
                        color: Theme.alpha(Theme.fgPrimaryContainer, 0.82)
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                }

                Rectangle {
                    Layout.preferredHeight: 30
                    Layout.preferredWidth: revTxt.implicitWidth + 20
                    radius: 15
                    color: revM.containsMouse ? Theme.alpha(Theme.fgPrimaryContainer, 0.22) : Theme.alpha(Theme.fgPrimaryContainer, 0.12)
                    Text {
                        id: revTxt
                        anchors.centerIn: parent
                        text: "Revert"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: revM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("displays.revert", {})
                    }
                }

                Rectangle {
                    Layout.preferredHeight: 30
                    Layout.preferredWidth: keepTxt.implicitWidth + 22
                    radius: 15
                    color: Theme.primary
                    Text {
                        id: keepTxt
                        anchors.centerIn: parent
                        text: "Keep changes"
                        color: Theme.fgPrimary
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("displays.confirm", {})
                    }
                }
            }
        }
    }

    // Error banner
    Rectangle {
        visible: root.errorMsg.length > 0
        Layout.fillWidth: true
        implicitHeight: errTxt.implicitHeight + 18
        radius: 14
        color: Theme.alpha(Theme.error, 0.18)
        border.width: 1
        border.color: Theme.alpha(Theme.error, 0.55)
        Text {
            id: errTxt
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.margins: 12
            wrapMode: Text.WordWrap
            text: root.errorMsg
            color: Theme.error
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.Medium
        }
    }

    // Persistence card (outside Umbriel)
    SettingCard {
        visible: !root.isUmbriel && root.wlrAvailable
        title: "Persistence"

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Text {
                    text: "Remember display layout (~/.config/expd/outputs.toml)"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: root.kanshiRunning
                        ? "kanshi is currently running — auto-apply is paused to avoid conflicts."
                        : "Automatically reapply saved monitor layout on startup and hotplug"
                    color: root.kanshiRunning ? Theme.tertiary : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            DispToggle {
                checked: root.persistEnabled
                onToggled: next => Core.dispatch("displays.setPersist", { enabled: next })
            }
        }
    }

    // Empty / unsupported state
    SettingCard {
        visible: root.outputsList.length === 0
        Text {
            text: "No displays reported by the active compositor."
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    // Drag-and-drop Monitor Arrangement
    SettingCard {
        visible: root.enabledOutputsForLayout.length > 0
        title: "Display Arrangement"

        MonitorLayoutEditor {
            Layout.fillWidth: true
            outputs: root.enabledOutputsForLayout
            onDraggingMonitorChanged: root.draggingMonitor = draggingMonitor
            onLayoutSaved: positions => {
                if (root.isUmbriel) {
                    Core.dispatch("compositor.patch", {
                        action: "set_outputs_positions",
                        positions: positions
                    });
                } else {
                    Core.dispatch("displays.applyPositions", { positions: positions });
                }
            }
        }
    }

    // Per-monitor cards
    Repeater {
        model: root.outputsList

        delegate: SettingCard {
            id: monCard
            required property var modelData
            readonly property string cname: String(modelData.config_name || modelData.name || "")
            readonly property string monName: String(modelData.name || cname)
            readonly property bool monEnabled: root.isUmbriel ? true : Boolean(modelData.enabled)
            readonly property var rawModes: (modelData.modes && modelData.modes.length !== undefined) ? modelData.modes : []
            readonly property bool modeOpen: root.expandedModeOut === cname

            title: monName + (modelData.description && String(modelData.description) !== monName ? (" · " + String(modelData.description)) : "")

            // Enable/disable toggle (wlr-output-management only; guarded against disabling last display)
            RowLayout {
                visible: !root.isUmbriel
                Layout.fillWidth: true
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text {
                        text: "Enabled"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                        font.weight: Font.Medium
                    }
                    Text {
                        visible: monCard.monEnabled && root.enabledCount <= 1
                        text: "At least one display must remain enabled"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                    }
                }
                DispToggle {
                    checked: monCard.monEnabled
                    enabled: !monCard.monEnabled || root.enabledCount > 1
                    onToggled: next => Core.dispatch("displays.applyOutput", {
                        config_name: monCard.cname,
                        enabled: next
                    })
                }
            }

            // Scrollable Mode dropdown (works for both Umbriel string modes & wlr structured modes!)
            ColumnLayout {
                visible: monCard.monEnabled && monCard.rawModes.length > 0
                Layout.fillWidth: true
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Text {
                        Layout.fillWidth: true
                        text: "Resolution & Refresh Rate"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                        font.weight: Font.Medium
                    }
                    Rectangle {
                        Layout.preferredHeight: 30
                        Layout.preferredWidth: Math.min(240, modeBtnRow.implicitWidth + 22)
                        radius: 15
                        color: monCard.modeOpen ? Theme.primaryContainer : (modeBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        border.width: monCard.modeOpen ? 1 : 0
                        border.color: Theme.alpha(Theme.primary, 0.5)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        RowLayout {
                            id: modeBtnRow
                            anchors.centerIn: parent
                            spacing: 6
                            Text {
                                text: String(monCard.modelData.mode || "Select mode")
                                color: monCard.modeOpen ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }
                            VectorIcon {
                                name: "chevronDown"
                                iconSize: 11
                                color: monCard.modeOpen ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                rotation: monCard.modeOpen ? 180 : 0
                                Behavior on rotation { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                            }
                        }
                        MouseArea {
                            id: modeBtnM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Core.playSound("tileClick", 0);
                                root.expandedModeOut = monCard.modeOpen ? "" : monCard.cname;
                            }
                        }
                    }
                }

                Rectangle {
                    visible: monCard.modeOpen
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.min(200, modeListView.contentHeight + 12)
                    radius: 14
                    color: Theme.surfaceContainer
                    border.width: 1
                    border.color: Theme.alpha(Theme.outlineVariant, 0.45)
                    clip: true

                    ListView {
                        id: modeListView
                        anchors.fill: parent
                        anchors.margins: 6
                        spacing: 4
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        model: monCard.rawModes

                        delegate: Rectangle {
                            id: modeOpt
                            required property var modelData
                            readonly property bool isObj: typeof modelData === "object" && modelData !== null
                            readonly property string mLabel: isObj ? String(modelData.label || "") : String(modelData)
                            readonly property bool isCur: isObj ? Boolean(modelData.current) : (mLabel === String(monCard.modelData.mode || ""))
                            readonly property bool isPref: isObj && Boolean(modelData.preferred)

                            width: modeListView.width
                            height: 32
                            radius: 10
                            color: isCur
                                ? Theme.primaryContainer
                                : (mOptM.containsMouse ? Theme.surfaceContainerHighest : "transparent")

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                spacing: 8

                                VectorIcon {
                                    visible: modeOpt.isCur
                                    name: "check"
                                    iconSize: 13
                                    color: Theme.fgPrimaryContainer
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: modeOpt.mLabel
                                    color: modeOpt.isCur ? Theme.fgPrimaryContainer : Theme.fgSurface
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                    font.weight: modeOpt.isCur ? Font.DemiBold : Font.Normal
                                }

                                Rectangle {
                                    visible: modeOpt.isPref
                                    height: 16
                                    width: prefLbl.implicitWidth + 10
                                    radius: 8
                                    color: modeOpt.isCur ? Theme.alpha(Theme.fgPrimaryContainer, 0.16) : Theme.surfaceContainerHigh
                                    Text {
                                        id: prefLbl
                                        anchors.centerIn: parent
                                        text: "Preferred"
                                        color: modeOpt.isCur ? Theme.fgPrimaryContainer : Theme.primary
                                        font.family: Theme.fontSans
                                        font.pixelSize: 9
                                        font.weight: Font.DemiBold
                                    }
                                }
                            }

                            MouseArea {
                                id: mOptM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    root.expandedModeOut = "";
                                    if (root.isUmbriel) {
                                        Core.dispatch("compositor.patch", {
                                            action: "set_output",
                                            config_name: monCard.cname,
                                            mode: modeOpt.mLabel
                                        });
                                    } else if (modeOpt.isObj) {
                                        Core.dispatch("displays.applyOutput", {
                                            config_name: monCard.cname,
                                            width: Number(modeOpt.modelData.width),
                                            height: Number(modeOpt.modelData.height),
                                            refresh_mhz: Number(modeOpt.modelData.refresh_mhz)
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Scale stepper
            RowLayout {
                visible: monCard.monEnabled
                Layout.fillWidth: true
                spacing: 10
                readonly property real curScale: monCard.modelData.scale !== undefined ? Number(monCard.modelData.scale) : 1.0

                Text {
                    Layout.fillWidth: true
                    text: "Display scale"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }

                Rectangle {
                    width: 28; height: 28; radius: 14
                    color: scMinM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    Text { anchors.centerIn: parent; text: "−"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                    MouseArea {
                        id: scMinM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const next = Math.max(0.25, Math.round((parent.parent.curScale - 0.25) * 100) / 100);
                            if (root.isUmbriel) Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, scale: next });
                            else Core.dispatch("displays.applyOutput", { config_name: monCard.cname, scale: next });
                        }
                    }
                }
                Text {
                    width: 52
                    horizontalAlignment: Text.AlignHCenter
                    text: Number(parent.curScale).toFixed(2) + "x"
                    color: Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                }
                Rectangle {
                    width: 28; height: 28; radius: 14
                    color: scPluM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    Text { anchors.centerIn: parent; text: "+"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                    MouseArea {
                        id: scPluM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const next = Math.min(4.0, Math.round((parent.parent.curScale + 0.25) * 100) / 100);
                            if (root.isUmbriel) Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, scale: next });
                            else Core.dispatch("displays.applyOutput", { config_name: monCard.cname, scale: next });
                        }
                    }
                }
            }

            // Transform
            DispSegRow {
                visible: monCard.monEnabled
                label: "Transform"
                options: root.isUmbriel
                    ? ["normal", "90", "180", "270", "flipped"]
                    : ["normal", "90", "180", "270", "flipped", "flipped-90", "flipped-180", "flipped-270"]
                currentValue: String(monCard.modelData.transform || "normal")
                onSelected: v => {
                    if (root.isUmbriel) Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, transform: v });
                    else Core.dispatch("displays.applyOutput", { config_name: monCard.cname, transform: v });
                }
            }

            // VRR (wlr-output-management boolean toggle)
            RowLayout {
                visible: !root.isUmbriel && monCard.monEnabled
                Layout.fillWidth: true
                spacing: 12
                Text {
                    Layout.fillWidth: true
                    text: "Adaptive sync (VRR)"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                DispToggle {
                    checked: Boolean(monCard.modelData.adaptive_sync)
                    onToggled: next => Core.dispatch("displays.applyOutput", {
                        config_name: monCard.cname,
                        adaptive_sync: next
                    })
                }
            }

            // Umbriel-only advanced display options (hidden cleanly outside Umbriel)
            DispSegRow {
                visible: root.isUmbriel
                label: "Adaptive sync (VRR)"
                options: ["disabled", "always", "fullscreen", "fullscreen_any"]
                currentValue: String(monCard.modelData.vrr || "disabled")
                onSelected: v => Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, vrr: v })
            }
            DispSegRow {
                visible: root.isUmbriel
                label: "HDR"
                options: ["off", "on", "auto", "fullscreen"]
                currentValue: String(monCard.modelData.hdr || "off")
                onSelected: v => Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, hdr: v })
            }
            DispSegRow {
                visible: root.isUmbriel
                label: "Workspace axis"
                options: ["vertical", "horizontal"]
                currentValue: String(monCard.modelData.workspace_axis || "vertical")
                onSelected: v => Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, workspace_axis: v })
            }
            RowLayout {
                visible: root.isUmbriel
                Layout.fillWidth: true
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { Layout.fillWidth: true; text: "Allow tearing (fullscreen)"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "Bypass VSync for fullscreen apps/games that request immediate presentation — lowers input latency but may show horizontal screen tearing."; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
                }
                DispToggle {
                    checked: Boolean(monCard.modelData.tearing)
                    onToggled: v => Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, tearing: v })
                }
            }
            RowLayout {
                visible: root.isUmbriel
                Layout.fillWidth: true
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { Layout.fillWidth: true; text: "Direct scanout"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "Present fullscreen windows directly to the display hardware without compositing, reducing GPU overhead and latency."; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
                }
                DispToggle {
                    checked: monCard.modelData.direct_scanout !== undefined ? Boolean(monCard.modelData.direct_scanout) : true
                    onToggled: v => Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, direct_scanout: v })
                }
            }
            RowLayout {
                visible: root.isUmbriel
                Layout.fillWidth: true
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { Layout.fillWidth: true; text: "Cyclic workspaces"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "Wrap around from the last workspace back to the first (and vice versa) when cycling workspaces on this monitor."; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
                }
                DispToggle {
                    checked: Boolean(monCard.modelData.cyclic_workspaces)
                    onToggled: v => Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, cyclic_workspaces: v })
                }
            }
            RowLayout {
                visible: root.isUmbriel
                Layout.fillWidth: true
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { Layout.fillWidth: true; text: "Focus at startup"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "Move initial keyboard and pointer focus to this monitor when Umbriel launches."; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
                }
                DispToggle {
                    checked: Boolean(monCard.modelData.focus_at_startup)
                    onToggled: v => Core.dispatch("compositor.patch", { action: "set_output", config_name: monCard.cname, focus_at_startup: v })
                }
            }
        }
    }
}
