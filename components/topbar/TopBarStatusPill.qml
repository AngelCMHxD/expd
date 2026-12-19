import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Rectangle {
    id: statusPill
    required property var barWin
    readonly property bool shown: ShellState.isTopBarItemEnabled("status")
    visible: opacity > 0.01 || Layout.preferredWidth > 1
    opacity: shown ? 1.0 : 0.0
    scale: shown ? 1.0 : 0.75
    clip: true
    readonly property bool qsOpen: ShellState.activeOverlay === "quicksettings" && Umbriel.isOverlayOutput(statusPill.barWin.modelData)
    readonly property color iconFg: qsOpen ? Theme.fgPrimary : Theme.fgSurface

    Layout.preferredHeight: 24
    Layout.preferredWidth: shown ? (statusRow.implicitWidth + 14) : 0
    radius: 12
    color: qsOpen
        ? Theme.primary
        : (statusMouse.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent")

    Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
    Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }

    Row {
        id: statusRow
        anchors.centerIn: parent
        spacing: 0

        component StatusIconSlot: Item {
            id: slot
            property bool shown: true
            property real contentW: 14
            property real gapAfter: 7
            property real gapBefore: 0
            default property alias content: inner.data

            visible: opacity > 0.01 || width > 0.5
            height: 16
            width: shown ? (gapBefore + contentW + gapAfter) : 0
            opacity: shown ? 1.0 : 0.0
            scale: shown ? 1.0 : 0.55
            anchors.verticalCenter: parent.verticalCenter

            Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }

            Item {
                id: inner
                x: slot.gapBefore
                width: slot.contentW
                height: parent.height
            }
        }

        // Speaker muted indicator
        StatusIconSlot {
            shown: SystemStatus.muted
            contentW: mutedTxt.implicitWidth
            Text {
                id: mutedTxt
                anchors.centerIn: parent
                text: "󰖁"
                color: statusPill.qsOpen ? Theme.fgPrimary : Theme.error
                font.family: Theme.fontMono
                font.pixelSize: 13
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
        }

        // Mic muted indicator
        StatusIconSlot {
            shown: SystemStatus.micMuted
            contentW: micMutedTxt.implicitWidth
            Text {
                id: micMutedTxt
                anchors.centerIn: parent
                text: "󰍭"
                color: statusPill.qsOpen ? Theme.fgPrimary : Theme.error
                font.family: Theme.fontMono
                font.pixelSize: 13
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
        }

        // Bluetooth vector icon (shown when powered)
        StatusIconSlot {
            shown: SystemStatus.btPowered
            contentW: 13
            Canvas {
                anchors.centerIn: parent
                width: 13
                height: 14
                property color col: statusPill.iconFg
                Behavior on col { ColorAnimation { duration: Motion.fast } }
                onColChanged: requestPaint()
                Component.onCompleted: requestPaint()
                onPaint: {
                    const ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    ctx.strokeStyle = col;
                    ctx.lineWidth = 1.45;
                    ctx.lineCap = "round";
                    ctx.lineJoin = "round";
                    ctx.beginPath();
                    ctx.moveTo(3.2, 4.2);
                    ctx.lineTo(9.8, 9.8);
                    ctx.lineTo(6.5, 12.6);
                    ctx.lineTo(6.5, 1.4);
                    ctx.lineTo(9.8, 4.2);
                    ctx.lineTo(3.2, 9.8);
                    ctx.stroke();
                }
            }
        }

        // Wi-Fi Signal Icon (matches Wi-Fi menu signal levels)
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: SystemStatus.wifiIconForSignal(SystemStatus.wifiSignal)
            color: SystemStatus.wifiConnected ? statusPill.iconFg : Theme.alpha(statusPill.iconFg, 0.45)
            font.family: Theme.fontMono
            font.pixelSize: 15
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }

        // Android 17 / Expressive Horizontal Proportional-Fill Battery Capsule (`[ 85 ]`)
        StatusIconSlot {
            shown: SystemStatus.hasBattery
            contentW: 31
            gapBefore: 7
            gapAfter: 0

            Canvas {
                id: batCanvas
                anchors.centerIn: parent
                width: 31
                height: 15
                property int pct: SystemStatus.batteryPercent
                property bool charging: SystemStatus.batteryCharging
                property bool qsOpen: statusPill.qsOpen
                readonly property real fillW: Math.max(0, Math.min(27, 27 * (pct / 100.0)))
                property color fillCol: qsOpen
                    ? Theme.fgPrimary
                    : (charging ? Theme.primary : (pct <= ShellState.batteryWarnThreshold ? Theme.error : Theme.fgSurface))
                property color emptyCol: Theme.alpha(statusPill.iconFg, 0.28)
                property color strokeCol: Theme.alpha(statusPill.iconFg, 0.55)
                Behavior on fillCol { ColorAnimation { duration: Motion.fast } }
                Behavior on emptyCol { ColorAnimation { duration: Motion.fast } }
                Behavior on strokeCol { ColorAnimation { duration: Motion.fast } }

                onPctChanged: requestPaint()
                onChargingChanged: requestPaint()
                onFillColChanged: requestPaint()
                onStrokeColChanged: requestPaint()
                Component.onCompleted: requestPaint()

                onPaint: {
                    const ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);

                    const bodyW = 27;
                    const bodyH = 14;
                    const y0 = 0.5;
                    const r = 4.2;

                    // Battery positive terminal nub on the right
                    ctx.fillStyle = emptyCol;
                    ctx.beginPath();
                    ctx.roundedRect(bodyW + 1.2, (height - 5.5) / 2, 2.2, 5.5, 1.1, 1.1);
                    ctx.fill();

                    // Clip to rounded battery body
                    ctx.save();
                    ctx.beginPath();
                    ctx.roundedRect(0.5, y0, bodyW, bodyH, r, r);
                    ctx.clip();

                    // Unfilled track
                    ctx.fillStyle = emptyCol;
                    ctx.fillRect(0.5, y0, bodyW, bodyH);

                    // Proportional fill left-to-right
                    ctx.fillStyle = fillCol;
                    ctx.fillRect(0.5, y0, fillW, bodyH);
                    ctx.restore();

                    // Crisp outline around battery capsule
                    ctx.strokeStyle = strokeCol;
                    ctx.lineWidth = 0.9;
                    ctx.beginPath();
                    ctx.roundedRect(0.5, y0, bodyW, bodyH, r, r);
                    ctx.stroke();
                }
            }

            // Dual-color clipped QML Text anchored directly to batCanvas (no manual y offsets)
            Item {
                anchors.top: batCanvas.top
                anchors.bottom: batCanvas.bottom
                x: batCanvas.x + 0.5
                width: batCanvas.fillW
                clip: true

                Text {
                    x: 13.5 - width / 2
                    anchors.verticalCenter: parent.verticalCenter
                    text: SystemStatus.batteryPercent
                    color: statusPill.qsOpen
                        ? Theme.primary
                        : (SystemStatus.batteryCharging
                            ? Theme.fgPrimary
                            : (SystemStatus.batteryPercent <= ShellState.batteryWarnThreshold ? Theme.fgError : Theme.surface))
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Bold
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }

            Item {
                anchors.top: batCanvas.top
                anchors.bottom: batCanvas.bottom
                x: batCanvas.x + 0.5 + batCanvas.fillW
                width: Math.max(0, 27 - batCanvas.fillW)
                clip: true

                Text {
                    x: 13.5 - batCanvas.fillW - width / 2
                    anchors.verticalCenter: parent.verticalCenter
                    text: SystemStatus.batteryPercent
                    color: statusPill.iconFg
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Bold
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }
        }

        // Charging lightning bolt indicator (unmistakable regardless of theme color)
        StatusIconSlot {
            shown: SystemStatus.hasBattery && SystemStatus.batteryCharging
            contentW: 9
            gapBefore: 3
            gapAfter: 0

            Canvas {
                anchors.centerIn: parent
                width: 9
                height: 14
                property color col: statusPill.qsOpen ? Theme.fgPrimary : Theme.primary
                Behavior on col { ColorAnimation { duration: Motion.fast } }
                onColChanged: requestPaint()
                Component.onCompleted: requestPaint()
                onPaint: {
                    const ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    ctx.fillStyle = col;
                    ctx.beginPath();
                    ctx.moveTo(5.6, 1.0);
                    ctx.lineTo(1.2, 7.8);
                    ctx.lineTo(4.4, 7.8);
                    ctx.lineTo(3.4, 13.0);
                    ctx.lineTo(7.8, 6.2);
                    ctx.lineTo(4.6, 6.2);
                    ctx.closePath();
                    ctx.fill();
                }
            }
        }
    }

    MouseArea {
        id: statusMouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: mouse => {
            if (mouse.button === Qt.RightButton) {
                ShellState.cycleDockMode();
            } else {
                ShellState.toggleOverlay("quicksettings", statusPill.barWin.outputName);
            }
        }
    }
}
