import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: mainCol
    signal openSubPage(string page)
    signal tooltipRequested(var target, string text)
    signal tooltipDismissed(var target, bool immediate)
    property alias slideX: mainPageSlide.x

    spacing: 11
    transform: Translate { id: mainPageSlide; x: 0 }

    // Top action header (Expressive Shell style: Wallpapers, Settings, Customize, SysMon, Lock left; Power right)
    RowLayout {
        Layout.fillWidth: true
        spacing: 6
        z: 20

        component HeaderIconBtn: Rectangle {
            id: hBtn
            property string icon: ""
            property string tip: ""
            signal triggered()
            Layout.preferredWidth: 32
            Layout.preferredHeight: 32
            radius: 16
            color: hM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            onVisibleChanged: if (!visible) mainCol.tooltipDismissed(hBtn, false)

            Text { anchors.centerIn: parent; text: hBtn.icon; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 17 }
            MouseArea {
                id: hM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onContainsMouseChanged: {
                    if (containsMouse && hBtn.tip.length > 0) mainCol.tooltipRequested(hBtn, hBtn.tip);
                    else mainCol.tooltipDismissed(hBtn, false);
                }
                onClicked: {
                    mainCol.tooltipDismissed(hBtn, true);
                    hBtn.triggered();
                }
            }
        }

        HeaderIconBtn { icon: "󰸉"; tip: "Wallpapers"; onTriggered: ShellState.toggleOverlay("wallpapers") }
        HeaderIconBtn { icon: "󰒓"; tip: "Shell settings"; onTriggered: mainCol.openSubPage("settings") }
        HeaderIconBtn { icon: "󰕮"; tip: "Customize bar & controls"; onTriggered: mainCol.openSubPage("customize") }
        HeaderIconBtn { icon: "󰘚"; tip: "System monitor"; onTriggered: mainCol.openSubPage("sysmon") }
        HeaderIconBtn { icon: "󰌾"; tip: "Lock screen"; onTriggered: { ShellState.closeOverlay(); SystemStatus.lockSession(); } }

        Item { Layout.fillWidth: true }

        Rectangle {
            Layout.preferredHeight: 32
            Layout.preferredWidth: pwrHdrRow.implicitWidth + 14
            radius: 16
            color: pwrHdrM.containsMouse ? Theme.surfaceContainerHighest : "transparent"

            RowLayout {
                id: pwrHdrRow
                anchors.centerIn: parent
                spacing: 3
                Text { text: "󰐥"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 17 }
                Text { text: "󰅀"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 13 }
            }

            MouseArea { id: pwrHdrM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ShellState.toggleOverlay("session") }
        }
    }

    // Shell update banner (only visible when upstream has new commits)
    Rectangle {
        visible: UpdateChecker.updateAvailable
        Layout.fillWidth: true
        Layout.preferredHeight: 44
        radius: 16
        color: Theme.primaryContainer
        border.width: 1
        border.color: Theme.alpha(Theme.primary, 0.3)

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 8
            spacing: 10

            Text {
                text: "󰚰"
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontMono
                font.pixelSize: 18
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0

                Text {
                    text: "Shell update available"
                    color: Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                Text {
                    text: (UpdateChecker.commitsBehind === 1
                        ? "1 new commit"
                        : (UpdateChecker.commitsBehind + " new commits"))
                        + (UpdateChecker.latestSubject ? (" · " + UpdateChecker.latestSubject) : "")
                    color: Theme.alpha(Theme.fgPrimaryContainer, 0.8)
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }

            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: updBtnTxt.implicitWidth + 20
                radius: 14
                color: updBtnM.containsMouse ? Qt.lighter(Theme.primary, 1.08) : Theme.primary
                opacity: UpdateChecker.updating ? 0.65 : 1.0

                Text {
                    id: updBtnTxt
                    anchors.centerIn: parent
                    text: UpdateChecker.updating ? "Updating…" : "Update"
                    color: Theme.fgPrimary
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }

                MouseArea {
                    id: updBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: !UpdateChecker.updating
                    cursorShape: Qt.PointingHandCursor
                    onClicked: UpdateChecker.applyUpdate()
                }
            }
        }
    }

    // Brightness slider + circular companion button (Night / Dark toggle, matching Expressive Shell)
    RowLayout {
        visible: SystemStatus.hasBrightness
        Layout.fillWidth: true
        spacing: 8

        A17Slider {
            icon: "󰃠"
            value: SystemStatus.brightness
            onValueEdited: v => SystemStatus.setBrightness(v)
        }

        Rectangle {
            Layout.preferredWidth: 34
            Layout.preferredHeight: 34
            radius: 17
            color: ShellState.darkMode ? Theme.primaryContainer : Theme.surfaceContainerHigh
            scale: nightM.pressed ? 0.9 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text {
                anchors.centerIn: parent
                text: ShellState.darkMode ? "󰖔" : "󰖨"
                color: ShellState.darkMode ? Theme.fgPrimaryContainer : Theme.fgSurface
                font.family: Theme.fontMono
                font.pixelSize: 16
            }
            MouseArea { id: nightM; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: ShellState.darkMode = !ShellState.darkMode }
        }
    }

    // Volume slider + built-in Sound & Volume panel button
    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        A17Slider {
            icon: SystemStatus.muted ? "󰖁" : (SystemStatus.volume > 0.5 ? "󰕾" : "󰖀")
            value: SystemStatus.volume
            muted: SystemStatus.muted
            onValueEdited: v => SystemStatus.setVolume(v)
        }

        Rectangle {
            Layout.preferredWidth: 34
            Layout.preferredHeight: 34
            radius: 17
            color: mixM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            scale: mixM.pressed ? 0.9 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Text { anchors.centerIn: parent; text: "󰒓"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea {
                id: mixM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: mainCol.openSubPage("audio")
            }
        }
    }

    // Configurable 2-column Control Center tile grid (ordered & toggled via ShellState.qsTiles)
    GridLayout {
        id: tilesGrid
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 10
        rowSpacing: 10

        Repeater {
            model: ShellState.qsTiles

            delegate: Item {
                id: tileSlot
                required property string modelData
                readonly property string tid: modelData
                readonly property bool isAvailable: tid !== "ppd" || SystemStatus.hasPowerProfiles

                visible: isAvailable
                Layout.fillWidth: true
                Layout.preferredHeight: (tid === "wifi" || tid === "bluetooth") ? 62 : 58

                // Wi-Fi / Ethernet SplitTile
                SplitTile {
                    visible: tileSlot.tid === "wifi"
                    anchors.fill: parent
                    icon: SystemStatus.wifiIconForSignal(SystemStatus.wifiSignal)
                    label: SystemStatus.hasWifi ? "Wi-Fi" : "Ethernet"
                    sublabel: SystemStatus.hasWifi
                        ? (SystemStatus.wifiConnected
                            ? SystemStatus.wifiSsid
                            : (SystemStatus.wifiEnabled ? "Networks available" : "Off"))
                        : (SystemStatus.ethernetConnected
                            ? (SystemStatus.ethernetIp || SystemStatus.ethernetConnection || "Connected")
                            : "Disconnected")
                    active: SystemStatus.hasWifi ? SystemStatus.wifiEnabled : SystemStatus.ethernetConnected
                    onToggleClicked: SystemStatus.hasWifi ? SystemStatus.toggleWifi() : SystemStatus.toggleEthernet()
                    onMenuClicked: mainCol.openSubPage("wifi")
                }

                // Bluetooth SplitTile
                SplitTile {
                    visible: tileSlot.tid === "bluetooth"
                    anchors.fill: parent
                    icon: SystemStatus.btPowered ? "󰂯" : "󰂲"
                    label: "Bluetooth"
                    sublabel: !SystemStatus.btAvailable
                        ? "Unavailable"
                        : (SystemStatus.btPowered
                            ? (SystemStatus.btConnectedName || "On")
                            : "Off")
                    active: SystemStatus.btPowered
                    onToggleClicked: SystemStatus.toggleBluetooth()
                    onMenuClicked: mainCol.openSubPage("bluetooth")
                }

                // Microphone WideTile
                WideTile {
                    visible: tileSlot.tid === "mic"
                    anchors.fill: parent
                    icon: SystemStatus.micMuted ? "󰍭" : "󰍬"
                    label: "Microphone"
                    sublabel: SystemStatus.micMuted ? "Muted" : "Active"
                    active: !SystemStatus.micMuted
                    onClicked: SystemStatus.toggleMicMute()
                }

                // Desktop Widgets WideTile
                WideTile {
                    visible: tileSlot.tid === "widgets"
                    anchors.fill: parent
                    icon: "󰕰"
                    label: "Widgets"
                    sublabel: ShellState.desktopWidgetsVisible ? "Shown" : "Hidden"
                    active: ShellState.desktopWidgetsVisible
                    onClicked: ShellState.desktopWidgetsVisible = !ShellState.desktopWidgetsVisible
                }

                // Dark / Light Theme WideTile
                WideTile {
                    visible: tileSlot.tid === "theme"
                    anchors.fill: parent
                    icon: ShellState.darkMode ? "󰔎" : "󰖨"
                    label: ShellState.darkMode ? "Dark theme" : "Light theme"
                    active: ShellState.darkMode
                    onClicked: ShellState.darkMode = !ShellState.darkMode
                }

                // Taskbar Mode WideTile
                WideTile {
                    visible: tileSlot.tid === "dock"
                    anchors.fill: parent
                    icon: ShellState.dockMode === "always" ? "󰘔" : (ShellState.dockMode === "popup" ? "󰘕" : "󰘖")
                    label: "Taskbar"
                    sublabel: ShellState.dockMode === "always" ? "Fixed" : (ShellState.dockMode === "popup" ? "Pop-up" : "Off")
                    active: ShellState.dockMode !== "off"
                    onClicked: ShellState.cycleDockMode()
                }

                // Do Not Disturb WideTile
                WideTile {
                    visible: tileSlot.tid === "dnd"
                    anchors.fill: parent
                    icon: ShellState.dnd ? "󰂛" : "󰂚"
                    label: "Do Not Disturb"
                    sublabel: ShellState.dnd ? "Notifications muted" : "Notifications on"
                    active: ShellState.dnd
                    onClicked: ShellState.dnd = !ShellState.dnd
                }

                // Power Profile (PPD) WideTile
                WideTile {
                    visible: tileSlot.tid === "ppd"
                    anchors.fill: parent
                    icon: SystemStatus.powerProfile === "performance"
                        ? "󰓅"
                        : (SystemStatus.powerProfile === "power-saver" ? "󰌪" : "󰾅")
                    label: "Power"
                    sublabel: SystemStatus.powerProfileLabel
                    active: SystemStatus.powerProfile !== "balanced"
                    onClicked: SystemStatus.cyclePowerProfile()
                }

                // Screen Capture SplitTile (icon takes screenshot, body opens settings)
                SplitTile {
                    visible: tileSlot.tid === "screenshot"
                    anchors.fill: parent
                    opacity: (ShellState.hasGrim || ShellState.hasWfRecorder) ? 1.0 : 0.45
                    icon: "󰹑"
                    label: "Screen capture"
                    sublabel: ShellState.hasGrim
                        ? (ShellState.instantScreenshot ? ("Instant · " + ShellState.instantScreenshotAction) : "Region & full")
                        : (ShellState.hasWfRecorder ? "Record only (no grim)" : "Install grim / wf-recorder")
                    active: ShellState.hasGrim && ShellState.instantScreenshot
                    onToggleClicked: ShellState.toggleOverlay("screenshot")
                    onMenuClicked: mainCol.openSubPage("screenshot")
                }

                // Caffeine WideTile (keeps screen/system awake)
                WideTile {
                    visible: tileSlot.tid === "caffeine"
                    anchors.fill: parent
                    opacity: ShellState.hasSwayidle ? 1.0 : 0.45
                    icon: (ShellState.hasSwayidle && !ShellState.idleEnabled) ? "󰅶" : "󰾪"
                    label: "Caffeine"
                    sublabel: !ShellState.hasSwayidle
                        ? "Install swayidle"
                        : (ShellState.idleEnabled ? "Auto-lock on" : ("Awake · " + ShellState.formatCaffeineRemaining()))
                    active: ShellState.hasSwayidle && !ShellState.idleEnabled
                    onClicked: {
                        if (!ShellState.hasSwayidle) {
                            ShellState.missingDependencyNotice("Caffeine", "caffeine", "Caffeine unavailable", "Install `swayidle` to enable idle auto-lock & Caffeine.");
                            return;
                        }
                        ShellState.cycleCaffeine();
                    }
                }

                SplitTile {
                    visible: tileSlot.tid === "nightlight"
                    anchors.fill: parent
                    opacity: ShellState.nightLightBackend ? 1.0 : 0.45
                    icon: "󰖔"
                    label: "Night Light"
                    sublabel: !ShellState.nightLightBackend
                        ? "Install gammastep"
                        : (ShellState.nightLightEnabled ? (ShellState.nightLightCurrentKelvin + "K") : "Off")
                    active: ShellState.nightLightEnabled && ShellState.nightLightBackend.length > 0
                    onToggleClicked: {
                        if (!ShellState.nightLightBackend) {
                            ShellState.missingDependencyNotice("Night Light", "redshift-status-on", "Night Light unavailable", "Install `wl-gammarelay-rs` or `gammastep` to enable Night Light.");
                            return;
                        }
                        ShellState.nightLightEnabled = !ShellState.nightLightEnabled;
                    }
                    onMenuClicked: mainCol.openSubPage("nightlight")
                }
            }
        }
    }

    // Subtle Expressive Shell footer readout
    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: 2

        Text {
            text: "Umbriel · " + (SystemStatus.hasBattery
                ? ((SystemStatus.batteryCharging ? "Charging " : "Battery ") + SystemStatus.batteryPercent + "%")
                : "Desktop")
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
            font.weight: Font.Medium
        }

        Item { Layout.fillWidth: true }

        Text {
            text: Wallpaper.useAwww ? "awww" : "Static BG"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
        }
    }
}
