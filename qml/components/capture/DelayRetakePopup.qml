import QtQuick
import QtQuick.Layouts
import "../../theme"

// One-shot screenshot delay & retake popup anchored above the bottom action toolbar.
Rectangle {
    id: delayPopup

    required property var shot
    visible: shot.delayPopupOpen
    anchors.bottomMargin: 10
    width: 260
    height: delayPopCol.implicitHeight + 20
    radius: 20
    color: Theme.glassSurfaceHigh
    border.width: 1
    border.color: Theme.glassBorder

    // Slide/pop entrance matching the toolbar spring feel
    opacity: visible ? 1.0 : 0.0
    transform: Translate {
        y: delayPopup.visible ? 0 : 12
        Behavior on y { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
    }
    Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }

    // Block clicks from falling through to the selection canvas
    MouseArea { anchors.fill: parent }

    ColumnLayout {
        id: delayPopCol
        anchors.fill: parent
        anchors.margins: 12
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text { text: "󰔛"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 15 }
            Text {
                Layout.fillWidth: true
                text: "Delay"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }
            Rectangle {
                Layout.preferredWidth: 58
                Layout.preferredHeight: 24
                radius: 12
                color: Theme.surfaceContainerHighest
                border.width: retakeDelayInput.activeFocus ? 1.5 : 0
                border.color: Theme.primary
                Row {
                    anchors.centerIn: parent
                    spacing: 1
                    TextInput {
                        id: retakeDelayInput
                        width: Math.max(14, contentWidth + 2)
                        text: String(delayPopup.shot.retakeDelay)
                        color: Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        horizontalAlignment: Text.AlignRight
                        validator: DoubleValidator { bottom: 0; top: 9999; decimals: 2; notation: DoubleValidator.StandardNotation }
                        selectByMouse: true
                        onEditingFinished: {
                            const n = parseFloat(text.replace(",", "."));
                            delayPopup.shot.retakeDelay = isNaN(n) ? 0 : Math.max(0, Math.round(n * 100) / 100);
                            text = String(delayPopup.shot.retakeDelay);
                        }
                        Keys.onReturnPressed: focus = false
                        Keys.onEscapePressed: {
                            text = String(delayPopup.shot.retakeDelay);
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

        // Slider (0 - 10s, 0.1s steps)
        Item {
            id: sliderItem
            Layout.fillWidth: true
            Layout.preferredHeight: 24
            readonly property real ratio: Math.max(0, Math.min(1, delayPopup.shot.retakeDelay / 10.0))

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width
                height: 6
                radius: 3
                color: Theme.surfaceContainerHighest
                Rectangle {
                    width: parent.width * sliderItem.ratio
                    height: parent.height
                    radius: 3
                    color: Theme.primary
                }
            }

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                x: Math.max(0, Math.min(parent.width - width, parent.width * sliderItem.ratio - width / 2))
                width: 4
                height: 20
                radius: 2
                color: Theme.primary
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                function updateFromMouse(mx) {
                    const r = Math.max(0, Math.min(1, mx / Math.max(1, width)));
                    delayPopup.shot.retakeDelay = Math.round(r * 100) / 10;
                }
                onPressed: mouse => updateFromMouse(mouse.x)
                onPositionChanged: mouse => { if (pressed) updateFromMouse(mouse.x); }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 34
            radius: 17
            color: retakeBtnM.containsMouse ? Qt.lighter(Theme.primary, 1.1) : Theme.primary
            scale: retakeBtnM.pressed ? 0.96 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Row {
                anchors.centerIn: parent
                spacing: 6
                Text { text: "󰑐"; color: Theme.fgPrimary; font.family: Theme.fontMono; font.pixelSize: 14 }
                Text { text: "Retake"; color: Theme.fgPrimary; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
            }
            MouseArea {
                id: retakeBtnM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: delayPopup.shot.retakeWithDelay(delayPopup.shot.retakeDelay)
            }
        }
    }
}
