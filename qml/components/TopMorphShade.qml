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
    readonly property string qsActivePage: qsContent.activePage
    property real mediaVolumeAnchorX: -1
    property var pluginPopupSpec: null
    property bool dockAlways: (Core.config && Core.config.dockMode === "always")
    signal requestClose()
    signal requestOpenOverlay(string name)
    signal requestOpenSettings(string tab)
    signal requestCapture(string mode)
    signal closedDone()

    property string renderedShade: ""
    property string outgoingShade: ""
    property var renderedPluginSpec: null
    property var outgoingPluginSpec: null
    property string _pluginLoadError: ""
    property string _pluginLoadedKey: ""
    property bool inMorph: false
    property real morphSlideT: 1.0
    property int slideDir: 1
    property bool morphBehaviorsEnabled: false

    function isPluginShade(name) {
        return String(name || "").startsWith("plugin:");
    }

    function loadPluginInto(loader, spec) {
        if (!loader) return;
        if (!spec || !spec.popupUrl || String(spec.popupUrl).length === 0) {
            loader.source = "";
            return;
        }
        const url = String(spec.popupUrl) + "?r=" + Number(spec.reloadSeq || 0);
        loader.setSource(url, { api: spec.api });
    }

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
        if (name === "media" || name === "mediaVolume") return 1;
        if (name === "keyboard") return 2;
        if (name === "notifications") return 3;
        if (name === "qs") return 4;
        return 2;
    }

    function shadeAnchorX(name, spec) {
        if (isPluginShade(name)) {
            if (spec && spec.anchorX !== undefined) return Number(spec.anchorX);
            return rootItem.width * 0.5;
        }
        if (name === "calendar") return 174;
        if (name === "mediaVolume" && mediaVolumeAnchorX > 0) return mediaVolumeAnchorX;
        if (name === "media" || name === "mediaVolume") return Math.max(12, rootItem.width - 270);
        if (name === "keyboard") return Math.max(12, rootItem.width - 160);
        if (name === "notifications") return Math.max(12, rootItem.width - 110);
        if (name === "qs") return Math.max(12, rootItem.width - 50);
        return Math.max(12, rootItem.width - 190);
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
    maskEnabled: activeShade.length === 0
    scope: "expressive-shade"

    Timer {
        id: openTrigger
        interval: 16
        onTriggered: {
            shadeWin.morphBehaviorsEnabled = true;
            card.state = "open";
            Core.playSound("panelExpand", 0);
        }
    }

    onPluginPopupSpecChanged: {
        // Handle live reload of an already-open plugin popover without closing it.
        if (isPluginShade(activeShade) && pluginPopupSpec && pluginPopupSpec.slotRef === activeShade) {
            const nextKey = String(pluginPopupSpec.slotRef) + "#" + Number(pluginPopupSpec.reloadSeq || 0);
            renderedPluginSpec = pluginPopupSpec;
            if (_pluginLoadedKey !== nextKey && renderedShade === activeShade) {
                _pluginLoadError = "";
                _pluginLoadedKey = nextKey;
                loadPluginInto(pluginLoader, renderedPluginSpec);
            }
        }
    }

    property bool _closedEmitted: false

    function finishClose() {
        if (_closedEmitted || activeShade.length > 0) return;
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
            if (shadeWin.activeShade === "") {
                shadeWin.finishClose();
            }
        }
    }

    onActiveShadeChanged: {
        hideTooltip(null, true);
        if (activeShade.length > 0) {
            closeGuardTimer.stop();
            const wasOpen = renderedShade.length > 0 && card.state === "open";
            const nextIsPlugin = isPluginShade(activeShade);
            const prevIsPlugin = isPluginShade(renderedShade);
            if (wasOpen && renderedShade !== activeShade) {
                morphSlideAnim.stop();
                const prevSpec = prevIsPlugin ? renderedPluginSpec : null;
                const nextSpec = nextIsPlugin ? pluginPopupSpec : null;
                slideDir = (!prevIsPlugin && !nextIsPlugin)
                    ? (shadeOrder(activeShade) >= shadeOrder(renderedShade) ? 1 : -1)
                    : (shadeAnchorX(activeShade, nextSpec) >= shadeAnchorX(renderedShade, prevSpec) ? 1 : -1);
                outgoingShade = renderedShade;
                outgoingPluginSpec = prevIsPlugin ? renderedPluginSpec : null;
                renderedShade = activeShade;
                renderedPluginSpec = nextSpec;
                if (prevIsPlugin && nextIsPlugin) {
                    loadPluginInto(pluginOutgoingLoader, outgoingPluginSpec);
                } else {
                    pluginOutgoingLoader.source = "";
                }
                if (nextIsPlugin) {
                    _pluginLoadError = "";
                    _pluginLoadedKey = String(activeShade) + "#" + Number((nextSpec && nextSpec.reloadSeq) || 0);
                    loadPluginInto(pluginLoader, nextSpec);
                }
                inMorph = true;
                morphSlideT = 0.0;
                morphSlideAnim.start();
                Core.playSound("panelExpand", 0);
            } else {
                morphSlideAnim.stop();
                outgoingShade = "";
                outgoingPluginSpec = null;
                pluginOutgoingLoader.source = "";
                inMorph = false;
                morphSlideT = 1.0;
                renderedShade = activeShade;
                if (nextIsPlugin) {
                    renderedPluginSpec = pluginPopupSpec;
                    _pluginLoadError = "";
                    _pluginLoadedKey = String(activeShade) + "#" + Number((pluginPopupSpec && pluginPopupSpec.reloadSeq) || 0);
                    loadPluginInto(pluginLoader, renderedPluginSpec);
                } else {
                    renderedPluginSpec = null;
                }
                if (card.state !== "open") {
                    openTrigger.restart();
                }
            }
        } else {
            openTrigger.stop();
            if (card.state === "open") {
                Core.playSound("panelCollapse", 0);
                card.state = "closed";
                closeGuardTimer.restart();
            } else {
                Qt.callLater(shadeWin.finishClose);
            }
        }
    }

    Component.onCompleted: {
        if (activeShade.length > 0) {
            renderedShade = activeShade;
            if (isPluginShade(activeShade) && pluginPopupSpec) {
                renderedPluginSpec = pluginPopupSpec;
                _pluginLoadedKey = String(activeShade) + "#" + Number(pluginPopupSpec.reloadSeq || 0);
                loadPluginInto(pluginLoader, renderedPluginSpec);
            }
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
        readonly property bool isPluginRendered: shadeWin.isPluginShade(shadeWin.renderedShade)
        readonly property real targetW: {
            if (isPluginRendered) {
                const it = pluginLoader.item;
                const w = it ? ((it.preferredWidth !== undefined && it.preferredWidth > 0) ? Number(it.preferredWidth) : Number(it.implicitWidth || 0)) : 0;
                return Math.max(200, Math.min(rootItem.width - 24, w > 0 ? w : 340));
            }
            if (shadeWin.renderedShade === "calendar") return 324;
            if (shadeWin.renderedShade === "media") return 396;
            if (shadeWin.renderedShade === "mediaVolume") return mediaVolContent.preferredWidth;
            if (shadeWin.renderedShade === "keyboard") return 312;
            if (shadeWin.renderedShade === "notifications") return 388;
            if (shadeWin.renderedShade === "qs") return qsContent.preferredWidth;
            return 372;
        }
        readonly property real targetH: {
            let h = 360;
            if (isPluginRendered) {
                const it = pluginLoader.item;
                const ph = it ? ((it.preferredHeight !== undefined && it.preferredHeight > 0) ? Number(it.preferredHeight) : Number(it.implicitHeight || 0)) : 0;
                h = ph > 0 ? ph : 320;
            } else if (shadeWin.renderedShade === "calendar") h = calContent.preferredHeight;
            else if (shadeWin.renderedShade === "media") h = 194;
            else if (shadeWin.renderedShade === "mediaVolume") h = mediaVolContent.preferredHeight;
            else if (shadeWin.renderedShade === "keyboard") h = kbContent.preferredHeight;
            else if (shadeWin.renderedShade === "notifications") h = notifContent.preferredHeight;
            else if (shadeWin.renderedShade === "qs") h = qsContent.preferredHeight;
            return Math.max(56, Math.min(maxH, h));
        }
        readonly property real targetX: {
            if (isPluginRendered) {
                const ax = (shadeWin.renderedPluginSpec && shadeWin.renderedPluginSpec.anchorX !== undefined)
                    ? Number(shadeWin.renderedPluginSpec.anchorX)
                    : (rootItem.width - targetW / 2 - 12);
                return Math.max(12, Math.min(rootItem.width - targetW - 12, Math.round(ax - targetW / 2)));
            }
            if (shadeWin.renderedShade === "calendar") return 12;
            if (shadeWin.renderedShade === "mediaVolume") {
                const ax = shadeWin.mediaVolumeAnchorX > 0 ? shadeWin.mediaVolumeAnchorX : (rootItem.width - targetW / 2 - 72);
                return Math.max(12, Math.min(rootItem.width - targetW - 12, Math.round(ax - targetW / 2)));
            }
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
            radius: shadeWin.renderedShade === "mediaVolume" ? Theme.radiusLarge : Theme.radiusExtraLarge
            color: shadeWin.renderedShade === "media" ? Theme.surfaceContainer : Theme.glassSurface
            border.width: 1
            border.color: shadeWin.renderedShade === "media" ? Theme.alpha("#FFFFFF", 0.16) : Theme.glassBorder
            clip: true

            Behavior on radius {
                enabled: shadeWin.morphBehaviorsEnabled
                NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic }
            }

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
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
            }

            transformOrigin: {
                if (rootItem.isPluginRendered) {
                    const center = rootItem.targetX + rootItem.targetW / 2;
                    if (center < rootItem.width * 0.35) {
                        return Core.sideBySide ? Item.BottomLeft : Item.TopLeft;
                    }
                    if (center > rootItem.width * 0.65) {
                        return Core.sideBySide ? Item.BottomRight : Item.TopRight;
                    }
                    return Core.sideBySide ? Item.Bottom : Item.Top;
                }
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
                                    shadeWin.finishClose();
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
                        shadeWin.outgoingPluginSpec = null;
                        pluginOutgoingLoader.source = "";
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
                    onRequestClose: shadeWin.requestClose()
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

                MediaVolumeShadeContent {
                    id: mediaVolContent
                    anchors.fill: parent
                    visible: shadeWin.renderedShade === "mediaVolume" || (shadeWin.inMorph && shadeWin.outgoingShade === "mediaVolume")
                    opacity: shadeWin.shadeOpacity("mediaVolume")
                    transform: Translate { x: shadeWin.shadeSlideX("mediaVolume", contentHost.width) }
                    onRequestClose: shadeWin.requestClose()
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
                    onRequestCapture: mode => shadeWin.requestCapture(mode)
                    onTooltipRequested: (target, text) => shadeWin.showTooltip(target, text)
                    onTooltipDismissed: (target, immediate) => shadeWin.hideTooltip(target, immediate)
                }

                // Plugin popover host (incoming / active)
                Item {
                    id: pluginIncomingHost
                    anchors.fill: parent
                    visible: shadeWin.isPluginShade(shadeWin.renderedShade)
                    opacity: shadeWin.shadeOpacity(shadeWin.renderedShade)
                    transform: Translate { x: shadeWin.shadeSlideX(shadeWin.renderedShade, contentHost.width) }

                    Loader {
                        id: pluginLoader
                        anchors.fill: parent
                        visible: status !== Loader.Error
                        onStatusChanged: {
                            if (status === Loader.Error) {
                                shadeWin._pluginLoadError = sourceComponent ? sourceComponent.errorString() : "Popup load error";
                                console.warn("Plugin popup load failed (" + shadeWin.renderedShade + "):", shadeWin._pluginLoadError);
                            }
                        }
                    }

                    Text {
                        anchors.fill: parent
                        anchors.margins: 16
                        visible: pluginLoader.status === Loader.Error
                        wrapMode: Text.WordWrap
                        color: Theme.error
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                        text: shadeWin._pluginLoadError
                    }
                }

                // Plugin popover host (outgoing during plugin -> plugin morph)
                Loader {
                    id: pluginOutgoingLoader
                    anchors.fill: parent
                    visible: shadeWin.inMorph && shadeWin.isPluginShade(shadeWin.outgoingShade) && shadeWin.outgoingShade !== shadeWin.renderedShade
                    opacity: shadeWin.shadeOpacity(shadeWin.outgoingShade)
                    transform: Translate { x: shadeWin.shadeSlideX(shadeWin.outgoingShade, contentHost.width) }
                }
            }
        }

        // Gliding floating tooltip (renders outside card so it never clips)
        Rectangle {
            id: floatingTooltip
            z: 99
            readonly property bool shown: shadeWin.activeTooltipText.length > 0 && (shadeWin.activeShade === "qs" || shadeWin.isPluginShade(shadeWin.activeShade))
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
