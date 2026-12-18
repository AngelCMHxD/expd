import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: wifiSection
    property string passwordTargetSsid: ""
    property bool hotspotBarOpen: false
    signal tooltipRequested(var target, string text)
    signal tooltipDismissed(var target, bool immediate)

    function resetState() {
        passwordTargetSsid = "";
        hotspotBarOpen = false;
    }

    function toggleHotspotBar() {
        hotspotBarOpen = !hotspotBarOpen;
        if (hotspotBarOpen) hotspotSsidInput.forceActiveFocus();
    }

    Layout.fillWidth: true
    spacing: 6

    ListModel { id: wifiModel }

    function syncWifiModel() {
        const list = SystemStatus.wifiEnabled ? SystemStatus.wifiNetworks.slice(0, 7) : [];
        const nextKeys = new Set(list.map(n => n.ssid));
        for (let i = wifiModel.count - 1; i >= 0; i--) {
            if (!nextKeys.has(wifiModel.get(i).ssid)) {
                wifiModel.remove(i);
            }
        }
        for (let target = 0; target < list.length; target++) {
            const net = list[target];
            let cur = -1;
            for (let j = 0; j < wifiModel.count; j++) {
                if (wifiModel.get(j).ssid === net.ssid) { cur = j; break; }
            }
            if (cur === -1) {
                wifiModel.insert(target, {
                    ssid: net.ssid,
                    inUse: Boolean(net.inUse),
                    signal: Math.round(net.signal || 0),
                    secured: Boolean(net.secured)
                });
            } else {
                if (cur !== target) wifiModel.move(cur, target, 1);
                wifiModel.setProperty(target, "inUse", Boolean(net.inUse));
                wifiModel.setProperty(target, "signal", Math.round(net.signal || 0));
                wifiModel.setProperty(target, "secured", Boolean(net.secured));
            }
        }
    }

    Component.onCompleted: syncWifiModel()
    Connections {
        target: SystemStatus
        function onWifiNetworksChanged() { wifiSection.syncWifiModel(); }
        function onWifiEnabledChanged() { wifiSection.syncWifiModel(); }
        function onWifiHotspotActiveChanged() {
            if (SystemStatus.wifiHotspotActive) wifiSection.hotspotBarOpen = false;
        }
        function onWifiPasswordRequired(ssid) {
            wifiSection.passwordTargetSsid = ssid;
            wifiPwInput.text = "";
            wifiPwInput.forceActiveFocus();
        }
    }

    // Active Wi-Fi Hotspot status card
    Rectangle {
        id: wifiHotspotActiveCard
        readonly property bool shown: SystemStatus.wifiHotspotActive
        property bool showPassword: false
        onShownChanged: if (!shown) showPassword = false
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        Layout.fillWidth: true
        Layout.preferredHeight: shown ? 54 : 0
        clip: true
        radius: 18
        color: Theme.primaryContainer

        Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 10
            spacing: 8

            Text {
                text: "󰀃"
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontMono
                font.pixelSize: 18
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: "Hotspot · " + (SystemStatus.wifiHotspotSsid.length > 0 ? SystemStatus.wifiHotspotSsid : "Active")
                    color: Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                }
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: SystemStatus.wifiHotspotPassword.length > 0
                        ? ("Password: " + (wifiHotspotActiveCard.showPassword ? SystemStatus.wifiHotspotPassword : "••••••••"))
                        : "Open hotspot"
                    color: Theme.alpha(Theme.fgPrimaryContainer, 0.8)
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
            }

            Rectangle {
                id: hsRevealBtn
                visible: SystemStatus.wifiHotspotPassword.length > 0
                Layout.preferredWidth: 28
                Layout.preferredHeight: 28
                radius: 14
                color: hsRevealM.containsMouse ? Theme.alpha(Theme.fgPrimaryContainer, 0.22) : Theme.alpha(Theme.fgPrimaryContainer, 0.12)
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                onVisibleChanged: if (!visible) wifiSection.tooltipDismissed(hsRevealBtn, false)
                Text {
                    anchors.centerIn: parent
                    text: wifiHotspotActiveCard.showPassword ? "󰈉" : "󰈈"
                    color: Theme.fgPrimaryContainer
                    font.family: Theme.fontMono
                    font.pixelSize: 14
                }
                MouseArea {
                    id: hsRevealM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onContainsMouseChanged: {
                        if (containsMouse) wifiSection.tooltipRequested(hsRevealBtn, wifiHotspotActiveCard.showPassword ? "Hide password" : "Show password");
                        else wifiSection.tooltipDismissed(hsRevealBtn, false);
                    }
                    onClicked: {
                        wifiHotspotActiveCard.showPassword = !wifiHotspotActiveCard.showPassword;
                        wifiSection.tooltipRequested(hsRevealBtn, wifiHotspotActiveCard.showPassword ? "Hide password" : "Show password");
                    }
                }
            }

            Rectangle {
                Layout.preferredWidth: stopHsText.implicitWidth + 20
                Layout.preferredHeight: 28
                radius: 14
                color: stopHsM.containsMouse ? Theme.primary : Theme.alpha(Theme.fgPrimaryContainer, 0.14)
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text {
                    id: stopHsText
                    anchors.centerIn: parent
                    text: "Stop"
                    color: stopHsM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: stopHsM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: SystemStatus.stopHotspot()
                }
            }
        }
    }

    // Inline Wi-Fi Hotspot creation bar
    Rectangle {
        id: wifiHotspotBar
        readonly property bool shown: wifiSection.hotspotBarOpen && !SystemStatus.wifiHotspotActive
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        Layout.fillWidth: true
        Layout.preferredHeight: shown ? (wifiHotspotCol.implicitHeight + 20) : 0
        clip: true
        radius: 18
        color: Theme.surfaceContainerHigh
        border.width: 1.5
        border.color: Theme.primary

        Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

        ColumnLayout {
            id: wifiHotspotCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 10
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Text {
                    text: "󰀃"
                    color: Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 14
                }
                Text {
                    Layout.fillWidth: true
                    text: "Create Wi-Fi hotspot"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                }
                Rectangle {
                    Layout.preferredWidth: 22
                    Layout.preferredHeight: 22
                    radius: 11
                    color: hsCloseM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                    Text { anchors.centerIn: parent; text: "󰅖"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 12 }
                    MouseArea {
                        id: hsCloseM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: wifiSection.hotspotBarOpen = false
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 32
                radius: 16
                color: Theme.surfaceContainer
                TextInput {
                    id: hotspotSsidInput
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    clip: true
                    Keys.onReturnPressed: hotspotPwInput.forceActiveFocus()
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: hotspotSsidInput.text.length === 0
                        text: "Network name (optional)"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Rectangle {
                    id: hotspotPwBox
                    Layout.fillWidth: true
                    Layout.preferredHeight: 32
                    radius: 16
                    color: Theme.surfaceContainer
                    property bool showPw: false
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 4
                        spacing: 4
                        TextInput {
                            id: hotspotPwInput
                            Layout.fillWidth: true
                            verticalAlignment: TextInput.AlignVCenter
                            echoMode: hotspotPwBox.showPw ? TextInput.Normal : TextInput.Password
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            clip: true
                            Keys.onReturnPressed: {
                                SystemStatus.startHotspot(hotspotSsidInput.text, hotspotPwInput.text);
                                wifiSection.hotspotBarOpen = false;
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                visible: hotspotPwInput.text.length === 0
                                text: "Password (8+ chars, optional)"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                            }
                        }
                        Rectangle {
                            Layout.preferredWidth: 24
                            Layout.preferredHeight: 24
                            radius: 12
                            color: hsPwEyeM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                            Text {
                                anchors.centerIn: parent
                                text: hotspotPwBox.showPw ? "󰈉" : "󰈈"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 13
                            }
                            MouseArea {
                                id: hsPwEyeM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: hotspotPwBox.showPw = !hotspotPwBox.showPw
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.preferredWidth: startHsLabel.implicitWidth + 24
                    Layout.preferredHeight: 32
                    radius: 16
                    color: Theme.primary
                    scale: startHsM.pressed ? 0.94 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Text {
                        id: startHsLabel
                        anchors.centerIn: parent
                        text: "Start"
                        color: Theme.fgPrimary
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: startHsM
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            SystemStatus.startHotspot(hotspotSsidInput.text, hotspotPwInput.text);
                            wifiSection.hotspotBarOpen = false;
                        }
                    }
                }
            }
        }
    }

    // Inline Wi-Fi password bar when connecting to a secured network
    Rectangle {
        id: wifiPwBar
        readonly property bool shown: wifiSection.passwordTargetSsid.length > 0
        property bool showPw: false
        onShownChanged: if (!shown) showPw = false
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        Layout.fillWidth: true
        Layout.preferredHeight: shown ? 42 : 0
        clip: true
        radius: 21
        color: Theme.surfaceContainerHigh
        border.width: 1.5
        border.color: Theme.primary

        Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 6
            spacing: 6

            TextInput {
                id: wifiPwInput
                Layout.fillWidth: true
                echoMode: wifiPwBar.showPw ? TextInput.Normal : TextInput.Password
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                clip: true
                Keys.onReturnPressed: {
                    SystemStatus.connectWifi(wifiSection.passwordTargetSsid, text);
                    text = "";
                    wifiSection.passwordTargetSsid = "";
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: wifiPwInput.text.length === 0
                    text: "Password for " + wifiSection.passwordTargetSsid
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                }
            }

            Rectangle {
                Layout.preferredWidth: 28
                Layout.preferredHeight: 28
                radius: 14
                color: wifiPwEyeM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                Text {
                    anchors.centerIn: parent
                    text: wifiPwBar.showPw ? "󰈉" : "󰈈"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 14
                }
                MouseArea {
                    id: wifiPwEyeM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: wifiPwBar.showPw = !wifiPwBar.showPw
                }
            }

            Rectangle {
                Layout.preferredWidth: 30
                Layout.preferredHeight: 30
                radius: 15
                color: Theme.primary
                scale: pwSubmitM.pressed ? 0.9 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Text { anchors.centerIn: parent; text: "󰁔"; color: Theme.fgPrimary; font.family: Theme.fontMono; font.pixelSize: 14 }
                MouseArea {
                    id: pwSubmitM
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        SystemStatus.connectWifi(wifiSection.passwordTargetSsid, wifiPwInput.text);
                        wifiPwInput.text = "";
                        wifiSection.passwordTargetSsid = "";
                    }
                }
            }
        }
    }

    // Status banner (errors only; connecting state is shown directly on the tile with a pulsing border glow)
    Rectangle {
        id: wifiStatusBanner
        readonly property bool shown: SystemStatus.wifiStatusMsg.length > 0 && SystemStatus.wifiConnectingSsid.length === 0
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
                text: SystemStatus.wifiStatusMsg
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
        }
    }

    Rectangle {
        id: wifiEmptyCard
        readonly property bool shown: !SystemStatus.wifiEnabled || wifiModel.count === 0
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
            text: !SystemStatus.wifiEnabled
                ? "Wi-Fi is turned off"
                : (SystemStatus.wifiScanning ? "Scanning networks..." : "No networks found")
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    ListView {
        id: wifiListView
        Layout.fillWidth: true
        Layout.preferredHeight: contentHeight
        visible: Layout.preferredHeight > 0.5
        interactive: false
        clip: true
        spacing: 6
        model: wifiModel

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
            id: wifiTile
            required property string ssid
            required property bool inUse
            required property int signal
            required property bool secured
            readonly property bool isConnecting: SystemStatus.wifiConnectingSsid === ssid && !inUse

            width: wifiListView.width
            height: 46
            radius: inUse ? 18 : 14
            border.width: 0
            color: inUse
                ? Theme.primaryContainer
                : (isConnecting
                    ? Theme.alpha(Theme.primaryContainer, 0.32)
                    : (wm.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh))
            scale: wm.pressed ? 0.97 : 1.0

            Behavior on color { ColorAnimation { duration: Motion.medium; easing.type: Easing.OutCubic } }
            Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

            // Shader-free orbiting border pulse glow (inspired by Umbriel's border/pulse effect)
            Canvas {
                id: wifiPulseGlow
                anchors.fill: parent
                opacity: wifiTile.isConnecting ? 1.0 : 0.0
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
                    running: wifiPulseGlow.visible
                }

                onPaint: {
                    const ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (width <= 4 || height <= 4) return;
                    const r = wifiTile.radius;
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

                    // Subtle minimalist rotating border ring (single crisp 1.5px stroke)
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
                    text: wifiTile.signal >= 85 ? "󰤨" : (wifiTile.signal >= 65 ? "󰤥" : (wifiTile.signal >= 40 ? "󰤢" : "󰤟"))
                    color: wifiTile.inUse ? Theme.fgPrimaryContainer : (wifiTile.isConnecting ? Theme.primary : Theme.fgSurface)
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
                        text: wifiTile.ssid
                        color: wifiTile.inUse ? Theme.fgPrimaryContainer : Theme.fgSurface
                        Behavior on color { ColorAnimation { duration: Motion.medium } }
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: (wifiTile.inUse || wifiTile.isConnecting) ? Font.DemiBold : Font.Normal
                    }
                    Text {
                        readonly property bool showSub: wifiTile.inUse || wifiTile.isConnecting
                        Layout.preferredHeight: showSub ? implicitHeight : 0
                        opacity: showSub ? 1.0 : 0.0
                        clip: true
                        text: wifiTile.isConnecting ? "Connecting..." : "Connected · click to disconnect"
                        color: wifiTile.inUse
                            ? Theme.alpha(Theme.fgPrimaryContainer, 0.8)
                            : Theme.primary
                        font.family: Theme.fontSans
                        font.pixelSize: 10

                        Behavior on Layout.preferredHeight { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        SequentialAnimation on opacity {
                            running: wifiTile.isConnecting
                            loops: Animation.Infinite
                            NumberAnimation { from: 1.0; to: 0.45; duration: 600; easing.type: Easing.InOutSine }
                            NumberAnimation { from: 0.45; to: 1.0; duration: 600; easing.type: Easing.InOutSine }
                        }
                    }
                }

                Text {
                    opacity: (wifiTile.secured && !wifiTile.inUse) ? 1.0 : 0.0
                    visible: opacity > 0.01
                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    text: "󰌾"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                }

                Text {
                    text: wifiTile.signal + "%"
                    color: wifiTile.inUse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    Behavior on color { ColorAnimation { duration: Motion.medium } }
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                }
            }

            MouseArea {
                id: wm
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onClicked: mouse => {
                    if (wifiTile.inUse) {
                        SystemStatus.disconnectWifi(wifiTile.ssid);
                    } else if (mouse.button === Qt.RightButton && wifiTile.secured) {
                        wifiSection.passwordTargetSsid = wifiTile.ssid;
                        wifiPwInput.forceActiveFocus();
                    } else {
                        SystemStatus.connectWifi(wifiTile.ssid, "");
                    }
                }
            }
        }
    }
}
