import QtQuick
import Expressive 1.0
import "../theme"
import "shades"

// Single lazy-loaded Top Morphing Shade LayerWindow:
// Morphs seamlessly between calendar | media | keyboard | notifications | qs inside ONE GPU surface,
// then destroys itself completely when closed so idle RAM stays flat!
LayerWindow {
    id: shadeWin

    property string activeShade: ""
    property string qsInitialPage: ""
    property bool dockAlways: (Core.config && Core.config.dockMode === "always")
    signal requestClose()
    signal requestOpenOverlay(string name)
    signal requestOpenSettings(string tab)
    signal closedDone()

    property string renderedShade: ""
    property string outgoingShade: ""
    property bool inMorph: false
    property real morphSlideT: 1.0
    property int slideDir: 1
    property bool morphBehaviorsEnabled: false

    // Floating gliding tooltip host (outside card clip)
    property Item activeTooltipTarget: null
    property string activeTooltipText: ""
    property string displayedTooltipText: ""
    property real activeTooltipX: 0
    property real activeTooltipY: 0
    property bool tooltipSlideEnabled: false

    Timer {
        id: tooltipHideTimer
        interval: 90
        onTriggered: {
            shadeWin.activeTooltipTarget = null;
            shadeWin.activeTooltipText = "";
        }
    }

    function showTooltip(target, text) {
        if (!target || !text) {
            hideTooltip(target, true);
            return;
        }
        tooltipHideTimer.stop();
        const pt = target.mapToItem(rootItem, target.width / 2, Core.sideBySide ? 0 : target.height);
        tooltipSlideEnabled = floatingTooltip.opacity > 0.15;
        activeTooltipTarget = target;
        activeTooltipText = text;
        displayedTooltipText = text;
        activeTooltipX = pt.x;
        activeTooltipY = Core.sideBySide ? (pt.y - 34) : (pt.y + 6);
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

    function shadeOrder(name) {
        if (name === "calendar") return 0;
        if (name === "media") return 1;
        if (name === "keyboard") return 2;
        if (name === "notifications") return 3;
        if (name === "qs") return 4;
        return 0;
    }

    function shadeSlideX(name, w) {
        if (!inMorph) return 0;
        if (name === renderedShade) return slideDir * (1.0 - morphSlideT) * w;
        if (name === outgoingShade) return -slideDir * morphSlideT * w;
        return 0;
    }

    function shadeOpacity(name) {
        if (!inMorph) return name === renderedShade ? 1.0 : 0.0;
        if (name === renderedShade) return 0.35 + 0.65 * morphSlideT;
        if (name === outgoingShade) return 1.0 - 0.75 * morphSlideT;
        return 0.0;
    }

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    marginTop: Core.sideBySide ? 0 : 34
    marginBottom: Core.sideBySide ? (dockAlways ? 88 : 34) : 0
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: activeShade.length > 0 ? "ondemand" : "none"
    scope: "expressive-shade"

    Timer {
        id: openTrigger
        interval: 16
        onTriggered: {
            shadeWin.morphBehaviorsEnabled = true;
            card.state = "open";
        }
    }

    onActiveShadeChanged: {
        hideTooltip(null, true);
        if (activeShade.length > 0) {
            const wasOpen = renderedShade.length > 0 && card.state === "open";
            if (wasOpen && renderedShade !== activeShade) {
                morphSlideAnim.stop();
                slideDir = shadeOrder(activeShade) >= shadeOrder(renderedShade) ? 1 : -1;
                outgoingShade = renderedShade;
                renderedShade = activeShade;
                inMorph = true;
                morphSlideT = 0.0;
                morphSlideAnim.start();
            } else {
                morphSlideAnim.stop();
                outgoingShade = "";
                inMorph = false;
                morphSlideT = 1.0;
                renderedShade = activeShade;
                if (card.state !== "open") {
                    openTrigger.restart();
                }
            }
        } else {
            openTrigger.stop();
            card.state = "closed";
        }
    }

    Component.onCompleted: {
        if (activeShade.length > 0) {
            renderedShade = activeShade;
            openTrigger.restart();
        }
    }

    Item {
        id: rootItem
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: {
            if (shadeWin.renderedShade === "qs" && qsContent.activePage !== "") {
                qsContent.goBackPage();
            } else {
                shadeWin.requestClose();
            }
        }

        // Click outside card to close
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: shadeWin.requestClose()
        }

        readonly property real maxH: Math.max(260, rootItem.height - 24)
        readonly property real targetW: {
            if (shadeWin.renderedShade === "calendar") return 324;
            if (shadeWin.renderedShade === "media") return 396;
            if (shadeWin.renderedShade === "keyboard") return 312;
            if (shadeWin.renderedShade === "notifications") return 388;
            if (shadeWin.renderedShade === "qs") return qsContent.preferredWidth;
            return 372;
        }
        readonly property real targetH: {
            let h = 360;
            if (shadeWin.renderedShade === "calendar") h = calContent.preferredHeight;
            else if (shadeWin.renderedShade === "media") h = 194;
            else if (shadeWin.renderedShade === "keyboard") h = kbContent.preferredHeight;
            else if (shadeWin.renderedShade === "notifications") h = notifContent.preferredHeight;
            else if (shadeWin.renderedShade === "qs") h = qsContent.preferredHeight;
            return Math.max(120, Math.min(maxH, h));
        }
        readonly property real targetX: {
            if (shadeWin.renderedShade === "calendar") return 12;
            if (shadeWin.renderedShade === "media") return Math.max(12, rootItem.width - targetW - 72);
            return Math.max(12, rootItem.width - targetW - 12);
        }
        readonly property real targetY: Core.sideBySide
            ? Math.max(8, rootItem.height - targetH - 6)
            : 6

        Rectangle {
            id: card
            x: rootItem.targetX
            y: rootItem.targetY
            width: rootItem.targetW
            height: rootItem.targetH
            radius: Theme.radiusExtraLarge
            color: shadeWin.renderedShade === "media" ? Theme.surfaceContainer : Theme.glassSurface
            border.width: 1
            border.color: shadeWin.renderedShade === "media" ? Theme.alpha("#FFFFFF", 0.16) : Theme.glassBorder
            clip: true

            Behavior on x {
                enabled: shadeWin.morphBehaviorsEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on y {
                enabled: shadeWin.morphBehaviorsEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on width {
                enabled: shadeWin.morphBehaviorsEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on height {
                enabled: shadeWin.morphBehaviorsEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }

            // Absorb clicks inside the card
            MouseArea { anchors.fill: parent }

            transformOrigin: {
                if (shadeWin.renderedShade === "calendar") {
                    return Core.sideBySide ? Item.BottomLeft : Item.TopLeft;
                }
                return Core.sideBySide ? Item.BottomRight : Item.TopRight;
            }

            state: "closed"
            opacity: 0.0
            scale: 0.86
            transform: Translate { id: cardTranslate; y: Core.sideBySide ? 12 : -12 }

            states: [
                State {
                    name: "open"
                    PropertyChanges { target: card; opacity: 1.0; scale: 1.0 }
                    PropertyChanges { target: cardTranslate; y: 0 }
                },
                State {
                    name: "closed"
                    PropertyChanges { target: card; opacity: 0.0; scale: 0.86 }
                    PropertyChanges { target: cardTranslate; y: Core.sideBySide ? 12 : -12 }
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
                                if (shadeWin.activeShade === "") {
                                    shadeWin.closedDone();
                                }
                            }
                        }
                    }
                }
            ]

            SequentialAnimation {
                id: morphSlideAnim
                NumberAnimation {
                    target: shadeWin
                    property: "morphSlideT"
                    from: 0.0
                    to: 1.0
                    duration: 210
                    easing.type: Easing.OutCubic
                }
                ScriptAction {
                    script: {
                        shadeWin.inMorph = false;
                        shadeWin.outgoingShade = "";
                        shadeWin.morphSlideT = 1.0;
                    }
                }
            }

            Item {
                id: contentHost
                anchors.fill: parent

                CalendarShadeContent {
                    id: calContent
                    anchors.fill: parent
                    visible: shadeWin.renderedShade === "calendar" || (shadeWin.inMorph && shadeWin.outgoingShade === "calendar")
                    opacity: shadeWin.shadeOpacity("calendar")
                    transform: Translate { x: shadeWin.shadeSlideX("calendar", contentHost.width) }
                    active: shadeWin.activeShade === "calendar"
                }

                MediaShadeContent {
                    id: mediaContent
                    anchors.fill: parent
                    visible: shadeWin.renderedShade === "media" || (shadeWin.inMorph && shadeWin.outgoingShade === "media")
                    opacity: shadeWin.shadeOpacity("media")
                    transform: Translate { x: shadeWin.shadeSlideX("media", contentHost.width) }
                    active: shadeWin.activeShade === "media"
                    onRequestClose: shadeWin.requestClose()
                    onOpenAudioMixer: {
                        qsContent.openSubPage("audio");
                        shadeWin.requestOpenOverlay("qs");
                    }
                }

                KeyboardShadeContent {
                    id: kbContent
                    anchors.fill: parent
                    visible: shadeWin.renderedShade === "keyboard" || (shadeWin.inMorph && shadeWin.outgoingShade === "keyboard")
                    opacity: shadeWin.shadeOpacity("keyboard")
                    transform: Translate { x: shadeWin.shadeSlideX("keyboard", contentHost.width) }
                    onRequestClose: shadeWin.requestClose()
                }

                NotificationsShadeContent {
                    id: notifContent
                    anchors.fill: parent
                    visible: shadeWin.renderedShade === "notifications" || (shadeWin.inMorph && shadeWin.outgoingShade === "notifications")
                    opacity: shadeWin.shadeOpacity("notifications")
                    transform: Translate { x: shadeWin.shadeSlideX("notifications", contentHost.width) }
                    maxBodyHeight: Math.max(240, Math.min(490, rootItem.maxH - 110))
                    onRequestClose: shadeWin.requestClose()
                    onOpenQuickSettings: shadeWin.requestOpenOverlay("qs")
                }

                QuickSettingsContent {
                    id: qsContent
                    anchors.fill: parent
                    visible: shadeWin.renderedShade === "qs" || (shadeWin.inMorph && shadeWin.outgoingShade === "qs")
                    opacity: shadeWin.shadeOpacity("qs")
                    transform: Translate { x: shadeWin.shadeSlideX("qs", contentHost.width) }
                    initialPage: shadeWin.qsInitialPage
                    onRequestClose: shadeWin.requestClose()
                    onOpenOverlay: name => shadeWin.requestOpenOverlay(name)
                    onOpenSettings: tab => shadeWin.requestOpenSettings(tab)
                    onTooltipRequested: (target, text) => shadeWin.showTooltip(target, text)
                    onTooltipDismissed: (target, immediate) => shadeWin.hideTooltip(target, immediate)
                }
            }
        }

        // Gliding floating tooltip (renders outside card so it never clips)
        Rectangle {
            id: floatingTooltip
            z: 99
            readonly property bool shown: shadeWin.activeTooltipText.length > 0 && shadeWin.activeShade === "qs"
            visible: opacity > 0.01
            opacity: shown ? 1.0 : 0.0
            scale: shown ? 1.0 : 0.88
            width: tipTxt.implicitWidth + 18
            height: tipTxt.implicitHeight + 10
            x: Math.max(8, Math.min(rootItem.width - width - 8, shadeWin.activeTooltipX - width / 2))
            y: Math.max(8, Math.min(rootItem.height - height - 8, shadeWin.activeTooltipY))
            radius: 10
            color: Theme.surfaceContainerHighest
            border.width: 1
            border.color: Theme.glassBorder

            Behavior on x {
                enabled: shadeWin.tooltipSlideEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on y {
                enabled: shadeWin.tooltipSlideEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }

            Text {
                id: tipTxt
                anchors.centerIn: parent
                text: shadeWin.displayedTooltipText
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
        }
    }
}
