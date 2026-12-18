import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    Layout.fillWidth: true
    spacing: 10

    // Missing grim hint banner
    InstallDepBanner {
        visible: !ShellState.hasGrim
        message: "Install `grim` & `wl-clipboard` to capture screenshots"
        packages: ["grim", "wl-clipboard"]
        label: "grim & wl-clipboard"
    }

    // Instant screenshot on release + action selector (Copy / Save / Both)
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 50
        radius: 16
        color: Theme.surfaceContainerHigh
        z: 30

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 12
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: "Instant screenshot"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }

            // Action dropdown (Copy / Save / Both)
            A17Dropdown {
                disabled: !ShellState.instantScreenshot
                currentValue: ShellState.instantScreenshotAction
                options: [
                    { val: "copy", label: "Copy" },
                    { val: "save", label: "Save" },
                    { val: "both", label: "Both" }
                ]
                onPicked: v => ShellState.instantScreenshotAction = v
            }

            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 24
                radius: 12
                color: ShellState.instantScreenshot ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: ShellState.instantScreenshot ? (parent.width - width - 3) : 3
                    width: 18; height: 18; radius: 9
                    color: ShellState.instantScreenshot ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ShellState.instantScreenshot = !ShellState.instantScreenshot
                }
            }
        }
    }

    // Ctrl 1:1 lock
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8
            Text { text: "󰩭"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
            Text {
                Layout.fillWidth: true
                text: "Screenshot Ctrl 1:1 lock"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 24
                radius: 12
                color: ShellState.screenshotCtrlSquare ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: ShellState.screenshotCtrlSquare ? (parent.width - width - 3) : 3
                    width: 18; height: 18; radius: 9
                    color: ShellState.screenshotCtrlSquare ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: ShellState.screenshotCtrlSquare = !ShellState.screenshotCtrlSquare
        }
    }

    // Shift drag move
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8
            Text { text: "󰆾"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
            Text {
                Layout.fillWidth: true
                text: "Screenshot Shift drag move"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 24
                radius: 12
                color: ShellState.screenshotShiftMove ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: ShellState.screenshotShiftMove ? (parent.width - width - 3) : 3
                    width: 18; height: 18; radius: 9
                    color: ShellState.screenshotShiftMove ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: ShellState.screenshotShiftMove = !ShellState.screenshotShiftMove
        }
    }

    // Selection modifier keys (Move & 1:1 lock)
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8
            Text { text: "󰌌"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
            Text {
                Layout.fillWidth: true
                text: "Selection keys"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Rectangle {
                Layout.preferredWidth: keysPillTxt.implicitWidth + 18
                Layout.preferredHeight: 24
                radius: 12
                color: Theme.surfaceContainerHighest
                Text {
                    id: keysPillTxt
                    anchors.centerIn: parent
                    text: ShellState.screenshotMoveKey === "ctrl" ? "Ctrl: Move · Shift: 1:1" : "Shift: Move · Ctrl: 1:1"
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const nextMove = ShellState.screenshotMoveKey === "ctrl" ? "shift" : "ctrl";
                        ShellState.screenshotMoveKey = nextMove;
                        ShellState.screenshotSquareKey = nextMove === "ctrl" ? "shift" : "ctrl";
                    }
                }
            }
        }
    }

    // Window snapping
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8
            Text { text: "󰖲"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
            Text {
                Layout.fillWidth: true
                text: "Window snapping"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 24
                radius: 12
                color: ShellState.screenshotWindowSnap ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: ShellState.screenshotWindowSnap ? (parent.width - width - 3) : 3
                    width: 18; height: 18; radius: 9
                    color: ShellState.screenshotWindowSnap ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: ShellState.screenshotWindowSnap = !ShellState.screenshotWindowSnap
        }
    }

    // Screenshot delay slider (0s default, editable for any number of seconds)
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 72
        radius: 16
        color: Theme.surfaceContainerHigh
        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            anchors.topMargin: 8
            anchors.bottomMargin: 8
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text { text: "󰔛"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text {
                    Layout.fillWidth: true
                    text: "Screenshot delay"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 52
                    Layout.preferredHeight: 24
                    radius: 12
                    color: Theme.surfaceContainerHighest
                    border.width: delayInput.activeFocus ? 1.5 : 0
                    border.color: Theme.primary
                    Row {
                        anchors.centerIn: parent
                        spacing: 1
                        TextInput {
                            id: delayInput
                            width: Math.max(14, contentWidth + 2)
                            text: String(ShellState.screenshotDelay)
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            horizontalAlignment: Text.AlignRight
                            validator: DoubleValidator { bottom: 0; top: 9999; decimals: 2; notation: DoubleValidator.StandardNotation }
                            selectByMouse: true
                            onEditingFinished: {
                                const n = parseFloat(text.replace(",", "."));
                                ShellState.screenshotDelay = isNaN(n) ? 0 : Math.max(0, Math.round(n * 100) / 100);
                                text = String(ShellState.screenshotDelay);
                            }
                            Keys.onReturnPressed: focus = false
                            Keys.onEscapePressed: {
                                text = String(ShellState.screenshotDelay);
                                focus = false;
                            }
                        }
                        Text {
                            text: "s"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }
                    }
                }
            }

            A17Slider {
                Layout.fillWidth: true
                Layout.preferredHeight: 24
                value: Math.min(1.0, ShellState.screenshotDelay / 10.0)
                onValueEdited: v => {
                    ShellState.screenshotDelay = Math.round(v * 100) / 10;
                }
            }
        }
    }

    // Screenshots folder
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 5

        Text {
            text: "Screenshots folder"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 38
                radius: 19
                color: Theme.surfaceContainerHigh
                border.width: shotDirInput.activeFocus ? 1.5 : 1
                border.color: shotDirInput.activeFocus ? Theme.primary : Theme.glassBorder

                TextInput {
                    id: shotDirInput
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    clip: true
                    text: ShellState.screenshotsDir
                    onEditingFinished: {
                        const v = text.trim();
                        ShellState.screenshotsDir = v.length > 0 ? v : "~/Pictures/Screenshots";
                    }
                    Keys.onReturnPressed: {
                        focus = false;
                        editingFinished();
                    }
                }
            }

            Rectangle {
                Layout.preferredWidth: 36
                Layout.preferredHeight: 36
                radius: 18
                opacity: ShellState.hasZenity ? 1.0 : 0.48
                color: (ShellState.hasZenity && pickShotM.containsMouse) ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                scale: (ShellState.hasZenity && pickShotM.pressed) ? 0.9 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text { anchors.centerIn: parent; text: "󰉋"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                MouseArea {
                    id: pickShotM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: ShellState.hasZenity ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: ShellState.pickScreenshotsFolder()
                }
            }
        }
    }

    // Missing wf-recorder hint banner with one-click install
    InstallDepBanner {
        visible: !ShellState.hasWfRecorder
        message: "Install `wf-recorder` to enable screen recording"
        packages: ["wf-recorder"]
        label: "wf-recorder"
    }

    // Videos folder
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 5
        opacity: ShellState.hasWfRecorder ? 1.0 : 0.48
        enabled: ShellState.hasWfRecorder

        Text {
            text: "Videos folder"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 38
            radius: 19
            color: Theme.surfaceContainerHigh
            border.width: vidDirInput.activeFocus ? 1.5 : 1
            border.color: vidDirInput.activeFocus ? Theme.primary : Theme.glassBorder

            TextInput {
                id: vidDirInput
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                verticalAlignment: TextInput.AlignVCenter
                color: Theme.fgSurface
                font.family: Theme.fontMono
                font.pixelSize: 11
                text: ShellState.videosDir
                onEditingFinished: {
                    const v = text.trim();
                    ShellState.videosDir = v.length > 0 ? v : "~/Videos/Recordings";
                }
                Keys.onReturnPressed: focus = false
            }
        }
    }

    // Video FPS selector
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh
        opacity: ShellState.hasWfRecorder ? 1.0 : 0.48
        enabled: ShellState.hasWfRecorder
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8
            Text { text: "󰕧"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
            Text {
                Layout.fillWidth: true
                text: "Video FPS"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Row {
                spacing: 3
                Repeater {
                    model: [5, 10, 24, 30, 60, 120]
                    delegate: Rectangle {
                        required property int modelData
                        width: 28
                        height: 24
                        radius: 12
                        color: ShellState.videoFps === modelData ? Theme.primary : Theme.surfaceContainerHighest
                        Text {
                            anchors.centerIn: parent
                            text: String(modelData)
                            color: ShellState.videoFps === modelData ? Theme.fgPrimary : Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: ShellState.videoFps = modelData
                        }
                    }
                }
            }
        }
    }

    // Video quality (CRF 0-51)
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 88
        radius: 16
        color: Theme.surfaceContainerHigh
        opacity: ShellState.hasWfRecorder ? 1.0 : 0.48
        enabled: ShellState.hasWfRecorder
        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            anchors.topMargin: 8
            anchors.bottomMargin: 8
            spacing: 4

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text { text: "󰨜"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text {
                    Layout.fillWidth: true
                    text: "Video quality (CRF)"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 36
                    Layout.preferredHeight: 22
                    radius: 11
                    color: Theme.surfaceContainerHighest
                    Text {
                        anchors.centerIn: parent
                        text: String(ShellState.videoCrf)
                        color: Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                }
            }

            A17Slider {
                Layout.fillWidth: true
                Layout.preferredHeight: 24
                value: Math.max(0, Math.min(1, ShellState.videoCrf / 51.0))
                onValueEdited: v => {
                    ShellState.videoCrf = Math.round(v * 51);
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: "0 · Highest"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
                Item { Layout.fillWidth: true }
                Text {
                    text: "51 · Lowest"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
            }
        }
    }

    // Video format selector (MP4 / GIF)
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh
        opacity: ShellState.hasWfRecorder ? 1.0 : 0.48
        enabled: ShellState.hasWfRecorder
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8
            Text { text: "󰈫"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
            Text {
                Layout.fillWidth: true
                text: "Video format"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Row {
                spacing: 4
                Repeater {
                    model: ["mp4", "gif"]
                    delegate: Rectangle {
                        required property string modelData
                        width: 44
                        height: 24
                        radius: 12
                        color: ShellState.videoFormat === modelData ? Theme.primary : Theme.surfaceContainerHighest
                        Text {
                            anchors.centerIn: parent
                            text: modelData.toUpperCase()
                            color: ShellState.videoFormat === modelData ? Theme.fgPrimary : Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: ShellState.videoFormat = modelData
                        }
                    }
                }
            }
        }
    }

    // Record system audio toggle (disabled for GIF or when wf-recorder / pactl is missing)
    Rectangle {
        readonly property bool audioAvailable: ShellState.hasWfRecorder && ShellState.hasPactl && ShellState.videoFormat !== "gif"
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh
        opacity: audioAvailable ? 1.0 : 0.48
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8
            Text { text: "󰕾"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
            Text {
                Layout.fillWidth: true
                text: (ShellState.hasWfRecorder && !ShellState.hasPactl)
                    ? "System audio (install libpulse)"
                    : "Record system audio"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 24
                radius: 12
                color: (ShellState.videoAudio && parent.parent.audioAvailable) ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: (ShellState.videoAudio && parent.parent.parent.audioAvailable) ? (parent.width - width - 3) : 3
                    width: 18; height: 18; radius: 9
                    color: (ShellState.videoAudio && parent.parent.parent.audioAvailable) ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            enabled: parent.audioAvailable
            cursorShape: parent.audioAvailable ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: ShellState.videoAudio = !ShellState.videoAudio
        }
    }

    // Record microphone audio toggle (disabled for GIF or when wf-recorder / pactl is missing)
    Rectangle {
        readonly property bool micAvailable: ShellState.hasWfRecorder && ShellState.hasPactl && ShellState.videoFormat !== "gif"
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh
        opacity: micAvailable ? 1.0 : 0.48
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8
            Text { text: "󰍬"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
            Text {
                Layout.fillWidth: true
                text: (ShellState.hasWfRecorder && !ShellState.hasPactl)
                    ? "Microphone audio (install libpulse)"
                    : "Record microphone audio"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 24
                radius: 12
                color: (ShellState.videoMicAudio && parent.parent.micAvailable) ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: (ShellState.videoMicAudio && parent.parent.parent.micAvailable) ? (parent.width - width - 3) : 3
                    width: 18; height: 18; radius: 9
                    color: (ShellState.videoMicAudio && parent.parent.parent.micAvailable) ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            enabled: parent.micAvailable
            cursorShape: parent.micAvailable ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: ShellState.videoMicAudio = !ShellState.videoMicAudio
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 40
            radius: 20
            opacity: ShellState.hasGrim ? 1.0 : 0.48
            color: (ShellState.hasGrim && takeShotM.containsMouse) ? Theme.primary : Theme.primaryContainer
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            RowLayout {
                anchors.centerIn: parent
                spacing: 6
                Text {
                    text: "󰹑"
                    color: (ShellState.hasGrim && takeShotM.containsMouse) ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontMono
                    font.pixelSize: 15
                }
                Text {
                    text: ShellState.hasGrim ? "Screenshot" : "Install grim"
                    color: (ShellState.hasGrim && takeShotM.containsMouse) ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                }
            }

            MouseArea {
                id: takeShotM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: ShellState.hasGrim ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: ShellState.toggleOverlay("screenshot")
            }
        }

        Rectangle {
            readonly property bool canRecord: ShellState.isRecording || ShellState.hasWfRecorder
            Layout.fillWidth: true
            Layout.preferredHeight: 40
            radius: 20
            opacity: canRecord ? 1.0 : 0.48
            color: ShellState.isRecording
                ? "#EF4444"
                : ((canRecord && recordBtnM.containsMouse) ? Theme.primary : Theme.surfaceContainerHighest)
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            RowLayout {
                anchors.centerIn: parent
                spacing: 6
                Text {
                    text: ShellState.isRecording ? "󰓛" : "󰑊"
                    color: ShellState.isRecording
                        ? "#FFFFFF"
                        : ((parent.parent.canRecord && recordBtnM.containsMouse) ? Theme.fgPrimary : Theme.fgSurface)
                    font.family: Theme.fontMono
                    font.pixelSize: 15
                }
                Text {
                    text: ShellState.isRecording ? "Stop" : (ShellState.hasWfRecorder ? "Record" : "Install wf-recorder")
                    color: ShellState.isRecording
                        ? "#FFFFFF"
                        : ((parent.parent.canRecord && recordBtnM.containsMouse) ? Theme.fgPrimary : Theme.fgSurface)
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
            }

            MouseArea {
                id: recordBtnM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: parent.canRecord ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: ShellState.toggleOverlay("record")
            }
        }
    }
}
