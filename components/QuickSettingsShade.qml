import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "../theme"
import "../services"
import "quicksettings"

// Android 17 Material 3 Expressive Quick Settings Shade
PanelWindow {
    id: qsWin

    required property var modelData
    screen: modelData

    readonly property bool isOpen: ShellState.activeOverlay === "quicksettings" && Umbriel.isOverlayOutput(modelData)
    property bool windowVisible: false
    property bool morphStart: false
    property bool morphBehaviorsEnabled: false
    visible: windowVisible

    Timer {
        id: morphOutTimer
        interval: 45
        onTriggered: {
            if (!qsWin.isOpen) {
                qsWin.windowVisible = false;
                card.state = "closed";
            }
        }
    }

    // Active sub-page inside the control center: "" | "wifi" | "bluetooth" | "audio" | "settings" | "templates" | "wallpaper_settings" | "customize" | "sysmon" | "screenshot" | "nightlight"
    property string activePage: ""
    property int pageSlideDir: 1

    // Floating tooltip overlay (lives outside `card` so tooltips can extend past panel edges without clipping)
    property Item activeTooltipTarget: null
    property string activeTooltipText: ""
    property string displayedTooltipText: ""
    property real activeTooltipX: 0
    property real activeTooltipY: 0
    property bool tooltipSlideEnabled: false

    Timer {
        id: tooltipHideTimer
        interval: 90
        repeat: false
        onTriggered: {
            qsWin.activeTooltipTarget = null;
            qsWin.activeTooltipText = "";
        }
    }

    function showTooltip(target, text) {
        if (!target || !text) {
            hideTooltip(target, true);
            return;
        }
        tooltipHideTimer.stop();
        const pt = target.mapToItem(qsWin.contentItem, target.width / 2, target.height);
        const alreadyVisible = floatingTooltip.opacity > 0.15;
        tooltipSlideEnabled = alreadyVisible;
        activeTooltipTarget = target;
        activeTooltipText = text;
        displayedTooltipText = text;
        activeTooltipX = pt.x;
        activeTooltipY = pt.y + 6;
    }

    function hideTooltip(target, immediate) {
        if (!target || activeTooltipTarget === target) {
            if (immediate) {
                tooltipHideTimer.stop();
                activeTooltipTarget = null;
                activeTooltipText = "";
            } else {
                tooltipHideTimer.restart();
            }
        }
    }

    onIsOpenChanged: {
        if (isOpen) {
            morphOutTimer.stop();
            wifiPage.resetState();
            const initial = ShellState.qsInitialPage || "";
            ShellState.qsInitialPage = "";
            if (initial) {
                openSubPage(initial);
            } else {
                activePage = "";
            }
            const doMorph = ShellState.overlaysShareRegion(ShellState.previousOverlay, "quicksettings")
                && ShellState.morphFromW > 40 && ShellState.morphFromH > 40;
            morphBehaviorsEnabled = false;
            morphStart = doMorph;
            if (doMorph) {
                pageSlideDir = ShellState.overlaySlideDir(ShellState.previousOverlay, "quicksettings");
                mainCol.opacity = 0.0;
                subPageCol.opacity = 0.0;
            } else {
                mainCol.opacity = 1.0;
                subPageCol.opacity = 1.0;
                mainCol.slideX = 0;
                subPageSlide.x = 0;
            }
            card.state = doMorph ? "morph" : "closed";
            windowVisible = true;
            if (doMorph) morphBehaviorsEnabled = true;
            openTrigger.restart();
        } else {
            hideTooltip(null, true);
            openTrigger.stop();
            if (ShellState.overlaysShareRegion("quicksettings", ShellState.activeOverlay)) {
                morphOutTimer.restart();
            } else {
                card.state = "closed";
            }
        }
    }

    function openSubPage(page) {
        hideTooltip(null, true);
        pageSlideDir = 1;
        wifiPage.resetState();
        activePage = page;
        if (page === "wifi") SystemStatus.refreshWifiNetworks(true);
        else if (page === "bluetooth") SystemStatus.refreshBtDevices();
        else if (page === "audio") {
            soundPage.syncAudioAppsModel();
            SystemStatus.refreshAudioDetails();
        } else if (page === "settings" || page === "templates") {
            if (page === "settings") {
                shellSettingsPage.resetToGeneral();
            }
            ShellState.refreshTemplates();
        } else if (page === "sysmon") {
            SystemMonitor.refresh();
        }
        if (card.state === "open") subPageSlideAnim.restart();
    }

    function goBackPage() {
        pageSlideDir = -1;
        wifiPage.passwordTargetSsid = "";
        if (activePage === "templates" || activePage === "wallpaper_settings") {
            activePage = "settings";
            subPageSlideAnim.restart();
        } else {
            activePage = "";
            mainPageSlideAnim.restart();
        }
    }

    Timer {
        id: openTrigger
        interval: 25
        onTriggered: {
            const wasMorph = qsWin.morphStart;
            qsWin.morphBehaviorsEnabled = true;
            qsWin.morphStart = false;
            card.state = "open";
            if (wasMorph) {
                if (qsWin.activePage === "") mainPageSlideAnim.restart();
                else subPageSlideAnim.restart();
            }
            ShellState.reportOverlayGeometry("quicksettings", 372, card.targetH, 12);
        }
    }

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    exclusiveZone: 0
    color: "transparent"

    WlrLayershell.namespace: "expressive-shade"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: isOpen ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

    // Click outside to close
    MouseArea {
        anchors.fill: parent
        onClicked: ShellState.closeOverlay()
    }

    // =========================================================================
    // Main Pop-in M3E Control Center Card
    // =========================================================================
    Rectangle {
        id: card
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.topMargin: 6
        anchors.rightMargin: qsWin.morphStart ? ShellState.morphFromRight : 12
        readonly property real targetW: qsWin.activePage === "sysmon" ? 500 : 372
        width: qsWin.morphStart ? ShellState.morphFromW : targetW
        readonly property real maxCardHeight: Math.max(360, qsWin.height - 84)
        readonly property real targetH: Math.min(maxCardHeight, (qsWin.activePage === "" ? mainCol.implicitHeight : subPageCol.implicitHeight) + 32)
        height: qsWin.morphStart ? ShellState.morphFromH : targetH
        radius: Theme.radiusExtraLarge
        color: Theme.glassSurface
        border.width: 1
        border.color: Theme.glassBorder
        clip: true

        onTargetHChanged: if (qsWin.isOpen && !qsWin.morphStart) ShellState.reportOverlayGeometry("quicksettings", targetW, targetH, 12)
        onTargetWChanged: if (qsWin.isOpen && !qsWin.morphStart) ShellState.reportOverlayGeometry("quicksettings", targetW, targetH, 12)

        Behavior on anchors.rightMargin {
            enabled: qsWin.morphBehaviorsEnabled
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }
        Behavior on width {
            enabled: qsWin.morphBehaviorsEnabled
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }
        Behavior on height {
            enabled: qsWin.morphBehaviorsEnabled
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }

        focus: qsWin.isOpen
        Keys.onEscapePressed: {
            if (qsWin.activePage !== "") {
                qsWin.goBackPage();
            } else {
                ShellState.closeOverlay();
            }
        }

        MouseArea { anchors.fill: parent }

        transformOrigin: Item.TopRight
        state: "closed"
        opacity: 0.0
        scale: 0.86
        transform: Translate { id: cardTranslate; y: -12 }

        states: [
            State {
                name: "morph"
                PropertyChanges { target: card; opacity: 1.0; scale: 1.0 }
                PropertyChanges { target: cardTranslate; y: 0 }
            },
            State {
                name: "open"
                PropertyChanges { target: card; opacity: 1.0; scale: 1.0 }
                PropertyChanges { target: cardTranslate; y: 0 }
            },
            State {
                name: "closed"
                PropertyChanges { target: card; opacity: 0.0; scale: 0.86 }
                PropertyChanges { target: cardTranslate; y: -12 }
            }
        ]

        transitions: [
            Transition {
                from: "closed"; to: "open"
                ParallelAnimation {
                    NumberAnimation { target: card; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                    SpringAnimation { target: card; property: "scale"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                    SpringAnimation { target: cardTranslate; property: "y"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                }
            },
            Transition {
                from: "open"; to: "closed"
                SequentialAnimation {
                    ParallelAnimation {
                        NumberAnimation { target: card; property: "opacity"; duration: 120; easing.type: Easing.OutQuad }
                        NumberAnimation { target: card; property: "scale"; duration: 130; easing.type: Easing.InCubic }
                        NumberAnimation { target: cardTranslate; property: "y"; duration: 130; easing.type: Easing.InCubic }
                    }
                    ScriptAction {
                        script: { if (!qsWin.isOpen) qsWin.windowVisible = false; }
                    }
                }
            }
        ]

        ParallelAnimation {
            id: mainPageSlideAnim
            NumberAnimation { target: mainCol; property: "slideX"; from: qsWin.pageSlideDir * 28; to: 0; duration: 210; easing.type: Easing.OutCubic }
            NumberAnimation { target: mainCol; property: "opacity"; from: 0.0; to: 1.0; duration: 170; easing.type: Easing.OutQuad }
        }

        ParallelAnimation {
            id: subPageSlideAnim
            NumberAnimation { target: subPageSlide; property: "x"; from: qsWin.pageSlideDir * 28; to: 0; duration: 210; easing.type: Easing.OutCubic }
            NumberAnimation { target: subPageCol; property: "opacity"; from: 0.0; to: 1.0; duration: 170; easing.type: Easing.OutQuad }
        }

        // =====================================================================
        // PAGE 1: Main Expressive Shell / Android 17 Quick Settings View
        // =====================================================================
        QuickSettingsMainPage {
            id: mainCol
            visible: qsWin.activePage === ""
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 16
            onOpenSubPage: page => qsWin.openSubPage(page)
            onTooltipRequested: (target, text) => qsWin.showTooltip(target, text)
            onTooltipDismissed: (target, immediate) => qsWin.hideTooltip(target, immediate)
        }

        // =====================================================================
        // PAGE 2: Inline Sub-Menus
        // =====================================================================
        ColumnLayout {
            id: subPageCol
            visible: qsWin.activePage !== ""
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 16
            spacing: 12
            transform: Translate { id: subPageSlide; x: 0 }

            SubPageHeader {
                activePage: qsWin.activePage
                hotspotBarOpen: wifiPage.hotspotBarOpen
                onGoBack: qsWin.goBackPage()
                onToggleHotspotBar: wifiPage.toggleHotspotBar()
                onTooltipRequested: (target, text) => qsWin.showTooltip(target, text)
                onTooltipDismissed: (target, immediate) => qsWin.hideTooltip(target, immediate)
            }

            EthernetSubPage {
                visible: qsWin.activePage === "wifi" && !SystemStatus.hasWifi
            }

            WifiSubPage {
                id: wifiPage
                visible: qsWin.activePage === "wifi" && SystemStatus.hasWifi
                onTooltipRequested: (target, text) => qsWin.showTooltip(target, text)
                onTooltipDismissed: (target, immediate) => qsWin.hideTooltip(target, immediate)
            }

            BluetoothSubPage {
                visible: qsWin.activePage === "bluetooth"
            }

            SoundSubPage {
                id: soundPage
                visible: qsWin.activePage === "audio"
            }

            ShellSettingsSubPage {
                id: shellSettingsPage
                visible: qsWin.activePage === "settings"
                cardOpen: card.state === "open"
                onOpenSubPage: page => qsWin.openSubPage(page)
            }

            AppTemplatesSubPage {
                visible: qsWin.activePage === "templates"
            }

            WallpaperSettingsSubPage {
                visible: qsWin.activePage === "wallpaper_settings"
            }

            CustomizeSubPage {
                visible: qsWin.activePage === "customize"
            }

            SystemMonitorView {
                visible: qsWin.activePage === "sysmon"
                Layout.fillWidth: true
            }

            ScreenshotsSubPage {
                visible: qsWin.activePage === "screenshot"
            }

            NightLightSubPage {
                visible: qsWin.activePage === "nightlight"
                isActive: qsWin.isOpen && qsWin.activePage === "nightlight"
            }
        }
    }

    // Floating tooltip pill rendered outside `card` so it is never clipped by `card`'s bounds
    Rectangle {
        id: floatingTooltip
        readonly property bool shown: qsWin.isOpen && qsWin.activeTooltipTarget !== null && qsWin.activeTooltipText.length > 0
        readonly property real targetW: floatingTipTxt.implicitWidth + 14
        readonly property real targetX: Math.max(8, Math.min(qsWin.width - targetW - 8, Math.round(qsWin.activeTooltipX - targetW / 2)))
        property real slideOffset: shown ? 0 : -5

        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        scale: shown ? 1.0 : 0.86
        transformOrigin: Item.Top
        z: 200
        height: 22
        width: targetW
        x: targetX
        y: Math.round(qsWin.activeTooltipY + slideOffset)
        radius: 8
        color: Theme.surfaceContainerHighest
        border.width: 1
        border.color: Theme.glassBorder
        clip: true

        Behavior on opacity { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
        Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.005 } }
        Behavior on slideOffset { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.2 } }
        Behavior on x { enabled: qsWin.tooltipSlideEnabled; SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
        Behavior on width { enabled: qsWin.tooltipSlideEnabled; SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }

        Text {
            id: floatingTipTxt
            anchors.centerIn: parent
            text: qsWin.displayedTooltipText
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 10
            font.weight: Font.Medium
        }
    }
}
