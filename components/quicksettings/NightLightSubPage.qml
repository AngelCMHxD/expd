import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: nlPage
    property bool isActive: false
    Layout.fillWidth: true
    spacing: 8

    // Missing Night Light backend hint banner
    Rectangle {
        visible: !ShellState.nightLightBackend
        Layout.fillWidth: true
        Layout.preferredHeight: nlMissingRow.implicitHeight + 14
        radius: 14
        color: Theme.alpha(Theme.error, 0.14)
        border.width: 1
        border.color: Theme.alpha(Theme.error, 0.35)

        RowLayout {
            id: nlMissingRow
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8

            Text { text: "󰀨"; color: Theme.error; font.family: Theme.fontMono; font.pixelSize: 14 }
            Text {
                Layout.fillWidth: true
                text: "Install `wl-gammarelay-rs` or `gammastep` to enable Night Light"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
                wrapMode: Text.WordWrap
            }
        }
    }

    // Master toggle + live Kelvin readout
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 46
        radius: 16
        color: Theme.surfaceContainerHigh
        opacity: ShellState.nightLightBackend ? 1.0 : 0.48

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 12
            spacing: 8

            Text {
                text: "󰖔"
                color: (ShellState.nightLightEnabled && ShellState.nightLightBackend) ? "#F59E0B" : Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 16
            }
            Text {
                Layout.fillWidth: true
                text: !ShellState.nightLightBackend
                    ? "No Night Light backend"
                    : (ShellState.nightLightEnabled ? ("Active · " + ShellState.nightLightCurrentKelvin + "K") : "Off")
                color: !ShellState.nightLightBackend ? Theme.fgSurfaceVariant : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Rectangle {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 24
                radius: 12
                color: (ShellState.nightLightEnabled && ShellState.nightLightBackend) ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: (ShellState.nightLightEnabled && ShellState.nightLightBackend) ? (parent.width - width - 3) : 3
                    width: 18; height: 18; radius: 9
                    color: (ShellState.nightLightEnabled && ShellState.nightLightBackend) ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }
                MouseArea {
                    anchors.fill: parent
                    enabled: ShellState.nightLightBackend.length > 0
                    cursorShape: ShellState.nightLightBackend ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: ShellState.nightLightEnabled = !ShellState.nightLightEnabled
                }
            }
        }
    }

    // Live Kelvin & intensity status bar
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 54
        radius: 16
        color: Theme.surfaceContainerHigh

        readonly property real ratio: ShellState.nightLightEnabled
            ? Math.max(0.0, Math.min(1.0, ShellState.nightLightCurrentIntensity / 100.0))
            : 0.0

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            anchors.topMargin: 9
            anchors.bottomMargin: 9
            spacing: 6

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
                    text: ShellState.nightLightEnabled
                        ? (ShellState.nightLightCurrentKelvin + "K · " + Math.round(ShellState.nightLightCurrentIntensity) + "%")
                        : "6500K · 0%"
                    color: ShellState.nightLightEnabled ? "#F59E0B" : Theme.fgSurfaceVariant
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
                    width: Math.max(parent.parent.parent.ratio > 0.01 ? 8 : 0, nlTrack.width * parent.parent.parent.ratio)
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
                        visible: ShellState.nightLightEnabled && ShellState.nightLightDirection !== 0 && nlFill.width > 16
                        width: 36
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        opacity: 0.48
                        property real progress: 0.0
                        x: ShellState.nightLightDirection > 0
                            ? (-width + progress * (nlFill.width + width))
                            : (nlFill.width - progress * (nlFill.width + width))
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0.0; color: "transparent" }
                            GradientStop { position: 0.5; color: "#FFFFFF" }
                            GradientStop { position: 1.0; color: "transparent" }
                        }

                        NumberAnimation on progress {
                            running: nlShimmer.visible && nlPage.isActive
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

    // Editable schedule stops
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 4

        Repeater {
            model: ShellState.nightLightSchedule

            delegate: Rectangle {
                id: nlStopRow
                required property var modelData
                required property int index
                Layout.fillWidth: true
                Layout.preferredHeight: 38
                radius: 12
                color: Theme.surfaceContainerHigh

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 8
                    spacing: 6

                    // Editable time (HH:MM)
                    Rectangle {
                        Layout.preferredWidth: 58
                        Layout.preferredHeight: 26
                        radius: 8
                        color: nlTimeEdit.activeFocus ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                        border.width: nlTimeEdit.activeFocus ? 1 : 0
                        border.color: Theme.primary

                        TextInput {
                            id: nlTimeEdit
                            anchors.fill: parent
                            verticalAlignment: TextInput.AlignVCenter
                            horizontalAlignment: TextInput.AlignHCenter
                            text: nlStopRow.modelData.time
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            maximumLength: 5
                            selectByMouse: true
                            onEditingFinished: ShellState.updateNightLightStop(nlStopRow.index, text, nlStopRow.modelData.intensity)
                        }
                    }

                    Text {
                        text: ShellState.kelvinForIntensity(nlStopRow.modelData.intensity) + "K"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                    }

                    Item { Layout.fillWidth: true }

                    // Decrease intensity (-10%)
                    Rectangle {
                        Layout.preferredWidth: 24; Layout.preferredHeight: 24; radius: 8
                        color: nlMinusM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                        Text { anchors.centerIn: parent; text: "−"; color: Theme.fgSurface; font.pixelSize: 12; font.weight: Font.Bold }
                        MouseArea {
                            id: nlMinusM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                            onClicked: ShellState.setNightLightStopIntensity(nlStopRow.index, nlStopRow.modelData.intensity - 10)
                        }
                    }

                    // Editable percentage (0-100%)
                    Rectangle {
                        Layout.preferredWidth: 50
                        Layout.preferredHeight: 26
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
                                text: String(nlStopRow.modelData.intensity)
                                color: "#F59E0B"
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                maximumLength: 3
                                selectByMouse: true
                                validator: IntValidator { bottom: 0; top: 100 }
                                onEditingFinished: ShellState.updateNightLightStop(nlStopRow.index, nlStopRow.modelData.time, parseInt(text, 10))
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
                        Layout.preferredWidth: 24; Layout.preferredHeight: 24; radius: 8
                        color: nlPlusM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                        Text { anchors.centerIn: parent; text: "+"; color: Theme.fgSurface; font.pixelSize: 12; font.weight: Font.Bold }
                        MouseArea {
                            id: nlPlusM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                            onClicked: ShellState.setNightLightStopIntensity(nlStopRow.index, nlStopRow.modelData.intensity + 10)
                        }
                    }

                    // Remove stop
                    Rectangle {
                        visible: ShellState.nightLightSchedule.length > 1
                        Layout.preferredWidth: 24; Layout.preferredHeight: 24; radius: 8
                        color: nlDelM.containsMouse ? Theme.alpha("#EF4444", 0.25) : "transparent"
                        Text { anchors.centerIn: parent; text: "󰅖"; color: nlDelM.containsMouse ? "#EF4444" : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 11 }
                        MouseArea {
                            id: nlDelM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                            onClicked: ShellState.removeNightLightStop(nlStopRow.index)
                        }
                    }
                }
            }
        }

        // Simple "+ Add schedule" button
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 34
            Layout.topMargin: 4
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
                onClicked: ShellState.addNightLightStop("21:00", 50)
            }
        }
    }
}
