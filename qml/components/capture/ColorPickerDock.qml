import QtQuick
import QtQuick.Layouts
import "../../theme"

// Floating bottom toolbar for Color Picker mode:
// - Gliding HEX / RGB / HSL format switcher with hover format preview tooltip
// - Recent picked color swatches (Shift+Click / Right-Click to multi-pick)
// - Live status / shortcut hint text
Item {
    id: dockRoot

    required property var shot
    property bool dockHovered: dockHover.hovered

    readonly property color bodyColor: Theme.darkMode ? Theme.surfaceContainer : "#2A2422"
    readonly property color bodyFg: Theme.darkMode ? Theme.fgSurface : "#F5F2F0"
    readonly property var recentColors: shot.recentColors || []

    anchors.left: parent.left
    anchors.right: parent.right
    anchors.bottom: parent.bottom
    height: 112

    // Format preview pill centered above the dock while hovering dock buttons
    Rectangle {
        id: dockFormatPreview
        anchors.horizontalCenter: bottomDock.horizontalCenter
        anchors.bottom: bottomDock.top
        anchors.bottomMargin: 10
        width: Math.max(106, dockPreviewRow.implicitWidth + 28)
        height: 36
        radius: height / 2
        color: dockRoot.bodyColor
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.08)

        opacity: (dockHover.hovered && dockRoot.shot.hasSample) ? 1.0 : 0.0
        visible: opacity > 0.01
        Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
        Behavior on width { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }

        Row {
            id: dockPreviewRow
            anchors.centerIn: parent
            spacing: 8

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: 12
                height: 12
                radius: 6
                color: dockRoot.shot.pickedHex
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.35)
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: dockRoot.shot.formatColor(
                    dockRoot.shot.pickedR,
                    dockRoot.shot.pickedG,
                    dockRoot.shot.pickedB,
                    bottomDock.hoveredFormat.length > 0 ? bottomDock.hoveredFormat : dockRoot.shot.colorFormat
                )
                color: dockRoot.bodyFg
                font.family: Theme.fontMono
                font.pixelSize: 13
                font.weight: Font.Medium
                font.letterSpacing: 0.4
            }
        }
    }

    // Bottom floating pill toolbar
    Rectangle {
        id: bottomDock
        property string hoveredFormat: ""
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 28
        implicitWidth: dockRow.implicitWidth + 24
        implicitHeight: dockRow.implicitHeight + 16
        radius: 26
        color: Theme.alpha(Theme.surfaceContainer, 0.94)
        border.width: 1.5
        border.color: Theme.alpha(Theme.outlineVariant, 0.8)

        HoverHandler {
            id: dockHover
            onHoveredChanged: {
                if (!hovered) {
                    hoveredFormatClearTimer.stop();
                    bottomDock.hoveredFormat = "";
                }
            }
        }

        Timer {
            id: hoveredFormatClearTimer
            interval: 140
            onTriggered: bottomDock.hoveredFormat = ""
        }

        // Absorb clicks so toolbar interactions don't sample/pick pixels underneath
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.AllButtons
        }

        RowLayout {
            id: dockRow
            anchors.centerIn: parent
            spacing: 10

            // Format switcher pills (with gliding active indicator)
            Item {
                id: fmtSwitcher
                implicitWidth: fmtRow.implicitWidth
                implicitHeight: 30

                readonly property int activeIndex: Math.max(0, ["hex", "rgb", "hsl"].indexOf(dockRoot.shot.colorFormat))
                readonly property var activeItem: (fmtRepeater.count > activeIndex && fmtRow.width > 0)
                    ? fmtRepeater.itemAt(activeIndex)
                    : null

                Rectangle {
                    id: fmtActivePill
                    x: fmtSwitcher.activeItem ? fmtSwitcher.activeItem.x : 0
                    y: 0
                    width: fmtSwitcher.activeItem ? fmtSwitcher.activeItem.width : 0
                    height: 30
                    radius: 15
                    color: Theme.primaryContainer
                    visible: width > 0

                    Behavior on x { SpringAnimation { spring: 10.0; damping: 0.68; epsilon: 0.4 } }
                    Behavior on width { SpringAnimation { spring: 10.0; damping: 0.68; epsilon: 0.4 } }
                }

                Row {
                    id: fmtRow
                    spacing: 4
                    Repeater {
                        id: fmtRepeater
                        model: ["hex", "rgb", "hsl"]
                        delegate: Item {
                            required property string modelData
                            readonly property bool active: dockRoot.shot.colorFormat === modelData
                            implicitWidth: fmtLbl.implicitWidth + 18
                            implicitHeight: 30

                            // Clean translucent hover overlay (avoids black flash from "transparent")
                            Rectangle {
                                anchors.fill: parent
                                radius: 15
                                color: Theme.alpha(Theme.fgSurface, 0.10)
                                opacity: (!active && fmtM.containsMouse) ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                            }

                            Text {
                                id: fmtLbl
                                anchors.centerIn: parent
                                text: modelData.toUpperCase()
                                color: active ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: active ? Font.Bold : Font.Medium
                            }

                            MouseArea {
                                id: fmtM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: {
                                    hoveredFormatClearTimer.stop();
                                    bottomDock.hoveredFormat = modelData;
                                }
                                onExited: {
                                    if (bottomDock.hoveredFormat === modelData) {
                                        hoveredFormatClearTimer.restart();
                                    }
                                }
                                onClicked: dockRoot.shot.setColorFormat(modelData)
                            }
                        }
                    }
                }
            }

            // Divider when recent colors exist
            Rectangle {
                visible: dockRoot.recentColors.length > 0
                width: 1
                height: 22
                color: Theme.outlineVariant
            }

            // Recent picked colors
            Row {
                visible: dockRoot.recentColors.length > 0
                spacing: 6
                Repeater {
                    model: dockRoot.recentColors
                    delegate: Rectangle {
                        required property string modelData
                        width: 24
                        height: 24
                        radius: 12
                        color: modelData
                        border.width: swatchM.containsMouse ? 2.5 : 1.5
                        border.color: swatchM.containsMouse ? Theme.primary : Theme.alpha(dockRoot.shot.contrastColor(modelData), 0.35)
                        scale: swatchM.pressed ? 0.88 : (swatchM.containsMouse ? 1.12 : 1.0)
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                        MouseArea {
                            id: swatchM
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            cursorShape: Qt.PointingHandCursor
                            onClicked: mouse => {
                                const keepOpen = (mouse.button === Qt.RightButton) || Boolean(mouse.modifiers & Qt.ShiftModifier);
                                dockRoot.shot.copySwatchColor(modelData, keepOpen);
                            }
                        }
                    }
                }
            }

            Rectangle {
                width: 1
                height: 22
                color: Theme.outlineVariant
            }

            // Status / Hint text
            Text {
                text: dockRoot.shot.copiedBadge.length > 0
                    ? dockRoot.shot.copiedBadge
                    : "Click copy  •  Shift+Click multi  •  Tab format  •  Esc"
                color: dockRoot.shot.copiedBadge.length > 0 ? Theme.primary : Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: dockRoot.shot.copiedBadge.length > 0 ? Font.SemiBold : Font.Normal
            }
        }
    }
}
