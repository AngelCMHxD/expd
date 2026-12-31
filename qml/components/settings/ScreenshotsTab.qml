import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    signal startCapture(string mode)
    signal openKeybinds(string query)

    readonly property var captureKeybinds: {
        const list = (Core.compositor && Core.compositor.keybinds) ? Core.compositor.keybinds : [];
        const out = [];
        for (let i = 0; i < list.length; i++) {
            const b = list[i];
            if (b && /screenshot|capture|record|colorpicker/i.test(String(b.action || ""))) {
                out.push(b);
            }
        }
        return out;
    }

    readonly property var cfg: Core.config || ({})
    readonly property var deps: Core.deps || ({})
    readonly property string saveDir: String(cfg.screenshotDir || "~/Pictures/Screenshots")
    readonly property string format: String(cfg.screenshotFormat || "png")
    readonly property bool copyClip: Boolean(cfg.screenshotCopyClipboard)
    readonly property bool instantShot: Boolean(cfg.screenshotInstant)
    readonly property bool windowSnap: cfg.screenshotWindowSnap !== undefined ? Boolean(cfg.screenshotWindowSnap) : true
    readonly property int delaySec: Number(cfg.screenshotDelaySec || 0)
    readonly property string moveKey: String(cfg.screenshotMoveKey || "shift")
    readonly property bool stickyCorners: cfg.screenshotStickyCorners !== undefined ? Boolean(cfg.screenshotStickyCorners) : true
    readonly property int stickyCornerMargin: cfg.screenshotStickyCornerMargin !== undefined ? Number(cfg.screenshotStickyCornerMargin) : 8
    readonly property bool showCrosshair: cfg.screenshotShowCrosshair !== undefined ? Boolean(cfg.screenshotShowCrosshair) : true
    readonly property bool showLoupe: cfg.screenshotShowLoupe !== undefined ? Boolean(cfg.screenshotShowLoupe) : true

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        signal toggled()
        Layout.preferredWidth: 46; Layout.preferredHeight: 26; radius: 13
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }
        Rectangle {
            width: 20; height: 20; radius: 10; y: 3; x: tp.checked ? 23 : 3
            color: tp.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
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
        Text { text: "Screenshots"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 22; font.weight: Font.DemiBold }
        Text { text: "Capture directory, image format, and tool dependencies"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
    }

    // Master feature toggle
    SettingCard {
        id: shotMasterCard
        readonly property bool featureOn: !Core.config || Core.config.featureScreenshots !== false
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { text: "Enable Screenshots & Capture"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
                Text { text: shotMasterCard.featureOn ? "Screenshot, recording, and color picker tools are active" : "Capture overlays and recording IPC commands are disabled"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            TogglePill {
                checked: shotMasterCard.featureOn
                onToggled: Core.dispatch("features.set", { id: "screenshots", enabled: !shotMasterCard.featureOn })
            }
        }
    }

    // Quick launch capture actions
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: [
                    { mode: "screenshot", label: "Take screenshot", primary: true },
                    { mode: "record", label: "Record region", primary: false },
                    { mode: "colorpicker", label: "Pick color", primary: false }
                ]
                delegate: Rectangle {
                    required property var modelData
                    Layout.fillWidth: true
                    Layout.preferredHeight: 36
                    radius: 18
                    color: modelData.primary
                        ? (capBtnM.containsMouse ? Qt.lighter(Theme.primary, 1.08) : Theme.primary)
                        : (capBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Text {
                        anchors.centerIn: parent
                        text: modelData.label
                        color: modelData.primary ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: capBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.startCapture(modelData.mode)
                    }
                }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            Text { Layout.preferredWidth: 100; text: "Save folder"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 34; radius: 10
                color: Theme.surfaceContainerHigh
                border.width: dirInput.activeFocus ? 1.5 : 1
                border.color: dirInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)
                TextInput {
                    id: dirInput
                    anchors.fill: parent; anchors.leftMargin: 10; anchors.rightMargin: 10
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 11
                    text: root.saveDir
                    onAccepted: Core.dispatch("config.set", { screenshotDir: text })
                }
            }
            Rectangle {
                Layout.preferredHeight: 34; Layout.preferredWidth: 64; radius: 10
                color: svM.containsMouse ? Theme.primary : Theme.primaryContainer
                Text { anchors.centerIn: parent; text: "Save"; color: svM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold }
                MouseArea { id: svM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { screenshotDir: dirInput.text }) }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text { text: "Image format"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            Item { Layout.fillWidth: true }
            Repeater {
                model: ["png", "jpg", "webp"]
                delegate: Rectangle {
                    required property string modelData
                    readonly property bool sel: root.format === modelData
                    Layout.preferredHeight: 28; Layout.preferredWidth: 56; radius: 14
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { anchors.centerIn: parent; text: modelData.toUpperCase(); color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { screenshotFormat: modelData }) }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text { text: "Copy to clipboard"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: "Automatically copy captures to clipboard"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            TogglePill { checked: root.copyClip; onToggled: Core.dispatch("config.set", { screenshotCopyClipboard: !root.copyClip }) }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text { text: "Instant screenshot on release"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: "Capture immediately after releasing a selection without annotations"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            TogglePill { checked: root.instantShot; onToggled: Core.dispatch("config.set", { screenshotInstant: !root.instantShot }) }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text { text: "Window snapping"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: "Highlight hovered windows and click to snap the selection"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            TogglePill { checked: root.windowSnap; onToggled: Core.dispatch("config.set", { screenshotWindowSnap: !root.windowSnap }) }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "Capture delay"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [0, 2, 3, 5, 10]
                delegate: Rectangle {
                    required property int modelData
                    readonly property bool sel: root.delaySec === modelData
                    Layout.preferredHeight: 26; Layout.preferredWidth: dlTxt.implicitWidth + 14; radius: 13
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { id: dlTxt; anchors.centerIn: parent; text: modelData === 0 ? "Off" : (modelData + "s"); color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { screenshotDelaySec: modelData }) }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text { text: "Selection keys"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 28; Layout.preferredWidth: mkTxt.implicitWidth + 20; radius: 14
                color: Theme.primaryContainer
                Text {
                    id: mkTxt; anchors.centerIn: parent
                    text: root.moveKey === "ctrl" ? "Ctrl: Move · Shift: 1:1" : "Shift: Move · Ctrl: 1:1"
                    color: Theme.fgPrimaryContainer; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold
                }
                MouseArea {
                    anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                    onClicked: Core.dispatch("config.set", { screenshotMoveKey: root.moveKey === "ctrl" ? "shift" : "ctrl" })
                }
            }
        }
    }

    // Capture guides & sticky monitor corners
    SettingCard {
        Text { text: "Capture guides & corners"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }

        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text { text: "Sticky monitor corners"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: "Stop the cursor inside monitor corners when bordering another display"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            TogglePill { checked: root.stickyCorners; onToggled: Core.dispatch("config.set", { screenshotStickyCorners: !root.stickyCorners }) }
        }

        ColumnLayout {
            visible: root.stickyCorners
            Layout.fillWidth: true
            spacing: 4
            RowLayout {
                Layout.fillWidth: true
                Text { text: "Corner margin"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
                Item { Layout.fillWidth: true }
                Text { text: root.stickyCornerMargin + " px"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 11; font.weight: Font.DemiBold }
            }
            M3ESlider {
                Layout.fillWidth: true
                from: 4; to: 24; stepSize: 1
                value: root.stickyCornerMargin
                onMoved: Core.dispatch("config.set", { screenshotStickyCornerMargin: Math.round(value) })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text { text: "Full-screen crosshair"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: "Show ShareX-style alignment lines while selecting a region"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            TogglePill { checked: root.showCrosshair; onToggled: Core.dispatch("config.set", { screenshotShowCrosshair: !root.showCrosshair }) }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text { text: "Pixel magnifier loupe"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: "Show zoomed pixel grid and coordinates during screenshot selection"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            TogglePill { checked: root.showLoupe; onToggled: Core.dispatch("config.set", { screenshotShowLoupe: !root.showLoupe }) }
        }
    }

    // Quick link to compositor keybinds for screenshot/capture shortcuts
    SettingCard {
        visible: Boolean(Core.compositor && Core.compositor.available)

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { text: "Keyboard shortcuts"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
                Text { text: "Configured in Umbriel Keybinds"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }

            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: kbJumpTxt.implicitWidth + 20
                radius: 15
                color: kbJumpM.containsMouse ? Theme.primary : Theme.primaryContainer
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    id: kbJumpTxt
                    anchors.centerIn: parent
                    text: "Configure in Umbriel Keybinds →"
                    color: kbJumpM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }

                MouseArea {
                    id: kbJumpM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        const hasCap = root.captureKeybinds.some(b => /capture/i.test(String(b.action || "")));
                        const hasShot = root.captureKeybinds.some(b => /screenshot/i.test(String(b.action || "")));
                        root.openKeybinds(hasCap ? "capture" : (hasShot ? "screenshot" : ""));
                    }
                }
            }
        }

        Repeater {
            model: root.captureKeybinds
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.preferredHeight: 22
                    Layout.preferredWidth: kbKeyTxt.implicitWidth + 14
                    radius: 8
                    color: Theme.surfaceContainerHigh
                    Text {
                        id: kbKeyTxt
                        anchors.centerIn: parent
                        text: String(modelData.key || "")
                        color: Theme.primary
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                    }
                }
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: String(modelData.action || "")
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                }
            }
        }

        Text {
            visible: root.captureKeybinds.length === 0
            Layout.fillWidth: true
            text: "No screenshot or capture shortcuts found yet — click above to add one."
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
        }
    }

    readonly property var missingCapturePkgs: {
        const list = [];
        if (!deps.wfRecorder) list.push("wf-recorder");
        return list;
    }

    InstallDepBanner {
        visible: root.missingCapturePkgs.length > 0
        message: "Missing capture tools: " + root.missingCapturePkgs.map(p => "`" + p + "`").join(", ")
        depIds: root.deps.wfRecorder ? [] : ["wfRecorder"]
        packages: root.missingCapturePkgs
    }

    // Dependency checks for capture tools
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            Text { text: "Capture dependencies"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 26; Layout.preferredWidth: rfTxt.implicitWidth + 16; radius: 13
                color: rfM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text { id: rfTxt; anchors.centerIn: parent; text: "Refresh"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium }
                MouseArea { id: rfM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("deps.refresh", {}) }
            }
        }

        Text {
            Layout.fillWidth: true
            text: "Screenshot capture, region selection, annotations, color picker loupe, and clipboard copy are built in."
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
        }

        Repeater {
            model: [
                { key: "wfRecorder", name: "wf-recorder", role: "Screen recording" }
            ]
            delegate: RowLayout {
                required property var modelData
                readonly property bool ok: Boolean(root.deps[modelData.key])
                Layout.fillWidth: true
                spacing: 8
                Rectangle { width: 8; height: 8; radius: 4; color: ok ? "#52D874" : Theme.error }
                Text { text: modelData.name; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 11; font.weight: Font.Medium }
                Text { text: modelData.role; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
                Item { Layout.fillWidth: true }
                Text { text: ok ? "Installed" : "Missing"; color: ok ? "#52D874" : Theme.error; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.DemiBold }
            }
        }
    }
}
