import QtQuick
import QtQuick.Layouts
import "../../theme"

Rectangle {
    id: statusPill
    required property var barWin

    readonly property var aud: Core.audio || ({})
    readonly property var net: Core.network || ({})
    readonly property var bt: Core.bluetooth || ({})
    readonly property var bat: Core.battery || ({})

    readonly property bool qsOpen: barWin.activeOverlay === "qs"
    readonly property color iconFg: qsOpen ? Theme.fgPrimary : Theme.fgSurface

    Layout.preferredHeight: 24
    Layout.preferredWidth: statusRow.implicitWidth + 14
    radius: 12
    color: qsOpen
        ? Theme.primary
        : (statusMouse.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent")

    Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }

    function wifiIconFor(netObj) {
        if (netObj.ethernetConnected) return "󰈀";
        if (!netObj.wifiEnabled) return "󰤭";
        if (!netObj.wifiConnected) return "󰤯";
        const s = Number(netObj.wifiStrength || 0);
        if (s >= 75) return "󰤨";
        if (s >= 50) return "󰤥";
        if (s >= 25) return "󰤢";
        return "󰤟";
    }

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
            shown: Boolean(statusPill.aud.muted)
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
            shown: Boolean(statusPill.aud.micMuted)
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

        // Bluetooth vector icon
        StatusIconSlot {
            shown: Boolean(statusPill.bt.powered)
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

        // Wi-Fi Signal Icon
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: statusPill.wifiIconFor(statusPill.net)
            color: (statusPill.net.wifiConnected || statusPill.net.ethernetConnected)
                ? statusPill.iconFg
                : Theme.alpha(statusPill.iconFg, 0.45)
            font.family: Theme.fontMono
            font.pixelSize: 15
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }

        // Android 17 Proportional-Fill Battery Capsule (`[ 85 ]`)
        StatusIconSlot {
            shown: Boolean(statusPill.bat.hasBattery)
            contentW: 31
            gapBefore: 7
            gapAfter: 0

            Canvas {
                id: batCanvas
                anchors.centerIn: parent
                width: 31
                height: 15
                property int pct: Number(statusPill.bat.percent || 0)
                property bool charging: Boolean(statusPill.bat.charging)
                property bool qsOpen: statusPill.qsOpen
                readonly property real fillW: Math.max(0, Math.min(27, 27 * (pct / 100.0)))
                property color fillCol: qsOpen
                    ? Theme.fgPrimary
                    : (charging ? Theme.primary : (pct <= 15 ? Theme.error : Theme.fgSurface))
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

                    ctx.fillStyle = emptyCol;
                    ctx.beginPath();
                    ctx.roundedRect(bodyW + 1.2, (height - 5.5) / 2, 2.2, 5.5, 1.1, 1.1);
                    ctx.fill();

                    ctx.save();
                    ctx.beginPath();
                    ctx.roundedRect(0.5, y0, bodyW, bodyH, r, r);
                    ctx.clip();

                    ctx.fillStyle = emptyCol;
                    ctx.fillRect(0.5, y0, bodyW, bodyH);

                    ctx.fillStyle = fillCol;
                    ctx.fillRect(0.5, y0, fillW, bodyH);
                    ctx.restore();

                    ctx.strokeStyle = strokeCol;
                    ctx.lineWidth = 0.9;
                    ctx.beginPath();
                    ctx.roundedRect(0.5, y0, bodyW, bodyH, r, r);
                    ctx.stroke();
                }
            }

            // Dual-color clipped percentage inside capsule
            Item {
                anchors.top: batCanvas.top
                anchors.bottom: batCanvas.bottom
                x: batCanvas.x + 0.5
                width: batCanvas.fillW
                clip: true

                Text {
                    x: 13.5 - width / 2
                    anchors.verticalCenter: parent.verticalCenter
                    text: batCanvas.pct
                    color: statusPill.qsOpen
                        ? Theme.primary
                        : (batCanvas.charging ? Theme.fgPrimary : (batCanvas.pct <= 15 ? Theme.fgError : Theme.surface))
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
                    text: batCanvas.pct
                    color: statusPill.iconFg
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Bold
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }
        }

        // Charging lightning bolt
        StatusIconSlot {
            shown: Boolean(statusPill.bat.hasBattery) && Boolean(statusPill.bat.charging)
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
                const cur = (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup";
                const next = cur === "popup" ? "always" : (cur === "always" ? "off" : "popup");
                Core.dispatch("dock.setMode", { mode: next });
            } else {
                statusPill.barWin.toggleOverlay("qs");
            }
        }
    }
}
