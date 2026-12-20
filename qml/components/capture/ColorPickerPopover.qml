import QtQuick
import QtQuick.Layouts
import "../../theme"

// Exact v1 color picker popover: preset swatches, eyedropper, rainbow hue bar, custom hex input.
Rectangle {
    id: colorPopover
    required property var shot
    visible: opacity > 0.01
    opacity: colorPopover.shot.colorPickerOpen ? 1.0 : 0.0
    scale: colorPopover.shot.colorPickerOpen ? 1.0 : 0.90
    transformOrigin: Item.Top
    Behavior on opacity { NumberAnimation { duration: 130; easing.type: Easing.OutQuad } }
    Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }

    anchors.topMargin: 8
    height: palCol.implicitHeight + 20
    width: Math.max(264, palCol.implicitWidth + 24)
    radius: 18
    color: Theme.glassSurfaceHigh
    border.width: 1
    border.color: Theme.glassBorder

    MouseArea { anchors.fill: parent }

    ColumnLayout {
        id: palCol
        anchors.centerIn: parent
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: colorPopover.shot.paletteColors
                delegate: Rectangle {
                    required property string modelData
                    Layout.preferredWidth: 22
                    Layout.preferredHeight: 22
                    radius: 11
                    color: modelData
                    border.width: colorPopover.shot.activeColor.toUpperCase() === modelData.toUpperCase() ? 2.5 : 1
                    border.color: colorPopover.shot.activeColor.toUpperCase() === modelData.toUpperCase() ? Theme.primary : Theme.glassBorder
                    scale: cM.containsMouse ? 1.15 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                    MouseArea {
                        id: cM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            colorPopover.shot.activeColor = modelData;
                            colorPopover.shot.colorPickerOpen = false;
                        }
                    }
                }
            }

            Rectangle {
                Layout.preferredWidth: 26
                Layout.preferredHeight: 26
                radius: 8
                color: colorPopover.shot.activeTool === "eyedrop" ? Theme.primary : (eyeM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                Text {
                    anchors.centerIn: parent
                    text: "󰈊"
                    color: colorPopover.shot.activeTool === "eyedrop" ? Theme.fgPrimary : Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 14
                }
                MouseArea {
                    id: eyeM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (colorPopover.shot.activeTool !== "eyedrop") {
                            colorPopover.shot.prevToolBeforeEyedrop = colorPopover.shot.activeTool === "select" ? "pen" : colorPopover.shot.activeTool;
                        }
                        colorPopover.shot.activeTool = "eyedrop";
                        colorPopover.shot.colorPickerOpen = false;
                    }
                }
            }
        }

        Rectangle {
            id: hueBar
            Layout.fillWidth: true
            Layout.preferredHeight: 16
            radius: 8
            border.width: 1
            border.color: Theme.glassBorder
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.00; color: "#FF0000" }
                GradientStop { position: 0.17; color: "#FFFF00" }
                GradientStop { position: 0.33; color: "#00FF00" }
                GradientStop { position: 0.50; color: "#00FFFF" }
                GradientStop { position: 0.67; color: "#0000FF" }
                GradientStop { position: 0.83; color: "#FF00FF" }
                GradientStop { position: 1.00; color: "#FF0000" }
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                function pickHue(mx) {
                    const h = Math.max(0.0, Math.min(1.0, mx / Math.max(1, hueBar.width)));
                    const c = Qt.hsla(h, 0.92, 0.55, 1.0);
                    const toHex = v => Math.round(v * 255).toString(16).padStart(2, "0").toUpperCase();
                    colorPopover.shot.activeColor = "#" + toHex(c.r) + toHex(c.g) + toHex(c.b);
                }
                onPressed: mouse => pickHue(mouse.x)
                onPositionChanged: mouse => { if (pressed) pickHue(mouse.x); }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.preferredWidth: 18
                Layout.preferredHeight: 18
                radius: 6
                color: colorPopover.shot.activeColor
                border.width: 1
                border.color: Theme.glassBorder
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 26
                radius: 8
                color: Theme.surfaceContainerHigh
                border.width: 1
                border.color: hexInput.activeFocus ? Theme.primary : Theme.glassBorder

                TextInput {
                    id: hexInput
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    verticalAlignment: TextInput.AlignVCenter
                    text: colorPopover.shot.activeColor
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                    onEditingFinished: {
                        const v = text.trim();
                        if (/^#[0-9a-fA-F]{6}$/.test(v)) {
                            colorPopover.shot.activeColor = v.toUpperCase();
                        }
                    }
                    onAccepted: {
                        const v = text.trim();
                        if (/^#[0-9a-fA-F]{6}$/.test(v)) {
                            colorPopover.shot.activeColor = v.toUpperCase();
                            colorPopover.shot.colorPickerOpen = false;
                        }
                    }
                }
            }
        }
    }
}
