import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    Layout.fillWidth: true
    spacing: 12

    // Wallpapers folder path + folder picker
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 5

        Text {
            text: "Wallpapers folder"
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
                border.width: wpDirInput.activeFocus ? 1.5 : 1
                border.color: wpDirInput.activeFocus ? Theme.primary : Theme.glassBorder

                TextInput {
                    id: wpDirInput
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    clip: true
                    text: ShellState.wallpapersDir
                    onEditingFinished: {
                        const v = text.trim();
                        ShellState.wallpapersDir = v.length > 0 ? v : "~/Pictures/Wallpapers";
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
                color: (ShellState.hasZenity && pickWpM.containsMouse) ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                scale: (ShellState.hasZenity && pickWpM.pressed) ? 0.9 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text { anchors.centerIn: parent; text: "󰉋"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                MouseArea {
                    id: pickWpM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: ShellState.hasZenity ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: ShellState.pickWallpapersFolder()
                }
            }
        }
    }

    // Missing awww banner with one-click install
    InstallDepBanner {
        visible: !ShellState.hasAwww
        message: "Install `awww` to enable animated wallpapers"
        packages: ["awww"]
        label: "awww"
    }

    // Engine & Auto-rotate toggles
    Column {
        Layout.fillWidth: true
        spacing: 3

        Rectangle {
            width: parent.width
            height: 46
            topLeftRadius: 18; topRightRadius: 18
            bottomLeftRadius: 6; bottomRightRadius: 6
            color: Theme.surfaceContainerHigh
            opacity: ShellState.hasAwww ? 1.0 : 0.48

            // Tooltip when awww is missing
            Rectangle {
                visible: !ShellState.hasAwww && awwwToggleM.containsMouse
                z: 10
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.top
                anchors.bottomMargin: 4
                width: Math.min(parent.width, awwwTipTxt.implicitWidth + 18)
                height: awwwTipTxt.implicitHeight + 10
                radius: 10
                color: Theme.surfaceContainerHighest
                border.width: 1
                border.color: Theme.glassBorder

                Text {
                    id: awwwTipTxt
                    anchors.centerIn: parent
                    textFormat: Text.StyledText
                    text: Theme.formatCode("Install `awww` to enable animated wallpapers")
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                Text {
                    Layout.fillWidth: true
                    text: ShellState.hasAwww ? "Animated wallpaper (awww)" : "Animated wallpaper (install awww)"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: (ShellState.hasAwww && Wallpaper.useAwww) ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: (ShellState.hasAwww && Wallpaper.useAwww) ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: (ShellState.hasAwww && Wallpaper.useAwww) ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                id: awwwToggleM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: ShellState.hasAwww ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: if (ShellState.hasAwww) Wallpaper.toggleAwww()
            }
        }

        Rectangle {
            width: parent.width
            height: 54
            topLeftRadius: 6; topRightRadius: 6
            bottomLeftRadius: 18; bottomRightRadius: 18
            color: Theme.surfaceContainerHigh

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text {
                        Layout.fillWidth: true
                        text: "Automatic Rotation"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Cycle wallpapers automatically on a timer"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                    }
                }
                Rectangle {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 24
                    radius: 12
                    color: Wallpaper.autoRotate ? Theme.primary : Theme.surfaceContainerHighest
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: Wallpaper.autoRotate ? (parent.width - width - 3) : 3
                        width: 18; height: 18; radius: 9
                        color: Wallpaper.autoRotate ? Theme.fgPrimary : Theme.fgSurfaceVariant
                        Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    }
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: Wallpaper.autoRotate = !Wallpaper.autoRotate
            }
        }
    }

    // Order (Random | Alphabetical)
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 5

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1
            Text {
                text: "Order"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }
            Text {
                text: "Pick wallpapers randomly or alphabetically"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            Repeater {
                model: [
                    { id: "random", label: "Random" },
                    { id: "alphabetical", label: "Alphabetical" }
                ]

                delegate: Rectangle {
                    required property var modelData
                    readonly property bool selected: ShellState.rotateOrder === modelData.id
                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    radius: selected ? 17 : 10
                    color: selected ? Theme.primary : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }

                    Text {
                        anchors.centerIn: parent
                        text: modelData.label
                        color: selected ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: selected ? Font.DemiBold : Font.Medium
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellState.rotateOrder = modelData.id
                    }
                }
            }
        }
    }

    // Rotation Interval (presets + expandable Custom 10s stepper row)
    ColumnLayout {
        id: rotIntSecCol
        Layout.fillWidth: true
        spacing: 6

        property bool customOpen: [60, 300, 900, 1800, 3600].indexOf(ShellState.rotateIntervalSec) === -1

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1
            Text {
                text: "Rotation Interval"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }
            Text {
                text: "Time between wallpaper changes"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            Repeater {
                model: [
                    { sec: 60, label: "1m" },
                    { sec: 300, label: "5m" },
                    { sec: 900, label: "15m" },
                    { sec: 1800, label: "30m" },
                    { sec: 3600, label: "1h" },
                    { sec: -1, label: "Custom" }
                ]

                delegate: Rectangle {
                    required property var modelData
                    readonly property bool isCustomBtn: modelData.sec === -1
                    readonly property bool selected: isCustomBtn
                        ? rotIntSecCol.customOpen
                        : (!rotIntSecCol.customOpen && ShellState.rotateIntervalSec === modelData.sec)

                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    radius: selected ? 17 : 10
                    color: selected ? Theme.primary : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }

                    Text {
                        anchors.centerIn: parent
                        text: modelData.label
                        color: selected ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: selected ? Font.DemiBold : Font.Medium
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (isCustomBtn) {
                                rotIntSecCol.customOpen = true;
                            } else {
                                rotIntSecCol.customOpen = false;
                                ShellState.rotateIntervalSec = modelData.sec;
                            }
                        }
                    }
                }
            }
        }

        // Smoothly expanding Custom interval row (±10s step or direct seconds input)
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: rotIntSecCol.customOpen ? 38 : 0
            clip: true
            opacity: rotIntSecCol.customOpen ? 1.0 : 0.0
            Behavior on Layout.preferredHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutQuad } }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 36
                radius: 18
                color: Theme.surfaceContainerHigh
                border.width: secInput.activeFocus ? 1.5 : 1
                border.color: secInput.activeFocus ? Theme.primary : Theme.glassBorder

                RowLayout {
                    anchors.fill: parent
                    spacing: 0

                    Rectangle {
                        Layout.preferredWidth: 42
                        Layout.fillHeight: true
                        radius: 18
                        color: decSecM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                        Text { anchors.centerIn: parent; text: "−10s"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold }
                        MouseArea {
                            id: decSecM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: ShellState.rotateIntervalSec = Math.max(10, ShellState.rotateIntervalSec - 10)
                        }
                    }

                    TextInput {
                        id: secInput
                        Layout.fillWidth: true
                        horizontalAlignment: TextInput.AlignHCenter
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        text: ShellState.rotateIntervalSec + "s"
                        onActiveFocusChanged: {
                            if (activeFocus) text = String(ShellState.rotateIntervalSec);
                            else {
                                const n = parseInt(text.replace(/[^0-9]/g, ""), 10);
                                if (!isNaN(n) && n >= 10) ShellState.rotateIntervalSec = n;
                                text = ShellState.rotateIntervalSec + "s";
                            }
                        }
                        Keys.onReturnPressed: focus = false
                    }

                    Rectangle {
                        Layout.preferredWidth: 42
                        Layout.fillHeight: true
                        radius: 18
                        color: incSecM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                        Text { anchors.centerIn: parent; text: "+10s"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold }
                        MouseArea {
                            id: incSecM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: ShellState.rotateIntervalSec = ShellState.rotateIntervalSec + 10
                        }
                    }
                }
            }
        }
    }

    // Matugen Color Scheme Style
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 6

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1
            Text {
                text: "Color Scheme"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }
            Text {
                text: "Matugen palette generation style"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: [
                    { id: "scheme-tonal-spot", label: "Tonal Spot" },
                    { id: "scheme-expressive", label: "Expressive" },
                    { id: "scheme-vibrant", label: "Vibrant" },
                    { id: "scheme-fidelity", label: "Fidelity" },
                    { id: "scheme-content", label: "Content" },
                    { id: "scheme-fruit-salad", label: "Fruit Salad" },
                    { id: "scheme-rainbow", label: "Rainbow" },
                    { id: "scheme-neutral", label: "Neutral" },
                    { id: "scheme-monochrome", label: "Monochrome" }
                ]

                delegate: Rectangle {
                    required property var modelData
                    readonly property bool selected: ShellState.matugenScheme === modelData.id
                    height: 28
                    width: schTxt.implicitWidth + 18
                    radius: 14
                    color: selected
                        ? Theme.primary
                        : (schM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Text {
                        id: schTxt
                        anchors.centerIn: parent
                        text: modelData.label
                        color: selected ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: selected ? Font.DemiBold : Font.Medium
                    }

                    MouseArea {
                        id: schM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellState.matugenScheme = modelData.id
                    }
                }
            }
        }
    }

    // Bottom actions: Next wallpaper + Open picker
    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 36
            radius: 18
            color: Theme.primary
            scale: nextWpM.pressed ? 0.96 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

            Text {
                anchors.centerIn: parent
                text: "󰒝  Next wallpaper"
                color: Theme.fgPrimary
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }

            MouseArea {
                id: nextWpM
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: Wallpaper.nextWallpaper()
            }
        }

        Rectangle {
            Layout.preferredHeight: 36
            Layout.preferredWidth: browseWpTxt.implicitWidth + 24
            radius: 18
            color: browseWpM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Text {
                id: browseWpTxt
                anchors.centerIn: parent
                text: "󰸉  Browse"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }

            MouseArea {
                id: browseWpM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.toggleOverlay("wallpapers")
            }
        }
    }
}
