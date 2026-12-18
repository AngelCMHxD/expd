import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

RowLayout {
    id: headerRoot
    property string activePage: ""
    property bool hotspotBarOpen: false
    signal goBack()
    signal toggleHotspotBar()
    signal tooltipRequested(var target, string text)
    signal tooltipDismissed(var target, bool immediate)

    Layout.fillWidth: true
    spacing: 8

    Rectangle {
        Layout.preferredWidth: 32
        Layout.preferredHeight: 32
        radius: 16
        color: backM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        Text { anchors.centerIn: parent; text: "󰁍"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 16 }
        MouseArea {
            id: backM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: headerRoot.goBack()
        }
    }

    Text {
        text: headerRoot.activePage === "wifi"
            ? (SystemStatus.hasWifi ? "Internet & Wi-Fi" : "Ethernet")
            : (headerRoot.activePage === "bluetooth"
                ? "Bluetooth"
                : (headerRoot.activePage === "audio"
                    ? "Sound & volume"
                    : (headerRoot.activePage === "templates"
                        ? "App templates"
                        : (headerRoot.activePage === "wallpaper_settings"
                            ? "Wallpaper"
                            : (headerRoot.activePage === "customize"
                                ? "Customize bar & controls"
                                : (headerRoot.activePage === "nightlight"
                                    ? "Night Light"
                                    : (headerRoot.activePage === "screenshot"
                                        ? "Screenshots"
                                        : (headerRoot.activePage === "sysmon" ? "System" : "Shell settings"))))))))
        color: headerRoot.activePage === "sysmon" ? Theme.primary : Theme.fgSurface
        font.family: Theme.fontSans
        font.pixelSize: 14
        font.weight: Font.DemiBold
    }

    Item { Layout.fillWidth: true }

    // Restart shell pill (Shell settings header)
    Rectangle {
        visible: headerRoot.activePage === "settings"
        Layout.preferredWidth: restartShellRow.implicitWidth + 22
        Layout.preferredHeight: 32
        radius: 16
        color: restartShellM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Row {
            id: restartShellRow
            anchors.centerIn: parent
            spacing: 5
            Text { text: "󰑐"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 13 }
            Text { text: "Restart"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
        }

        MouseArea {
            id: restartShellM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: ShellState.requestRestart()
        }
    }

    // Refresh / Scan button
    Rectangle {
        visible: headerRoot.activePage !== "settings" && headerRoot.activePage !== "wallpaper_settings" && headerRoot.activePage !== "customize" && headerRoot.activePage !== "sysmon"
        Layout.preferredWidth: 32
        Layout.preferredHeight: 32
        radius: 16
        color: scanM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        readonly property bool isScanning: (headerRoot.activePage === "wifi" && SystemStatus.wifiScanning)
            || (headerRoot.activePage === "bluetooth" && SystemStatus.btScanning)
            || (headerRoot.activePage === "templates" && ShellState.syncingTemplates)

        Text {
            anchors.centerIn: parent
            visible: !parent.isScanning
            text: "󰑐"
            color: Theme.fgSurface
            font.family: Theme.fontMono
            font.pixelSize: 15
        }

        // Pixel-centered Canvas M3 arc spinner (same as LockScreen, zero font-glyph wobble)
        Canvas {
            id: scanSpinner
            anchors.centerIn: parent
            width: 18
            height: 18
            visible: parent.isScanning
            property color col: Theme.primary
            onColChanged: requestPaint()
            onVisibleChanged: if (visible) requestPaint()
            Component.onCompleted: requestPaint()
            onPaint: {
                const ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                ctx.strokeStyle = col;
                ctx.lineWidth = 2.0;
                ctx.lineCap = "round";
                ctx.beginPath();
                ctx.arc(width / 2, height / 2, 6.5, 0, Math.PI * 1.45, false);
                ctx.stroke();
            }
            RotationAnimation on rotation {
                from: 0
                to: 360
                duration: 850
                loops: Animation.Infinite
                running: scanSpinner.visible
            }
        }
        MouseArea {
            id: scanM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                if (headerRoot.activePage === "wifi") SystemStatus.refreshWifiNetworks(true);
                else if (headerRoot.activePage === "bluetooth") SystemStatus.scanBluetooth();
                else if (headerRoot.activePage === "audio") SystemStatus.refreshAudioDetails();
                else if (headerRoot.activePage === "templates") ShellState.syncTemplates();
            }
        }
    }

    // Wi-Fi Hotspot button (beside Refresh in Wi-Fi page)
    Rectangle {
        id: hotspotHeaderBtn
        visible: headerRoot.activePage === "wifi" && SystemStatus.hasWifi
        Layout.preferredWidth: 32
        Layout.preferredHeight: 32
        radius: 16
        color: SystemStatus.wifiHotspotActive
            ? Theme.primary
            : (headerRoot.hotspotBarOpen
                ? Theme.primaryContainer
                : (hotspotBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh))
        Behavior on color { ColorAnimation { duration: Motion.fast } }
        onVisibleChanged: if (!visible) headerRoot.tooltipDismissed(hotspotHeaderBtn, false)

        Text {
            anchors.centerIn: parent
            visible: !SystemStatus.wifiHotspotBusy
            text: "󰀃"
            color: SystemStatus.wifiHotspotActive
                ? Theme.fgPrimary
                : (headerRoot.hotspotBarOpen ? Theme.fgPrimaryContainer : Theme.fgSurface)
            font.family: Theme.fontMono
            font.pixelSize: 15
        }

        Canvas {
            id: hotspotSpinner
            anchors.centerIn: parent
            width: 18
            height: 18
            visible: SystemStatus.wifiHotspotBusy
            property color col: SystemStatus.wifiHotspotActive ? Theme.fgPrimary : Theme.primary
            onColChanged: requestPaint()
            onVisibleChanged: if (visible) requestPaint()
            Component.onCompleted: requestPaint()
            onPaint: {
                const ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                ctx.strokeStyle = col;
                ctx.lineWidth = 2.0;
                ctx.lineCap = "round";
                ctx.beginPath();
                ctx.arc(width / 2, height / 2, 6.5, 0, Math.PI * 1.45, false);
                ctx.stroke();
            }
            RotationAnimation on rotation {
                from: 0
                to: 360
                duration: 850
                loops: Animation.Infinite
                running: hotspotSpinner.visible
            }
        }

        MouseArea {
            id: hotspotBtnM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onContainsMouseChanged: {
                if (containsMouse) headerRoot.tooltipRequested(hotspotHeaderBtn, SystemStatus.wifiHotspotActive ? "Stop hotspot" : "Create hotspot");
                else headerRoot.tooltipDismissed(hotspotHeaderBtn, false);
            }
            onClicked: {
                headerRoot.tooltipDismissed(hotspotHeaderBtn, true);
                if (SystemStatus.wifiHotspotActive) {
                    SystemStatus.stopHotspot();
                } else {
                    headerRoot.toggleHotspotBar();
                }
            }
        }
    }

    // Power toggle pill (Wi-Fi / Bluetooth only)
    Rectangle {
        visible: headerRoot.activePage === "wifi" || headerRoot.activePage === "bluetooth"
        readonly property bool isOn: headerRoot.activePage === "wifi"
            ? (SystemStatus.hasWifi ? SystemStatus.wifiEnabled : SystemStatus.ethernetConnected)
            : SystemStatus.btPowered
        Layout.preferredHeight: 30
        Layout.preferredWidth: 52
        radius: 15
        opacity: (headerRoot.activePage === "bluetooth" && !SystemStatus.btAvailable) ? 0.45 : 1.0
        color: isOn ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            x: parent.isOn ? (parent.width - width - 3) : 3
            width: 24
            height: 24
            radius: 12
            color: parent.isOn ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                if (headerRoot.activePage === "wifi") {
                    if (SystemStatus.hasWifi) SystemStatus.toggleWifi();
                    else SystemStatus.toggleEthernet();
                } else {
                    SystemStatus.toggleBluetooth();
                }
            }
        }
    }
}
