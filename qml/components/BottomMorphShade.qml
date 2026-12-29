import QtQuick
import Expressive 1.0
import "../theme"
import "bottom"

// Single lazy-loaded Bottom Morphing Shade LayerWindow:
// Morphs seamlessly between launcher | wallpapers | session inside ONE GPU surface,
// then destroys itself completely when closed so idle RAM stays flat!
LayerWindow {
    id: botWin

    property string activeOverlay: ""
    property string dockMode: (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup"
    signal requestClose()
    signal requestOpenOverlay(string name)
    signal requestOpenSettings(string tab)
    signal requestCapture(string mode)
    signal requestAppMenu(string appId, bool pinned, var wins, real anchorX)
    signal closedDone()

    property string renderedOverlay: ""
    property string outgoingOverlay: ""
    property bool inMorph: false
    property real morphSlideT: 1.0
    property int slideDir: 1
    property bool morphBehaviorsEnabled: false

    function overlayOrder(name) {
        if (name === "launcher") return 0;
        if (name === "wallpapers") return 1;
        if (name === "session") return 2;
        return 0;
    }

    function slideXFor(name, w) {
        if (!inMorph) return 0;
        if (name === renderedOverlay) return slideDir * (1.0 - morphSlideT) * w;
        if (name === outgoingOverlay) return -slideDir * morphSlideT * w;
        return 0;
    }

    function opacityFor(name) {
        if (!inMorph) return name === renderedOverlay ? 1.0 : 0.0;
        if (name === renderedOverlay) return 0.35 + 0.65 * morphSlideT;
        if (name === outgoingOverlay) return 1.0 - 0.75 * morphSlideT;
        return 0.0;
    }

    function focusActiveContent() {
        if (renderedOverlay === "launcher") launcherContent.focusSearch();
        else if (renderedOverlay === "session") sessionContent.focusKeys();
        else if (renderedOverlay === "wallpapers") wpContent.focusView();
        else rootItem.forceActiveFocus();
    }

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    marginTop: Core.sideBySide ? 0 : 34
    marginBottom: {
        const base = dockMode === "off" ? 0 : (dockMode === "popup" ? 74 : 54);
        return Core.sideBySide ? Math.max(base, 34) : base;
    }
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: activeOverlay.length > 0 ? "exclusive" : "none"
    maskEnabled: activeOverlay.length === 0
    scope: "expressive-launcher"

    Timer {
        id: openTrigger
        interval: 16
        onTriggered: {
            botWin.morphBehaviorsEnabled = true;
            card.state = "open";
            botWin.focusActiveContent();
            Core.playSound("panelExpand", 0);
        }
    }

    property bool _closedEmitted: false

    function finishClose() {
        if (_closedEmitted || activeOverlay.length > 0) return;
        _closedEmitted = true;
        openTrigger.stop();
        closeGuardTimer.stop();
        layerVisible = false;
        closedDone();
    }

    Timer {
        id: closeGuardTimer
        interval: 260
        onTriggered: {
            if (botWin.activeOverlay === "") {
                botWin.finishClose();
            }
        }
    }

    onActiveOverlayChanged: {
        if (activeOverlay.length > 0) {
            closeGuardTimer.stop();
            const wasOpen = renderedOverlay.length > 0 && card.state === "open";
            if (activeOverlay === "wallpapers") {
                Core.dispatch("wallpaper.refresh", {});
            }
            if (wasOpen && renderedOverlay !== activeOverlay) {
                morphSlideAnim.stop();
                slideDir = overlayOrder(activeOverlay) >= overlayOrder(renderedOverlay) ? 1 : -1;
                outgoingOverlay = renderedOverlay;
                renderedOverlay = activeOverlay;
                inMorph = true;
                morphSlideT = 0.0;
                morphSlideAnim.start();
                focusActiveContent();
                Core.playSound("panelExpand", 0);
            } else {
                morphSlideAnim.stop();
                outgoingOverlay = "";
                inMorph = false;
                morphSlideT = 1.0;
                renderedOverlay = activeOverlay;
                if (card.state !== "open") {
                    openTrigger.restart();
                } else {
                    focusActiveContent();
                }
            }
        } else {
            openTrigger.stop();
            if (card.state === "open") {
                Core.playSound("panelCollapse", 0);
                card.state = "closed";
                closeGuardTimer.restart();
            } else {
                Qt.callLater(botWin.finishClose);
            }
        }
    }

    Component.onCompleted: {
        if (activeOverlay.length > 0) {
            if (activeOverlay === "wallpapers") {
                Core.dispatch("wallpaper.refresh", {});
            }
            renderedOverlay = activeOverlay;
            openTrigger.restart();
        }
    }

    Item {
        id: rootItem
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: botWin.requestClose()

        // Click outside card to close
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: botWin.requestClose()
        }

        readonly property real maxW: Math.max(360, rootItem.width - 28)
        readonly property real maxH: Math.max(180, rootItem.height - 24)
        readonly property real targetW: {
            let w = 680;
            if (botWin.renderedOverlay === "launcher" && launcherContent.wantsWideLayout) w = 1040;
            else if (botWin.renderedOverlay === "wallpapers") w = 720;
            else if (botWin.renderedOverlay === "session") w = 468;
            return Math.min(maxW, w);
        }
        readonly property real targetH: {
            let h = 540;
            if (botWin.renderedOverlay === "wallpapers") h = 490;
            else if (botWin.renderedOverlay === "session") h = sessionContent.preferredHeight;
            return Math.max(140, Math.min(maxH, h));
        }

        Rectangle {
            id: card
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: botWin.dockMode === "off" ? 18 : 12
            width: rootItem.targetW
            height: rootItem.targetH
            radius: Theme.radiusExtraLarge
            color: Theme.glassSurface
            border.width: 1
            border.color: Theme.glassBorder
            clip: true

            Behavior on width {
                enabled: botWin.morphBehaviorsEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on height {
                enabled: botWin.morphBehaviorsEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }

            // Absorb clicks inside the card (including right-click so it never dismisses the shade)
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
            }

            transformOrigin: Item.Bottom
            state: "closed"
            opacity: 0.0
            scale: 0.86
            transform: Translate { id: cardTranslate; y: 18 }

            states: [
                State {
                    name: "open"
                    PropertyChanges { target: card; opacity: 1.0; scale: 1.0 }
                    PropertyChanges { target: cardTranslate; y: 0 }
                },
                State {
                    name: "closed"
                    PropertyChanges { target: card; opacity: 0.0; scale: 0.86 }
                    PropertyChanges { target: cardTranslate; y: 18 }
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
                            script: {
                                if (botWin.activeOverlay === "") {
                                    botWin.finishClose();
                                }
                            }
                        }
                    }
                }
            ]

            SequentialAnimation {
                id: morphSlideAnim
                NumberAnimation {
                    target: botWin
                    property: "morphSlideT"
                    from: 0.0
                    to: 1.0
                    duration: 210
                    easing.type: Easing.OutCubic
                }
                ScriptAction {
                    script: {
                        botWin.inMorph = false;
                        botWin.outgoingOverlay = "";
                        botWin.morphSlideT = 1.0;
                    }
                }
            }

            Item {
                id: contentHost
                anchors.fill: parent

                LauncherContent {
                    id: launcherContent
                    anchors.fill: parent
                    visible: botWin.renderedOverlay === "launcher" || (botWin.inMorph && botWin.outgoingOverlay === "launcher")
                    opacity: botWin.opacityFor("launcher")
                    transform: Translate { x: botWin.slideXFor("launcher", contentHost.width) }
                    active: botWin.activeOverlay === "launcher"
                    onRequestClose: botWin.requestClose()
                    onRequestOpenOverlay: name => botWin.requestOpenOverlay(name)
                    onRequestOpenSettings: tab => botWin.requestOpenSettings(tab)
                    onRequestCapture: mode => botWin.requestCapture(mode)
                    onRequestAppMenu: (appId, pinned, wins, anchorX) => botWin.requestAppMenu(appId, pinned, wins, anchorX)
                }

                WallpaperPickerContent {
                    id: wpContent
                    anchors.fill: parent
                    visible: botWin.renderedOverlay === "wallpapers" || (botWin.inMorph && botWin.outgoingOverlay === "wallpapers")
                    opacity: botWin.opacityFor("wallpapers")
                    transform: Translate { x: botWin.slideXFor("wallpapers", contentHost.width) }
                    active: botWin.activeOverlay === "wallpapers"
                    onRequestClose: botWin.requestClose()
                    onRequestOpenSettings: tab => botWin.requestOpenSettings(tab)
                }

                SessionOverlayContent {
                    id: sessionContent
                    anchors.fill: parent
                    visible: botWin.renderedOverlay === "session" || (botWin.inMorph && botWin.outgoingOverlay === "session")
                    opacity: botWin.opacityFor("session")
                    transform: Translate { x: botWin.slideXFor("session", contentHost.width) }
                    onRequestClose: botWin.requestClose()
                }
            }
        }
    }
}
