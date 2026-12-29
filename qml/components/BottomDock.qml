import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"

// Exact v1 Expressive BottomDock using public LayerShellQt + QRegion input mask!
LayerWindow {
    id: dock

    property bool bottomOverlayOpen: false
    property bool suppressHover: false
    property var sharedUnpinnedOrder: []
    signal toggleLauncher()
    signal requestAppMenu(string appId, bool pinned, var wins, real anchorX)
    signal unpinnedOrderEdited(var order)

    readonly property string dockMode: (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup"
    readonly property bool isPopupMode: dockMode === "popup"
    readonly property bool isOff: dockMode === "off"
    readonly property bool gameMode: Boolean(Core.config && Core.config.dockGameMode)
    readonly property var suppressApps: (Core.config && Core.config.dockSuppressApps) ? Core.config.dockSuppressApps : []

    readonly property string myScreenName: (dock.targetScreenName && dock.targetScreenName.length > 0)
        ? String(dock.targetScreenName)
        : (dock.screen ? String(dock.screen.name || "") : "")

    readonly property var myScreenObj: {
        const target = myScreenName;
        const screens = Qt.application.screens || [];
        if (target) {
            for (let i = 0; i < screens.length; i++) {
                if (screens[i] && String(screens[i].name || "") === target) {
                    return screens[i];
                }
            }
        }
        return dock.screen || null;
    }

    function matchesOutput(w) {
        if (!myScreenName || !w || !w.output) return true;
        return String(w.output) === myScreenName;
    }

    function isWindowExcluded(w) {
        const patterns = suppressApps;
        if (!patterns || patterns.length === 0) return false;
        const appLo = String(w.appId || "").toLowerCase();
        const titleLo = String(w.title || "").toLowerCase();
        for (let i = 0; i < patterns.length; i++) {
            const pat = String(patterns[i] || "").trim().toLowerCase();
            if (!pat) continue;
            if ((appLo && appLo.indexOf(pat) !== -1) || (titleLo && titleLo.indexOf(pat) !== -1)) {
                return true;
            }
        }
        return false;
    }

    readonly property bool isFullscreen: {
        const wins = allWindows;
        const scr = myScreenObj;
        const outX = scr ? Number(scr.virtualX || 0) : 0;
        const outY = scr ? Number(scr.virtualY || 0) : 0;
        const outW = scr ? Number(scr.width || 0) : 0;
        const outH = scr ? Number(scr.height || 0) : 0;
        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            if (!w || !w.visible || w.minimized || w.scratchpad) continue;
            if (!matchesOutput(w)) continue;
            if (w.fullscreen || w.windowedFullscreen) {
                return true;
            }
            if (outW > 0 && outH > 0) {
                const wx = Number(w.x || 0);
                const wy = Number(w.y || 0);
                const ww = Number(w.w || 0);
                const wh = Number(w.h || 0);
                if (Math.abs(wx - outX) <= 2 && Math.abs(wy - outY) <= 2
                        && ww >= outW - 2 && wh >= outH - 2) {
                    return true;
                }
            }
        }
        return false;
    }

    function isOnMonitorViewport(w, outX, outY, outW, outH) {
        if (outW <= 0 || outH <= 0) return true;
        const ww = Number(w.w || 0);
        const wh = Number(w.h || 0);
        // Backends like wlroots foreign-toplevel don't report geometry (w=0, h=0): treat as on-viewport.
        if (ww <= 0 || wh <= 0) return true;
        const wx = Number(w.x || 0);
        const wy = Number(w.y || 0);
        return (wx + ww) > (outX + 4) && wx < (outX + outW - 4)
            && (wy + wh) > (outY + 4) && wy < (outY + outH - 4);
    }

    readonly property bool isSuppressed: {
        if (gameMode || isFullscreen) return true;
        const wins = allWindows;
        const scr = myScreenObj;
        const outX = scr ? Number(scr.virtualX || 0) : 0;
        const outY = scr ? Number(scr.virtualY || 0) : 0;
        const outW = scr ? Number(scr.width || 0) : 0;
        const outH = scr ? Number(scr.height || 0) : 0;
        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            if (!w || !w.visible || w.minimized || w.scratchpad) continue;
            if (!matchesOutput(w)) continue;
            const onViewport = isOnMonitorViewport(w, outX, outY, outW, outH);
            if (!onViewport) continue;
            if (String(w.contentType || "").toLowerCase() === "game") {
                return true;
            }
            if (isWindowExcluded(w)) {
                return true;
            }
        }
        return false;
    }

    onIsSuppressedChanged: {
        if (isSuppressed) {
            hovered = false;
        }
    }

    property bool hovered: false
    property bool _soundReady: false

    // Drag-to-reorder state (shared across pinned and unpinned sections)
    readonly property int slotWidth: 40
    readonly property int slotHeight: 42
    readonly property int slotSpacing: 10
    readonly property int slotStep: slotWidth + slotSpacing
    property bool dragActive: false
    property string dragSection: ""
    property int dragFromIdx: -1
    property int dragToIdx: -1
    property string dragAppId: ""
    property real dragPointerX: 0
    property real dragGrabOffsetX: 0

    onDragActiveChanged: {
        if (!dragActive && !dockHoverRoot.pointerInside) {
            hideTimer.restart();
        }
    }

    onSharedUnpinnedOrderChanged: syncDockModels()

    readonly property bool revealed: !isOff
        && (!isPopupMode || (hovered && !isSuppressed && !suppressHover) || bottomOverlayOpen || dragActive)
        && (!isSuppressed || bottomOverlayOpen)

    onRevealedChanged: {
        if (_soundReady && isPopupMode) {
            Core.playSound(revealed ? "panelExpand" : "panelCollapse", 0);
        }
    }

    layerVisible: !isOff && (!isSuppressed || bottomOverlayOpen)
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    marginBottom: Core.sideBySide ? 34 : 0
    height: isPopupMode ? 74 : 54
    exclusiveZone: (!Core.sideBySide && dockMode === "always" && !isSuppressed) ? 54 : -1
    layer: "overlay"
    keyboardFocus: "none"
    scope: "expressive-dock"

    // Native Qt6 QWindow::setMask(QRegion) -> wl_surface.set_input_region!
    // In Popup mode: 6px trigger strip when hidden; full stationary pill footprint when revealed.
    maskEnabled: isPopupMode || isSuppressed
    maskRect: {
        if (isSuppressed && !revealed) {
            return Qt.rect(0, 0, 0, 0);
        }
        if (revealed) {
            const w = Math.min(dock.width, Math.max(240, Math.round(surface.width) + 20));
            const x = Math.max(0, Math.round((dock.width - w) / 2));
            return Qt.rect(x, 0, w, dock.height);
        }
        const stripH = Core.sideBySide ? 10 : 6;
        return Qt.rect(0, Math.max(0, dock.height - stripH), Math.max(1, dock.width), stripH);
    }

    ListModel { id: pinnedModel }
    ListModel { id: unpinnedModel }

    readonly property var allWindows: (Core.umbriel && Core.umbriel.windows) ? Core.umbriel.windows : []
    property var lastCycledWindowByApp: ({})

    function visualIndexFor(section, idx) {
        if (!dragActive || dragSection !== section || dragFromIdx < 0 || dragToIdx < 0)
            return idx;
        if (idx === dragFromIdx) return dragToIdx;
        if (dragFromIdx < dragToIdx && idx > dragFromIdx && idx <= dragToIdx)
            return idx - 1;
        if (dragFromIdx > dragToIdx && idx >= dragToIdx && idx < dragFromIdx)
            return idx + 1;
        return idx;
    }

    function beginDrag(section, idx, appId, containerX, grabOffsetX) {
        dragSection = section;
        dragFromIdx = idx;
        dragToIdx = idx;
        dragAppId = appId;
        dragPointerX = containerX;
        dragGrabOffsetX = grabOffsetX;
        dragActive = true;
        Core.playSound("hover", 0);
    }

    function updateDrag(containerX, itemCount) {
        if (!dragActive || itemCount <= 0) return;
        dragPointerX = containerX;
        const itemCenterX = (containerX - dragGrabOffsetX) + slotWidth / 2;
        const rawIdx = Math.floor(itemCenterX / slotStep);
        const clamped = Math.max(0, Math.min(itemCount - 1, rawIdx));
        if (clamped !== dragToIdx) {
            dragToIdx = clamped;
            Core.playSound("hover", 0);
        }
    }

    function finishDrag(cancelled) {
        if (!dragActive) return;
        const section = dragSection;
        const fromIdx = dragFromIdx;
        const toIdx = dragToIdx;
        const appId = dragAppId;

        if (!cancelled && fromIdx >= 0 && toIdx >= 0 && fromIdx !== toIdx) {
            if (section === "pinned" && fromIdx < pinnedModel.count && toIdx < pinnedModel.count) {
                pinnedModel.move(fromIdx, toIdx, 1);
                // dock.pinAppAt removes old index and decrements target when old < target
                const dispatchIdx = toIdx > fromIdx ? toIdx + 1 : toIdx;
                Core.dispatch("dock.pinAppAt", { appId: appId, index: dispatchIdx });
            } else if (section === "unpinned" && fromIdx < unpinnedModel.count && toIdx < unpinnedModel.count) {
                unpinnedModel.move(fromIdx, toIdx, 1);
                const nextOrder = [];
                for (let i = 0; i < unpinnedModel.count; i++) {
                    nextOrder.push(String(unpinnedModel.get(i).appId));
                }
                unpinnedOrderEdited(nextOrder);
            }
            Core.playSound("tileClick", 0);
        }

        dragActive = false;
        dragSection = "";
        dragFromIdx = -1;
        dragToIdx = -1;
        dragAppId = "";
        Qt.callLater(syncDockModels);
    }

    function syncDockModels() {
        const pins = (Core.config && Core.config.pinnedApps) ? Core.config.pinnedApps : [];
        const pinSet = {};
        for (let i = 0; i < pins.length; i++) {
            pinSet[String(pins[i]).toLowerCase()] = true;
        }
        // Incremental pinnedModel (pause mutations while user drags a pinned icon)
        if (!(dragActive && dragSection === "pinned")) {
            for (let i = pinnedModel.count - 1; i >= 0; i--) {
                if (!pinSet[String(pinnedModel.get(i).appId).toLowerCase()]) {
                    pinnedModel.remove(i);
                }
            }
            for (let target = 0; target < pins.length; target++) {
                const id = String(pins[target]);
                let cur = -1;
                for (let j = target; j < pinnedModel.count; j++) {
                    if (String(pinnedModel.get(j).appId).toLowerCase() === id.toLowerCase()) {
                        cur = j;
                        break;
                    }
                }
                if (cur === -1) {
                    pinnedModel.insert(target, { appId: id });
                } else if (cur !== target) {
                    pinnedModel.move(cur, target, 1);
                }
            }
        }

        // Incremental unpinnedModel (preserves stable & user-reordered order across focus changes & monitors)
        if (!(dragActive && dragSection === "unpinned")) {
            const wins = (Core.umbriel && Core.umbriel.windows) ? Core.umbriel.windows : [];
            const present = {};
            const order = [];
            for (let i = 0; i < wins.length; i++) {
                const w = wins[i];
                if (!w.appId || w.scratchpad) continue;
                const lo = String(w.appId).toLowerCase();
                if (!pinSet[lo] && !present[lo]) {
                    present[lo] = w.appId;
                    order.push(w.appId);
                }
            }
            const desired = [];
            const added = {};
            const shared = Array.isArray(sharedUnpinnedOrder) ? sharedUnpinnedOrder : [];
            for (let i = 0; i < shared.length; i++) {
                const lo = String(shared[i]).toLowerCase();
                if (present[lo] && !added[lo]) {
                    desired.push(present[lo]);
                    added[lo] = true;
                }
            }
            for (let i = 0; i < unpinnedModel.count; i++) {
                const lo = String(unpinnedModel.get(i).appId).toLowerCase();
                if (present[lo] && !added[lo]) {
                    desired.push(present[lo]);
                    added[lo] = true;
                }
            }
            for (let i = 0; i < order.length; i++) {
                const lo = String(order[i]).toLowerCase();
                if (!added[lo]) {
                    desired.push(order[i]);
                    added[lo] = true;
                }
            }
            for (let i = unpinnedModel.count - 1; i >= 0; i--) {
                if (!present[String(unpinnedModel.get(i).appId).toLowerCase()]) {
                    unpinnedModel.remove(i);
                }
            }
            for (let target = 0; target < desired.length; target++) {
                const id = String(desired[target]);
                let cur = -1;
                for (let j = target; j < unpinnedModel.count; j++) {
                    if (String(unpinnedModel.get(j).appId).toLowerCase() === id.toLowerCase()) {
                        cur = j;
                        break;
                    }
                }
                if (cur === -1) {
                    unpinnedModel.insert(target, { appId: id });
                } else if (cur !== target) {
                    unpinnedModel.move(cur, target, 1);
                }
            }
        }
    }

    Connections {
        target: Core
        function onConfigChanged() { dock.syncDockModels(); }
        function onUmbrielChanged() {
            dock.syncDockModels();
            const wins = dock.allWindows;
            let changed = false;
            const map = Object.assign({}, dock.lastCycledWindowByApp);
            for (let i = 0; i < wins.length; i++) {
                const w = wins[i];
                if (w && (w.active || w.focused) && w.appId && !w.scratchpad) {
                    const lo = String(w.appId).toLowerCase();
                    if (String(map[lo] || "") !== String(w.id)) {
                        map[lo] = String(w.id);
                        changed = true;
                    }
                }
            }
            if (changed) dock.lastCycledWindowByApp = map;
        }
    }
    Component.onCompleted: {
        syncDockModels();
        Qt.callLater(function() { dock._soundReady = true; });
    }

    function appWindows(appId) {
        const lo = String(appId || "").toLowerCase();
        const out = [];
        for (let i = 0; i < allWindows.length; i++) {
            const w = allWindows[i];
            if (!w.scratchpad && String(w.appId || "").toLowerCase() === lo) {
                out.push(w);
            }
        }
        out.sort((a, b) => {
            const na = Number(a.id);
            const nb = Number(b.id);
            if (!isNaN(na) && !isNaN(nb)) return na - nb;
            return String(a.id).localeCompare(String(b.id));
        });
        return out;
    }

    function isAppFocused(appId) {
        const wins = appWindows(appId);
        for (let i = 0; i < wins.length; i++) {
            if (wins[i].active || wins[i].focused) return true;
        }
        return false;
    }

    function activeDotIdx(appId) {
        const lo = String(appId || "").toLowerCase();
        const wins = appWindows(appId);
        if (wins.length === 0) return -1;
        for (let i = 0; i < wins.length; i++) {
            if (wins[i].active || wins[i].focused) return Math.min(2, i);
        }
        const lastId = lastCycledWindowByApp[lo];
        if (lastId !== undefined) {
            for (let i = 0; i < wins.length; i++) {
                if (String(wins[i].id) === String(lastId)) return Math.min(2, i);
            }
        }
        return 0;
    }

    // Bottom hover strip + stationary reveal footprint
    Item {
        id: dockHoverRoot
        anchors.fill: parent

        Item {
            id: triggerStrip
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: Core.sideBySide ? 10 : 6
            HoverHandler { id: triggerHover }
        }

        Item {
            id: popupZone
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            width: surface.width + 16
            height: 68
            HoverHandler { id: zoneHover }
        }

        readonly property bool pointerInside: triggerHover.hovered || zoneHover.hovered || surfaceHover.hovered
        onPointerInsideChanged: {
            if (pointerInside) {
                hideTimer.stop();
                dock.hovered = true;
            } else {
                hideTimer.restart();
            }
        }

        Timer {
            id: hideTimer
            interval: 320
            onTriggered: {
                if (!parent.pointerInside && !dock.dragActive) dock.hovered = false;
            }
        }

        Rectangle {
            id: surface
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: dock.isPopupMode ? 10 : 0
            width: dock.isPopupMode
                ? Math.min(parent.width - 32, dockRow.implicitWidth + 32)
                : parent.width
            height: 54
            radius: dock.isPopupMode ? 27 : 0
            color: Theme.glassSurface
            border.width: 1
            border.color: Theme.glassBorder

            Behavior on width {
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on radius { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            Behavior on anchors.bottomMargin { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }

            HoverHandler { id: surfaceHover }

            transformOrigin: Item.Bottom
            transform: Translate { id: dockTranslate; y: dock.revealed ? 0 : (dock.isPopupMode ? 74 : 56) }
            state: dock.revealed ? "shown" : "hidden"

            states: [
                State {
                    name: "shown"
                    PropertyChanges { target: surface; scale: 1.0 }
                    PropertyChanges { target: dockTranslate; y: 0 }
                    PropertyChanges { target: iconsTranslate; y: 0 }
                },
                State {
                    name: "hidden"
                    PropertyChanges { target: surface; scale: dock.isPopupMode ? 0.82 : 1.0 }
                    PropertyChanges { target: dockTranslate; y: dock.isPopupMode ? 74 : 56 }
                    PropertyChanges { target: iconsTranslate; y: 12 }
                }
            ]

            transitions: [
                Transition {
                    from: "hidden"; to: "shown"
                    ParallelAnimation {
                        SpringAnimation { target: dockTranslate; property: "y"; spring: 7.8; damping: 0.34; epsilon: 0.05 }
                        SpringAnimation { target: surface; property: "scale"; spring: 7.8; damping: 0.34; epsilon: 0.004 }
                        SpringAnimation { target: iconsTranslate; property: "y"; spring: 9.0; damping: 0.38; epsilon: 0.05 }
                    }
                },
                Transition {
                    from: "shown"; to: "hidden"
                    ParallelAnimation {
                        NumberAnimation { target: dockTranslate; property: "y"; duration: 170; easing.type: Easing.InCubic }
                        NumberAnimation { target: surface; property: "scale"; duration: 160; easing.type: Easing.InCubic }
                        NumberAnimation { target: iconsTranslate; property: "y"; duration: 150; easing.type: Easing.InCubic }
                    }
                }
            ]

            RowLayout {
                id: dockRow
                anchors.centerIn: parent
                spacing: 10
                transform: Translate { id: iconsTranslate; y: 0 }

                // Accent Pill Launcher Button
                Rectangle {
                    Layout.preferredWidth: 46
                    Layout.preferredHeight: 34
                    radius: launcherMouse.pressed ? Theme.radiusMedium : 17
                    color: Theme.primary

                    scale: launcherMouse.pressed ? 0.92 : (launcherMouse.containsMouse ? 1.07 : 1.0)
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on radius { NumberAnimation { duration: Motion.fast } }

                    VectorIcon {
                        anchors.centerIn: parent
                        name: "apps"
                        iconSize: 16
                        color: Theme.fgPrimary
                    }

                    MouseArea {
                        id: launcherMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: if (dock.revealed) Core.playSound("hover", 0)
                        onClicked: {
                            Core.playSound("tileClick", 0);
                            dock.toggleLauncher();
                        }
                    }
                }

                // Divider
                Rectangle {
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: 22
                    color: Theme.alpha(Theme.outlineVariant, 0.7)
                }

                // Pinned apps
                Item {
                    id: pinnedContainer
                    visible: pinnedModel.count > 0
                    Layout.preferredWidth: pinnedModel.count > 0
                        ? (pinnedModel.count * dock.slotWidth + (pinnedModel.count - 1) * dock.slotSpacing)
                        : 0
                    Layout.preferredHeight: dock.slotHeight
                    z: (dock.dragActive && dock.dragSection === "pinned") ? 10 : 1

                    Repeater {
                        model: pinnedModel
                        delegate: Item {
                            id: pinSlot
                            required property int index
                            required property string appId
                            readonly property var wins: dock.appWindows(appId)
                            readonly property int winCount: wins.length
                            readonly property bool focused: dock.isAppFocused(appId)
                            readonly property int activeDot: dock.activeDotIdx(appId)
                            readonly property bool isDragging: dock.dragActive && dock.dragSection === "pinned" && index === dock.dragFromIdx
                            readonly property int visualIdx: dock.visualIndexFor("pinned", index)
                            readonly property real targetX: visualIdx * dock.slotStep
                            readonly property real maxDragX: Math.max(0, (pinnedModel.count - 1) * dock.slotStep)

                            width: dock.slotWidth
                            height: dock.slotHeight
                            x: isDragging
                                ? Math.max(-8, Math.min(maxDragX + 8, dock.dragPointerX - dock.dragGrabOffsetX))
                                : targetX
                            y: isDragging ? -3 : 0
                            z: isDragging ? 20 : 1

                            Behavior on x {
                                enabled: !pinSlot.isDragging
                                SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 }
                            }
                            Behavior on y {
                                SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 }
                            }

                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.top: parent.top
                                anchors.topMargin: 2
                                width: 34
                                height: 34
                                radius: (pinSlot.isDragging || pinM.containsMouse) ? 12 : 17
                                color: pinSlot.focused
                                    ? Theme.primaryContainer
                                    : ((pinSlot.isDragging || pinM.containsMouse) ? Theme.surfaceContainerHigh : Theme.alpha(Theme.surfaceContainerHigh, 0.0))
                                scale: pinSlot.isDragging ? 1.16 : (pinM.pressed ? 0.88 : (pinM.containsMouse ? 1.14 : 1.0))
                                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                Behavior on radius { NumberAnimation { duration: Motion.fast } }
                                Behavior on color { ColorAnimation { duration: Motion.fast } }

                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 24
                                    height: 24
                                    appId: pinSlot.appId
                                    selected: pinSlot.focused
                                    badgeRadius: 7
                                    fontPixelSize: 11
                                }

                                Rectangle {
                                    visible: pinSlot.winCount > 1
                                    anchors.top: parent.top
                                    anchors.right: parent.right
                                    anchors.topMargin: -3
                                    anchors.rightMargin: -4
                                    height: 15
                                    width: Math.max(15, pinBadgeTxt.implicitWidth + 7)
                                    radius: 7.5
                                    color: pinSlot.focused ? Theme.primary : Theme.surfaceContainerHighest
                                    border.width: 1
                                    border.color: Theme.glassBorder

                                    Text {
                                        id: pinBadgeTxt
                                        anchors.centerIn: parent
                                        text: pinSlot.winCount > 9 ? "9+" : String(pinSlot.winCount)
                                        color: pinSlot.focused ? Theme.fgPrimary : Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 9
                                        font.weight: Font.Bold
                                    }
                                }
                            }

                            Row {
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 1
                                spacing: 2

                                Repeater {
                                    model: Math.min(3, pinSlot.winCount)
                                    delegate: Rectangle {
                                        required property int index
                                        readonly property bool isDotActive: index === pinSlot.activeDot
                                        height: 3
                                        width: pinSlot.winCount > 1
                                            ? (isDotActive ? (pinSlot.focused ? 12 : 8) : 4)
                                            : (pinSlot.focused ? 16 : 6)
                                        radius: 2
                                        color: pinSlot.winCount > 1
                                            ? (isDotActive ? (pinSlot.focused ? Theme.primary : Theme.alpha(Theme.primary, 0.72)) : Theme.fgSurfaceVariant)
                                            : (pinSlot.focused ? Theme.primary : Theme.fgSurfaceVariant)
                                        Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                                    }
                                }
                            }

                            MouseArea {
                                id: pinM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: pinSlot.isDragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor
                                acceptedButtons: Qt.LeftButton | Qt.RightButton

                                property bool pressTracking: false
                                property bool draggedThisPress: false
                                property real pressContainerX: 0
                                property real grabOffsetX: 0

                                onEntered: if (dock.revealed && !dock.dragActive) Core.playSound("hover", 0)
                                onPressed: mouse => {
                                    draggedThisPress = false;
                                    if (mouse.button === Qt.LeftButton && pinnedModel.count > 1) {
                                        const p = mapToItem(pinnedContainer, mouse.x, mouse.y);
                                        pressTracking = true;
                                        pressContainerX = p.x;
                                        grabOffsetX = p.x - pinSlot.x;
                                    } else {
                                        pressTracking = false;
                                    }
                                }
                                onPositionChanged: mouse => {
                                    if (!pressTracking) return;
                                    const p = mapToItem(pinnedContainer, mouse.x, mouse.y);
                                    if (!dock.dragActive) {
                                        if (Math.abs(p.x - pressContainerX) >= 6) {
                                            draggedThisPress = true;
                                            dock.beginDrag("pinned", pinSlot.index, pinSlot.appId, p.x, grabOffsetX);
                                        }
                                    } else {
                                        dock.updateDrag(p.x, pinnedModel.count);
                                    }
                                }
                                onReleased: {
                                    pressTracking = false;
                                    if (dock.dragActive) {
                                        dock.finishDrag(false);
                                    }
                                }
                                onCanceled: {
                                    pressTracking = false;
                                    draggedThisPress = false;
                                    if (dock.dragActive) {
                                        dock.finishDrag(true);
                                    }
                                }
                                onClicked: mouse => {
                                    if (draggedThisPress) {
                                        draggedThisPress = false;
                                        return;
                                    }
                                    Core.playSound("tileClick", 0);
                                    if (mouse.button === Qt.RightButton) {
                                        const pt = pinSlot.mapToItem(null, pinSlot.width / 2, 0);
                                        dock.requestAppMenu(pinSlot.appId, true, pinSlot.wins, pt.x);
                                    } else {
                                        Core.dispatch("dock.activateApp", { appId: pinSlot.appId });
                                    }
                                }
                            }
                        }
                    }
                }

                // Divider before unpinned running apps
                Rectangle {
                    visible: unpinnedModel.count > 0
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: 22
                    color: Theme.alpha(Theme.outlineVariant, 0.7)
                }

                // Unpinned running apps
                Item {
                    id: unpinnedContainer
                    visible: unpinnedModel.count > 0
                    Layout.preferredWidth: unpinnedModel.count > 0
                        ? (unpinnedModel.count * dock.slotWidth + (unpinnedModel.count - 1) * dock.slotSpacing)
                        : 0
                    Layout.preferredHeight: dock.slotHeight
                    z: (dock.dragActive && dock.dragSection === "unpinned") ? 10 : 1

                    Repeater {
                        model: unpinnedModel
                        delegate: Item {
                            id: runSlot
                            required property int index
                            required property string appId
                            readonly property var wins: dock.appWindows(appId)
                            readonly property int winCount: wins.length
                            readonly property bool focused: dock.isAppFocused(appId)
                            readonly property int activeDot: dock.activeDotIdx(appId)
                            readonly property bool isDragging: dock.dragActive && dock.dragSection === "unpinned" && index === dock.dragFromIdx
                            readonly property int visualIdx: dock.visualIndexFor("unpinned", index)
                            readonly property real targetX: visualIdx * dock.slotStep
                            readonly property real maxDragX: Math.max(0, (unpinnedModel.count - 1) * dock.slotStep)

                            width: dock.slotWidth
                            height: dock.slotHeight
                            x: isDragging
                                ? Math.max(-8, Math.min(maxDragX + 8, dock.dragPointerX - dock.dragGrabOffsetX))
                                : targetX
                            y: isDragging ? -3 : 0
                            z: isDragging ? 20 : 1

                            Behavior on x {
                                enabled: !runSlot.isDragging
                                SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 }
                            }
                            Behavior on y {
                                SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 }
                            }

                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.top: parent.top
                                anchors.topMargin: 2
                                width: 34
                                height: 34
                                radius: (runSlot.isDragging || runM.containsMouse) ? 12 : 17
                                color: runSlot.focused
                                    ? Theme.primaryContainer
                                    : ((runSlot.isDragging || runM.containsMouse) ? Theme.surfaceContainerHigh : Theme.alpha(Theme.surfaceContainerHigh, 0.0))
                                scale: runSlot.isDragging ? 1.16 : (runM.pressed ? 0.88 : (runM.containsMouse ? 1.14 : 1.0))
                                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                Behavior on radius { NumberAnimation { duration: Motion.fast } }
                                Behavior on color { ColorAnimation { duration: Motion.fast } }

                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 24
                                    height: 24
                                    appId: runSlot.appId
                                    selected: runSlot.focused
                                    badgeRadius: 7
                                    fontPixelSize: 11
                                }

                                Rectangle {
                                    visible: runSlot.winCount > 1
                                    anchors.top: parent.top
                                    anchors.right: parent.right
                                    anchors.topMargin: -3
                                    anchors.rightMargin: -4
                                    height: 15
                                    width: Math.max(15, runBadgeTxt.implicitWidth + 7)
                                    radius: 7.5
                                    color: runSlot.focused ? Theme.primary : Theme.surfaceContainerHighest
                                    border.width: 1
                                    border.color: Theme.glassBorder

                                    Text {
                                        id: runBadgeTxt
                                        anchors.centerIn: parent
                                        text: runSlot.winCount > 9 ? "9+" : String(runSlot.winCount)
                                        color: runSlot.focused ? Theme.fgPrimary : Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 9
                                        font.weight: Font.Bold
                                    }
                                }
                            }

                            Row {
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 1
                                spacing: 2

                                Repeater {
                                    model: Math.min(3, runSlot.winCount)
                                    delegate: Rectangle {
                                        required property int index
                                        readonly property bool isDotActive: index === runSlot.activeDot
                                        height: 3
                                        width: runSlot.winCount > 1
                                            ? (isDotActive ? (runSlot.focused ? 12 : 8) : 4)
                                            : (runSlot.focused ? 16 : 6)
                                        radius: 2
                                        color: runSlot.winCount > 1
                                            ? (isDotActive ? (runSlot.focused ? Theme.primary : Theme.alpha(Theme.primary, 0.72)) : Theme.fgSurfaceVariant)
                                            : (runSlot.focused ? Theme.primary : Theme.fgSurfaceVariant)
                                        Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                                    }
                                }
                            }

                            MouseArea {
                                id: runM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: runSlot.isDragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor
                                acceptedButtons: Qt.LeftButton | Qt.RightButton

                                property bool pressTracking: false
                                property bool draggedThisPress: false
                                property real pressContainerX: 0
                                property real grabOffsetX: 0

                                onEntered: if (dock.revealed && !dock.dragActive) Core.playSound("hover", 0)
                                onPressed: mouse => {
                                    draggedThisPress = false;
                                    if (mouse.button === Qt.LeftButton && unpinnedModel.count > 1) {
                                        const p = mapToItem(unpinnedContainer, mouse.x, mouse.y);
                                        pressTracking = true;
                                        pressContainerX = p.x;
                                        grabOffsetX = p.x - runSlot.x;
                                    } else {
                                        pressTracking = false;
                                    }
                                }
                                onPositionChanged: mouse => {
                                    if (!pressTracking) return;
                                    const p = mapToItem(unpinnedContainer, mouse.x, mouse.y);
                                    if (!dock.dragActive) {
                                        if (Math.abs(p.x - pressContainerX) >= 6) {
                                            draggedThisPress = true;
                                            dock.beginDrag("unpinned", runSlot.index, runSlot.appId, p.x, grabOffsetX);
                                        }
                                    } else {
                                        dock.updateDrag(p.x, unpinnedModel.count);
                                    }
                                }
                                onReleased: {
                                    pressTracking = false;
                                    if (dock.dragActive) {
                                        dock.finishDrag(false);
                                    }
                                }
                                onCanceled: {
                                    pressTracking = false;
                                    draggedThisPress = false;
                                    if (dock.dragActive) {
                                        dock.finishDrag(true);
                                    }
                                }
                                onClicked: mouse => {
                                    if (draggedThisPress) {
                                        draggedThisPress = false;
                                        return;
                                    }
                                    Core.playSound("tileClick", 0);
                                    if (mouse.button === Qt.RightButton) {
                                        const pt = runSlot.mapToItem(null, runSlot.width / 2, 0);
                                        dock.requestAppMenu(runSlot.appId, false, runSlot.wins, pt.x);
                                    } else {
                                        Core.dispatch("dock.activateApp", { appId: runSlot.appId });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
