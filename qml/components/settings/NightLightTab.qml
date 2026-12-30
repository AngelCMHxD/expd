import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property var nl: Core.nightLight || ({})
    readonly property bool enabledVal: nl.enabled !== undefined ? Boolean(nl.enabled) : Boolean(cfg.nightLightEnabled)
    readonly property int currentKelvin: Number(nl.currentKelvin || (enabledVal ? (cfg.nightLightTemp || 4000) : 6500))
    readonly property real currentIntensity: Number(nl.currentIntensity || 0)
    readonly property int direction: Number(nl.direction || 0)
    readonly property var scheduleList: (nl.schedule && nl.schedule.length > 0)
        ? nl.schedule
        : ((cfg.nightLightSchedule && cfg.nightLightSchedule.length > 0)
            ? cfg.nightLightSchedule
            : [{ time: "07:00", intensity: 0 }, { time: "20:00", intensity: 40 }, { time: "23:00", intensity: 80 }])

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        property bool enabledPill: true
        signal toggled()
        Layout.preferredWidth: 46; Layout.preferredHeight: 26; radius: 13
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
        Layout.fillWidth: true; radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1; border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        clip: true
        ColumnLayout { id: col; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 14; spacing: 12 }
    }

    ColumnLayout {
        spacing: 2
        Text { text: "Night Light"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 22; font.weight: Font.DemiBold }
        Text { text: "Cyclic color temperature schedule using built-in wlr-gamma-control"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            Text {
                text: "󰖔"
                color: root.enabledVal ? "#F59E0B" : Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 18
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: root.enabledVal ? ("Active · " + root.currentKelvin + "K") : "Off"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Smoothly interpolates between scheduled stops"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }

            TogglePill {
                enabledPill: true
                checked: root.enabledVal
                onToggled: Core.dispatch("nightlight.setEnabled", { enabled: !root.enabledVal })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        // Live Kelvin & intensity status bar (ported from v1)
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6
            readonly property real ratio: root.enabledVal
                ? Math.max(0.0, Math.min(1.0, root.currentIntensity / 100.0))
                : 0.0

            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: "6500K"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                }
                Item { Layout.fillWidth: true }
                Text {
                    text: root.enabledVal
                        ? (root.currentKelvin + "K · " + Math.round(root.currentIntensity) + "%")
                        : "6500K · 0%"
                    color: root.enabledVal ? "#F59E0B" : Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                Item { Layout.fillWidth: true }
                Text {
                    text: "2200K"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                }
            }

            Rectangle {
                id: nlTrack
                Layout.fillWidth: true
                Layout.preferredHeight: 8
                radius: 4
                color: Theme.surfaceContainerHighest
                clip: true

                Rectangle {
                    id: nlFill
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    width: Math.max(parent.parent.ratio > 0.01 ? 8 : 0, nlTrack.width * parent.parent.ratio)
                    radius: 4
                    clip: true
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: "#FBBF24" }
                        GradientStop { position: 1.0; color: "#EA580C" }
                    }
                    Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }

                    // Subtle directional shimmer indicating warming (→) or cooling (←)
                    Rectangle {
                        id: nlShimmer
                        visible: root.enabledVal && root.direction !== 0 && nlFill.width > 16
                        width: 36
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        opacity: 0.48
                        property real progress: 0.0
                        x: root.direction > 0
                            ? (-width + progress * (nlFill.width + width))
                            : (nlFill.width - progress * (nlFill.width + width))
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0.0; color: "transparent" }
                            GradientStop { position: 0.5; color: "#FFFFFF" }
                            GradientStop { position: 1.0; color: "transparent" }
                        }

                        NumberAnimation on progress {
                            running: nlShimmer.visible && root.visible
                            loops: Animation.Infinite
                            from: 0.0
                            to: 1.0
                            duration: 1100
                            easing.type: Easing.InOutSine
                        }
                    }
                }
            }
        }
    }

    // Editable cyclic schedule stops
    SettingCard {
        Text {
            text: "Schedule"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: root.scheduleList

                delegate: Rectangle {
                    id: nlStopRow
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    Layout.preferredHeight: 40
                    radius: 12
                    color: Theme.surfaceContainerHigh

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 8

                        // Editable time (HH:MM)
                        Rectangle {
                            Layout.preferredWidth: 62
                            Layout.preferredHeight: 28
                            radius: 8
                            color: nlTimeEdit.activeFocus ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                            border.width: nlTimeEdit.activeFocus ? 1 : 0
                            border.color: Theme.primary

                            TextInput {
                                id: nlTimeEdit
                                anchors.fill: parent
                                horizontalAlignment: TextInput.AlignHCenter
                                verticalAlignment: TextInput.AlignVCenter
                                text: String(nlStopRow.modelData.time || "20:00")
                                color: Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                                font.weight: Font.Medium
                                maximumLength: 5
                                selectByMouse: true
                                onEditingFinished: Core.dispatch("nightlight.updateStop", {
                                    index: nlStopRow.index,
                                    time: text,
                                    intensity: Number(nlStopRow.modelData.intensity || 0)
                                })
                                Keys.onReturnPressed: { focus = false; editingFinished(); }
                            }
                        }

                        Item { Layout.fillWidth: true }

                        // Decrease intensity (-10%)
                        Rectangle {
                            Layout.preferredWidth: 26; Layout.preferredHeight: 26; radius: 8
                            color: nlMinusM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                            Text { anchors.centerIn: parent; text: "−"; color: Theme.fgSurface; font.pixelSize: 12; font.weight: Font.Bold }
                            MouseArea {
                                id: nlMinusM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                onClicked: Core.dispatch("nightlight.setStopIntensity", {
                                    index: nlStopRow.index,
                                    intensity: Math.max(0, Number(nlStopRow.modelData.intensity || 0) - 10)
                                })
                            }
                        }

                        // Editable percentage (0-100%)
                        Rectangle {
                            Layout.preferredWidth: 54
                            Layout.preferredHeight: 28
                            radius: 8
                            color: nlPctEdit.activeFocus ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                            border.width: nlPctEdit.activeFocus ? 1 : 0
                            border.color: Theme.primary

                            Row {
                                anchors.centerIn: parent
                                spacing: 1
                                TextInput {
                                    id: nlPctEdit
                                    width: 26
                                    horizontalAlignment: TextInput.AlignRight
                                    text: String(nlStopRow.modelData.intensity !== undefined ? nlStopRow.modelData.intensity : 0)
                                    color: "#F59E0B"
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                    font.weight: Font.DemiBold
                                    maximumLength: 3
                                    selectByMouse: true
                                    validator: IntValidator { bottom: 0; top: 100 }
                                    onEditingFinished: Core.dispatch("nightlight.updateStop", {
                                        index: nlStopRow.index,
                                        time: String(nlStopRow.modelData.time || "20:00"),
                                        intensity: parseInt(text, 10) || 0
                                    })
                                    Keys.onReturnPressed: { focus = false; editingFinished(); }
                                }
                                Text {
                                    text: "%"
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                }
                            }
                        }

                        // Increase intensity (+10%)
                        Rectangle {
                            Layout.preferredWidth: 26; Layout.preferredHeight: 26; radius: 8
                            color: nlPlusM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                            Text { anchors.centerIn: parent; text: "+"; color: Theme.fgSurface; font.pixelSize: 12; font.weight: Font.Bold }
                            MouseArea {
                                id: nlPlusM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                onClicked: Core.dispatch("nightlight.setStopIntensity", {
                                    index: nlStopRow.index,
                                    intensity: Math.min(100, Number(nlStopRow.modelData.intensity || 0) + 10)
                                })
                            }
                        }

                        // Remove stop
                        Rectangle {
                            visible: root.scheduleList.length > 1
                            Layout.preferredWidth: 26; Layout.preferredHeight: 26; radius: 8
                            color: nlDelM.containsMouse ? Theme.alpha("#EF4444", 0.25) : "transparent"
                            Text { anchors.centerIn: parent; text: "󰅖"; color: nlDelM.containsMouse ? "#EF4444" : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 11 }
                            MouseArea {
                                id: nlDelM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                onClicked: Core.dispatch("nightlight.removeStop", { index: nlStopRow.index })
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 34
            radius: 12
            color: nlAddM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Text {
                anchors.centerIn: parent
                text: "+ Add schedule"
                color: nlAddM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }

            MouseArea {
                id: nlAddM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Core.dispatch("nightlight.addStop", { time: "21:00", intensity: 50 })
            }
        }
    }
}
