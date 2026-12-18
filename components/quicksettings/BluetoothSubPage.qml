import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: btSection
    Layout.fillWidth: true
    spacing: 6

    ListModel { id: btModel }

    function syncBtModel() {
        const list = (SystemStatus.btAvailable && SystemStatus.btPowered)
            ? SystemStatus.btDevices.slice(0, 7)
            : [];
        const nextKeys = new Set(list.map(d => d.mac));
        for (let i = btModel.count - 1; i >= 0; i--) {
            if (!nextKeys.has(btModel.get(i).mac)) {
                btModel.remove(i);
            }
        }
        for (let target = 0; target < list.length; target++) {
            const dev = list[target];
            let cur = -1;
            for (let j = 0; j < btModel.count; j++) {
                if (btModel.get(j).mac === dev.mac) { cur = j; break; }
            }
            if (cur === -1) {
                btModel.insert(target, {
                    mac: dev.mac,
                    name: dev.name,
                    connected: Boolean(dev.connected)
                });
            } else {
                if (cur !== target) btModel.move(cur, target, 1);
                btModel.setProperty(target, "name", dev.name);
                btModel.setProperty(target, "connected", Boolean(dev.connected));
            }
        }
    }

    Component.onCompleted: syncBtModel()
    Connections {
        target: SystemStatus
        function onBtDevicesChanged() { btSection.syncBtModel(); }
        function onBtPoweredChanged() { btSection.syncBtModel(); }
        function onBtAvailableChanged() { btSection.syncBtModel(); }
    }

    // Status banner (errors only; connecting state is shown directly on the tile with a pulsing border glow)
    Rectangle {
        id: btStatusBanner
        readonly property bool shown: SystemStatus.btStatusMsg.length > 0 && SystemStatus.btConnectingMac.length === 0
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        Layout.fillWidth: true
        Layout.preferredHeight: shown ? 30 : 0
        clip: true
        radius: 15
        color: Theme.alpha(Theme.error, 0.22)
        border.width: 1
        border.color: Theme.alpha(Theme.error, 0.5)

        Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8

            Text {
                text: "󰀪"
                color: Theme.error
                font.family: Theme.fontMono
                font.pixelSize: 12
            }

            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: SystemStatus.btStatusMsg
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
        }
    }

    Rectangle {
        id: btEmptyCard
        readonly property bool shown: !SystemStatus.btAvailable || !SystemStatus.btPowered || btModel.count === 0
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        Layout.fillWidth: true
        Layout.preferredHeight: shown ? 68 : 0
        clip: true
        radius: Theme.radiusLarge
        color: Theme.surfaceContainerHigh

        Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
        Behavior on opacity { NumberAnimation { duration: Motion.medium; easing.type: Easing.OutCubic } }

        Text {
            anchors.centerIn: parent
            text: !SystemStatus.btAvailable
                ? "No Bluetooth adapter detected"
                : (!SystemStatus.btPowered
                    ? "Bluetooth is turned off"
                    : (SystemStatus.btScanning ? "Scanning for devices..." : "No paired devices — press 󰑐 to scan"))
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    ListView {
        id: btListView
        Layout.fillWidth: true
        Layout.preferredHeight: contentHeight
        visible: Layout.preferredHeight > 0.5
        interactive: false
        clip: true
        spacing: 6
        model: btModel

        Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }

        add: Transition {
            ParallelAnimation {
                NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: Motion.medium; easing.type: Easing.OutCubic }
                NumberAnimation { property: "scale"; from: 0.90; to: 1.0; duration: Motion.medium; easing.type: Easing.OutBack }
            }
        }
        remove: Transition {
            ParallelAnimation {
                NumberAnimation { property: "opacity"; to: 0.0; duration: Motion.fast; easing.type: Easing.InCubic }
                NumberAnimation { property: "scale"; to: 0.90; duration: Motion.fast; easing.type: Easing.InCubic }
            }
        }
        displaced: Transition {
            SpringAnimation { properties: "x,y"; spring: 10.0; damping: 0.72; epsilon: 0.4 }
        }
        move: Transition {
            SpringAnimation { properties: "x,y"; spring: 9.0; damping: 0.70; epsilon: 0.4 }
        }
        moveDisplaced: Transition {
            SpringAnimation { properties: "x,y"; spring: 10.0; damping: 0.72; epsilon: 0.4 }
        }

        delegate: Rectangle {
            id: btTile
            required property string mac
            required property string name
            required property bool connected
            readonly property bool isConnecting: SystemStatus.btConnectingMac === mac && !connected

            width: btListView.width
            height: 46
            radius: connected ? 18 : 14
            border.width: 0
            color: connected
                ? Theme.primaryContainer
                : (isConnecting
                    ? Theme.alpha(Theme.primaryContainer, 0.32)
                    : (bm.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh))
            scale: bm.pressed ? 0.97 : 1.0

            Behavior on color { ColorAnimation { duration: Motion.medium; easing.type: Easing.OutCubic } }
            Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

            // Shader-free orbiting border pulse glow (inspired by Umbriel's border/pulse effect)
            Canvas {
                id: btPulseGlow
                anchors.fill: parent
                opacity: btTile.isConnecting ? 1.0 : 0.0
                visible: opacity > 0.01
                property real phase: 0
                property color glowColor: Theme.primary
                onPhaseChanged: requestPaint()
                onGlowColorChanged: requestPaint()
                onVisibleChanged: if (visible) requestPaint()

                Behavior on opacity { NumberAnimation { duration: Motion.medium; easing.type: Easing.OutCubic } }
                NumberAnimation on phase {
                    from: 0
                    to: Math.PI * 2
                    duration: 2400
                    loops: Animation.Infinite
                    running: btPulseGlow.visible
                }

                onPaint: {
                    const ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (width <= 4 || height <= 4) return;
                    const r = btTile.radius;
                    const cx = width / 2;
                    const cy = height / 2;
                    const rx = width * 0.55;
                    const ry = height * 0.75;
                    const gx1 = cx + Math.cos(phase) * rx;
                    const gy1 = cy + Math.sin(phase) * ry;
                    const gx2 = cx - Math.cos(phase) * rx;
                    const gy2 = cy - Math.sin(phase) * ry;

                    const c = glowColor;
                    const cr = Math.round(c.r * 255);
                    const cg = Math.round(c.g * 255);
                    const cb = Math.round(c.b * 255);
                    const rgba = a => "rgba(" + cr + "," + cg + "," + cb + "," + a + ")";

                    function roundRectPath(pad) {
                        const x = pad, y = pad, w = width - pad * 2, h = height - pad * 2;
                        const rad = Math.max(0, r - pad);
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

                    const ringGrad = ctx.createLinearGradient(gx1, gy1, gx2, gy2);
                    ringGrad.addColorStop(0.0, rgba(0.88));
                    ringGrad.addColorStop(0.4, rgba(0.28));
                    ringGrad.addColorStop(0.7, rgba(0.18));
                    ringGrad.addColorStop(1.0, rgba(0.50));
                    roundRectPath(0.85);
                    ctx.strokeStyle = ringGrad;
                    ctx.lineWidth = 1.5;
                    ctx.stroke();
                }
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 14
                spacing: 10

                Text {
                    text: btTile.connected ? "󰂱" : "󰂯"
                    color: btTile.connected ? Theme.fgPrimaryContainer : (btTile.isConnecting ? Theme.primary : Theme.fgSurface)
                    Behavior on color { ColorAnimation { duration: Motion.medium } }
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: btTile.name
                        color: btTile.connected ? Theme.fgPrimaryContainer : Theme.fgSurface
                        Behavior on color { ColorAnimation { duration: Motion.medium } }
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: (btTile.connected || btTile.isConnecting) ? Font.DemiBold : Font.Normal
                    }
                    Text {
                        text: btTile.isConnecting
                            ? "Connecting..."
                            : (btTile.connected ? "Connected · click to disconnect" : "Click to connect")
                        color: btTile.connected
                            ? Theme.alpha(Theme.fgPrimaryContainer, 0.8)
                            : (btTile.isConnecting ? Theme.primary : Theme.fgSurfaceVariant)
                        Behavior on color { ColorAnimation { duration: Motion.medium } }
                        font.family: Theme.fontSans
                        font.pixelSize: 10

                        SequentialAnimation on opacity {
                            running: btTile.isConnecting
                            loops: Animation.Infinite
                            NumberAnimation { from: 1.0; to: 0.45; duration: 600; easing.type: Easing.InOutSine }
                            NumberAnimation { from: 0.45; to: 1.0; duration: 600; easing.type: Easing.InOutSine }
                        }
                    }
                }
            }

            MouseArea {
                id: bm
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: SystemStatus.toggleBtDevice(btTile.mac, btTile.connected)
            }
        }
    }
}
