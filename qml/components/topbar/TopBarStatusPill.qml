import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

// TopBar status cluster using the GTK4 rounded-stroke + soft-inner-fill vector icon set
// and rounded-shell proportional inner-fill Battery capsule, with smooth spring slots.
Rectangle {
    id: statusPill
    required property var barWin

    readonly property var cfg: Core.config || ({})
    readonly property bool showAudio: cfg.statusShowAudio !== undefined ? Boolean(cfg.statusShowAudio) : true
    readonly property bool showNetwork: cfg.statusShowNetwork !== undefined ? Boolean(cfg.statusShowNetwork) : true
    readonly property bool showBluetooth: cfg.statusShowBluetooth !== undefined ? Boolean(cfg.statusShowBluetooth) : true
    readonly property bool showBattery: cfg.statusShowBattery !== undefined ? Boolean(cfg.statusShowBattery) : true
    readonly property bool showBatteryPct: Boolean(cfg.statusShowBatteryPct)
    readonly property bool showVolumePct: Boolean(cfg.statusShowVolumePct)

    readonly property var aud: Core.audio || ({})
    readonly property var net: Core.network || ({})
    readonly property var bt: Core.bluetooth || ({})
    readonly property var bat: Core.battery || ({})

    readonly property bool qsOpen: barWin.activeOverlay === "qs"
    property color iconFg: qsOpen ? Theme.fgPrimary : barWin.pillFgColor("status", Theme.fgSurface, "none")
    property color iconAccent: qsOpen ? Theme.fgPrimary : Theme.primary
    property color iconErr: qsOpen ? Theme.fgPrimary : Theme.error

    Behavior on iconFg { ColorAnimation { duration: Motion.fast } }
    Behavior on iconAccent { ColorAnimation { duration: Motion.fast } }
    Behavior on iconErr { ColorAnimation { duration: Motion.fast } }

    Layout.preferredHeight: 24
    Layout.preferredWidth: Math.ceil(statusRow.implicitWidth) + 14
    radius: (cfg.barPillRadius !== undefined && Number(cfg.barPillRadius) >= 0) ? Math.min(12, Number(cfg.barPillRadius)) : 12
    color: qsOpen
        ? Theme.primary
        : (statusMouse.containsMouse
            ? Theme.alpha(Theme.surfaceContainerHigh, 0.75)
            : barWin.pillBgColor("status", "transparent", "none"))
    border.width: qsOpen ? 0 : barWin.pillBorderWidth("status", "none")
    border.color: barWin.pillBorderColor("status", Theme.glassBorder, "none")

    Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }

    Row {
        id: statusRow
        x: Math.round((parent.width - width) / 2)
        y: Math.round((parent.height - height) / 2)
        spacing: 0

        component StatusIconSlot: Item {
            id: slot
            property bool shown: true
            property real contentW: 16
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
                x: Math.round(slot.gapBefore)
                width: slot.contentW
                height: parent.height
            }
        }

        // 1. Optional Mic Muted icon
        StatusIconSlot {
            shown: statusPill.showAudio && Boolean(statusPill.aud.micMuted)
            contentW: 16
            gapAfter: 7
            VectorIcon {
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                name: "mic"
                iconSize: 16
                color: statusPill.iconErr
                stateMuted: true
            }
        }

        // 2. Network icon (Wi-Fi or Ethernet)
        StatusIconSlot {
            shown: statusPill.showNetwork
            contentW: 16
            gapAfter: 0
            VectorIcon {
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                name: Boolean(statusPill.net.ethernetConnected) ? "ethernet" : "wifi"
                iconSize: 16
                color: statusPill.iconFg
                accentColor: statusPill.iconAccent
                stateEnabled: Boolean(statusPill.net.wifiEnabled)
                stateConnected: Boolean(statusPill.net.wifiConnected)
                stateStrength: Number(statusPill.net.wifiStrength || 0)
            }
        }

        // 3. Optional Bluetooth icon (with animated accent dots when connected)
        StatusIconSlot {
            id: btSlot
            readonly property bool btConn: Boolean(statusPill.bt.connectedName && String(statusPill.bt.connectedName).length > 0)
            property real connAnim: btConn ? 1.0 : 0.0
            Behavior on connAnim { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.01 } }

            shown: statusPill.showBluetooth && Boolean(statusPill.bt.available && statusPill.bt.powered)
            contentW: 10 + 5 * connAnim
            gapBefore: statusPill.showNetwork ? 7 : 0
            gapAfter: 0

            VectorIcon {
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                name: "bluetooth"
                iconSize: 16
                color: statusPill.iconFg
                accentColor: statusPill.iconAccent
                statePowered: true
                stateConnT: btSlot.connAnim
            }
        }

        // 4. Speaker / Volume icon
        StatusIconSlot {
            shown: statusPill.showAudio
            contentW: statusPill.showVolumePct ? (16 + 3 + volPctTxt.implicitWidth) : 16
            gapBefore: (statusPill.showNetwork || (statusPill.showBluetooth && Boolean(statusPill.bt.available && statusPill.bt.powered))) ? 7 : 0
            gapAfter: 0
            Row {
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                spacing: 3
                VectorIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: "volume"
                    iconSize: 16
                    color: statusPill.iconFg
                    errorColor: statusPill.iconErr
                    stateVolume: Number(statusPill.aud.volume || 0)
                    stateMuted: Boolean(statusPill.aud.muted)
                }
                Text {
                    id: volPctTxt
                    visible: statusPill.showVolumePct
                    anchors.verticalCenter: parent.verticalCenter
                    text: Math.round(Number(statusPill.aud.volume || 0) * 100) + "%"
                    color: statusPill.iconFg
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
            }
        }

        // 5. Optional Rounded-Shell Proportional Inner-Fill Battery icon (exact GTK4 style)
        StatusIconSlot {
            shown: statusPill.showBattery && Boolean(statusPill.bat.hasBattery)
            contentW: statusPill.showBatteryPct ? (27 + 4 + batPctTxt.implicitWidth) : 27
            gapBefore: 8
            gapAfter: 0

            Row {
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                spacing: 4
                Item {
                    id: batWrap
                    anchors.verticalCenter: parent.verticalCenter
                    readonly property real dpr: Math.max(1.0, Number(Screen.devicePixelRatio || 1.0))
                    onDprChanged: batCanvas.requestPaint()
                    width: 27
                    height: 16

                    Canvas {
                        id: batCanvas
                        width: Math.max(1, Math.round(batWrap.width * batWrap.dpr))
                        height: Math.max(1, Math.round(batWrap.height * batWrap.dpr))
                        transformOrigin: Item.TopLeft
                        scale: batWrap.width / width
                        antialiasing: true
                        smooth: true

                property int pct: Math.max(0, Math.min(100, Number(statusPill.bat.percent || 0)))
                property real fillFrac: pct / 100.0
                property bool charging: Boolean(statusPill.bat.charging)
                property real boltT: charging ? 1.0 : 0.0
                property color fgCol: statusPill.iconFg
                property color accCol: statusPill.iconAccent
                property bool activePill: statusPill.qsOpen

                Behavior on fillFrac { SpringAnimation { spring: Motion.morphSpring; damping: 0.92; epsilon: 0.004 } }
                Behavior on boltT { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }

                onFillFracChanged: requestPaint()
                onChargingChanged: requestPaint()
                onBoltTChanged: requestPaint()
                onFgColChanged: requestPaint()
                onAccColChanged: requestPaint()
                onActivePillChanged: requestPaint()
                onWidthChanged: requestPaint()
                Component.onCompleted: requestPaint()

                function roundedRect(ctx, x, y, w, h, r) {
                    const rad = Math.min(r, w / 2, h / 2);
                    ctx.beginPath();
                    ctx.moveTo(x + rad, y);
                    ctx.lineTo(x + w - rad, y);
                    ctx.quadraticCurveTo(x + w, y, x + w, y + rad);
                    ctx.lineTo(x + w, y + h - rad);
                    ctx.quadraticCurveTo(x + w, y + h, x + w - rad, y + h);
                    ctx.lineTo(x + rad, y + h);
                    ctx.quadraticCurveTo(x, y + h, x, y + h - rad);
                    ctx.lineTo(x, y + rad);
                    ctx.quadraticCurveTo(x, y, x + rad, y);
                    ctx.closePath();
                }

                function boltPath(ctx) {
                    // Centered around (0, 0), ~7px wide x 10px tall
                    ctx.beginPath();
                    ctx.moveTo(0.8, -5.0);
                    ctx.lineTo(-3.2, 0.5);
                    ctx.lineTo(-0.3, 0.5);
                    ctx.lineTo(-1.0, 5.0);
                    ctx.lineTo(3.2, -0.7);
                    ctx.lineTo(0.3, -0.7);
                    ctx.closePath();
                }

                onPaint: {
                    const ctx = getContext("2d");
                    ctx.setTransform(1, 0, 0, 1, 0, 0);
                    ctx.clearRect(0, 0, width, height);
                    ctx.save();
                    ctx.scale(width / 27.0, height / 16.0);

                    const cy = 8.0;
                    const bodyW = 23.0;
                    const bodyH = 12.0;
                    const bx = 0.7;
                    const by = cy - bodyH * 0.5;

                    // Outer rounded battery shell
                    ctx.strokeStyle = Qt.rgba(fgCol.r, fgCol.g, fgCol.b, 0.86);
                    ctx.lineWidth = 1.32;
                    roundedRect(ctx, bx, by, bodyW, bodyH, 3.5);
                    ctx.stroke();

                    // Positive terminal nub
                    ctx.fillStyle = Qt.rgba(fgCol.r, fgCol.g, fgCol.b, 0.86);
                    roundedRect(ctx, bx + bodyW + 1.2, cy - 2.5, 2.0, 5.0, 1.0);
                    ctx.fill();

                    // Proportional inner fill bar
                    const fillW = Math.max(1.8, (bodyW - 4.2) * fillFrac);
                    let fc = accCol;
                    let fa = 0.92;
                    if (activePill) {
                        fc = fgCol;
                        fa = 0.92;
                    } else if (charging) {
                        fc = Qt.rgba(0.30, 0.85, 0.40, 1.0);
                        fa = 0.95;
                    } else if (pct <= 20) {
                        fc = Qt.rgba(1.0, 0.45, 0.42, 1.0);
                        fa = 0.95;
                    }
                    ctx.fillStyle = Qt.rgba(fc.r, fc.g, fc.b, fa);
                    roundedRect(ctx, bx + 2.1, by + 2.1, fillW, bodyH - 4.2, 2.0);
                    ctx.fill();

                    // Charging lightning bolt with destination-out cutout halo
                    if (boltT > 0.02) {
                        ctx.save();
                        ctx.translate(bx + bodyW * 0.5, cy);
                        const sc = 0.4 + 0.6 * boltT;
                        ctx.scale(sc, sc);
                        ctx.lineJoin = "round";
                        ctx.lineCap = "round";

                        ctx.globalCompositeOperation = "destination-out";
                        ctx.strokeStyle = "rgba(0,0,0,1)";
                        ctx.lineWidth = 2.6;
                        boltPath(ctx);
                        ctx.stroke();
                        ctx.fill();

                        ctx.globalCompositeOperation = "source-over";
                        ctx.fillStyle = Qt.rgba(fgCol.r, fgCol.g, fgCol.b, Math.min(1.0, boltT));
                        boltPath(ctx);
                        ctx.fill();
                        ctx.restore();
                    }
                    ctx.restore();
                }
                    }
                }
                Text {
                    id: batPctTxt
                    visible: statusPill.showBatteryPct
                    anchors.verticalCenter: parent.verticalCenter
                    text: Math.max(0, Math.min(100, Number(statusPill.bat.percent || 0))) + "%"
                    color: statusPill.iconFg
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                }
            }
        }
    }

    MouseArea {
        id: statusMouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onEntered: Core.playSound("hover", 0)
        onClicked: statusPill.barWin.toggleOverlay("qs")
    }
}
