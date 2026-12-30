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
    signal tooltipRequested(string text, real anchorX, int dockHeight, string screenName)
    signal tooltipHidden(bool immediate)

    readonly property string dockMode: (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup"
    readonly property string dockTooltips: (Core.config && Core.config.dockTooltips) ? String(Core.config.dockTooltips) : "name"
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

    function isOnMonitorViewport(w, outX, outY, outW, outH) {
        if (outW <= 0 || outH <= 0) return true;
        const ww = Number(w.w || 0);
        const wh = Number(w.h || 0);
        // Backends like wlroots foreign-toplevel don't report geometry (w=0, h=0): treat as on-viewport.
        if (ww <= 0 || wh <= 0) return true;
        const wx = Number(w.x || 0);
        const wy = Number(w.y || 0);
        return wx < outX + outW && wx + ww > outX && wy < outY + outH && wy + wh > outY;
    }

    function isWindowExcluded(w) {
        const patterns = suppressApps;
        if (!patterns || patterns.length === 0) return false;
        const appLo = String(w.appId || "").trim().toLowerCase();
        if (!appLo) return false;
        for (let i = 0; i < patterns.length; i++) {
            const pat = String(patterns[i] || "").trim().toLowerCase();
            if (!pat) continue;
            if (appLo === pat) {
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
            if (!w || !w.visible || w.minimized || w.scratchpad || w.tab_hidden === true) continue;
            if (!matchesOutput(w)) continue;
            if (!isOnMonitorViewport(w, outX, outY, outW, outH)) continue;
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

    readonly property bool isSuppressed: {
        if (gameMode || isFullscreen) return true;
        const wins = allWindows;
        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            if (!w || !w.visible || w.minimized || w.scratchpad || w.tab_hidden === true) continue;
            if (!matchesOutput(w)) continue;
            if (!(w.active && w.focused)) continue;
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
            if (dragActive) {
                finishDrag(true);
            }
            hovered = false;
            tooltipHidden(true);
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
        if (!revealed) {
            tooltipHidden(true);
        }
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

    // Shared dock icon slot component for both pinned and unpinned sections
    component DockSlot: Item {
        id: slot
        required property int index
        required property string appId
        required property string section
        required property bool pinned
        required property Item sectionContainer
        required property int sectionCount

        readonly property var wins: dock.appWindows(appId)
        readonly property int winCount: wins.length
        readonly property bool focused: dock.isAppFocused(appId)
        readonly property int activeDot: dock.activeDotIdx(appId)
        readonly property bool isDragging: dock.dragActive && dock.dragSection === section && index === dock.dragFromIdx
        readonly property int visualIdx: dock.visualIndexFor(section, index)
        readonly property real targetX: visualIdx * dock.slotStep
        readonly property real maxDragX: Math.max(0, (sectionCount - 1) * dock.slotStep)

        width: dock.slotWidth
        height: dock.slotHeight
        x: isDragging
            ? Math.max(-8, Math.min(maxDragX + 8, dock.dragPointerX - dock.dragGrabOffsetX))
            : targetX
        y: isDragging ? -3 : 0
        z: isDragging ? 20 : 1

        Behavior on x {
            enabled: !slot.isDragging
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
            radius: (slot.isDragging || slotMouse.containsMouse) ? 12 : 17
            color: slot.focused
                ? Theme.primaryContainer
                : ((slot.isDragging || slotMouse.containsMouse) ? Theme.surfaceContainerHigh : Theme.alpha(Theme.surfaceContainerHigh, 0.0))
            scale: slot.isDragging ? 1.16 : (slotMouse.pressed ? 0.88 : (slotMouse.containsMouse ? 1.14 : 1.0))
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Behavior on radius { NumberAnimation { duration: Motion.fast } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            AppIcon {
                anchors.centerIn: parent
                width: 24
                height: 24
                appId: slot.appId
                selected: slot.focused
                badgeRadius: 7
                fontPixelSize: 11
            }

            Rectangle {
                visible: slot.winCount > 1
                anchors.top: parent.top
                anchors.right: parent.right
                anchors.topMargin: -3
                anchors.rightMargin: -4
                height: 15
                width: Math.max(15, badgeTxt.implicitWidth + 7)
                radius: 7.5
                color: slot.focused ? Theme.primary : Theme.surfaceContainerHighest
                border.width: 1
                border.color: Theme.glassBorder

                Text {
                    id: badgeTxt
                    anchors.centerIn: parent
                    text: slot.winCount > 9 ? "9+" : String(slot.winCount)
                    color: slot.focused ? Theme.fgPrimary : Theme.fgSurface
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
                model: Math.min(3, slot.winCount)
                delegate: Rectangle {
                    required property int index
                    readonly property bool isDotActive: index === slot.activeDot
                    height: 3
                    width: slot.winCount > 1
                        ? (isDotActive ? (slot.focused ? 12 : 8) : 4)
                        : (slot.focused ? 16 : 6)
                    radius: 2
                    color: slot.winCount > 1
                        ? (isDotActive ? (slot.focused ? Theme.primary : Theme.alpha(Theme.primary, 0.72)) : Theme.fgSurfaceVariant)
                        : (slot.focused ? Theme.primary : Theme.fgSurfaceVariant)
                    Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }
        }

        MouseArea {
            id: slotMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: slot.isDragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor
            acceptedButtons: Qt.LeftButton | Qt.RightButton

            property bool pressTracking: false
            property bool draggedThisPress: false
            property real pressContainerX: 0
            property real grabOffsetX: 0

            onEntered: {
                if (dock.revealed && !dock.dragActive) {
                    Core.playSound("hover", 0);
                    if (dock.dockTooltips !== "none") {
                        const txt = dock.tooltipTextForSlot(slot.appId, slot.wins);
                        if (txt.length > 0) {
                            const pt = slot.mapToItem(null, slot.width / 2, 0);
                            dock.tooltipRequested(txt, pt.x, dock.isPopupMode ? 68 : 54, dock.myScreenName);
                        }
                    }
                }
            }
            onExited: dock.tooltipHidden(false)
            onPressed: mouse => {
                dock.tooltipHidden(true);
                draggedThisPress = false;
                if (mouse.button === Qt.LeftButton && slot.sectionCount > 1) {
                    const p = mapToItem(slot.sectionContainer, mouse.x, mouse.y);
                    pressTracking = true;
                    pressContainerX = p.x;
                    grabOffsetX = p.x - slot.x;
                } else {
                    pressTracking = false;
                }
            }
            onPositionChanged: mouse => {
                if (!pressTracking) return;
                const p = mapToItem(slot.sectionContainer, mouse.x, mouse.y);
                if (!dock.dragActive) {
                    if (Math.abs(p.x - pressContainerX) >= 6) {
                        draggedThisPress = true;
                        dock.beginDrag(slot.section, slot.index, slot.appId, p.x, grabOffsetX);
                    }
                } else {
                    dock.updateDrag(p.x, slot.sectionCount);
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
                    const pt = slot.mapToItem(null, slot.width / 2, 0);
                    dock.requestAppMenu(slot.appId, slot.pinned, slot.wins, pt.x);
                } else {
                    Core.dispatch("dock.activateApp", { appId: slot.appId });
                }
            }
        }
    }

    readonly property var allWindows: (Core.umbriel && Core.umbriel.windows) ? Core.umbriel.windows : []
    property var lastCycledWindowByApp: ({})

    function appDisplayName(appId) {
        const lo = String(appId || "").trim().toLowerCase();
        if (!lo) return "";
        const apps = Core.apps || [];
        for (let i = 0; i < apps.length; i++) {
            const a = apps[i];
            if (!a) continue;
            const aid = String(a.id || a.appId || "").trim().toLowerCase();
            if (aid === lo && a.name) return String(a.name);
        }
        return String(appId);
    }

    function tooltipTextForSlot(appId, wins) {
        if (dockTooltips === "none") return "";
        const name = appDisplayName(appId);
        if (dockTooltips === "window" && wins && wins.length > 0) {
            if (wins.length === 1) {
                const t = String(wins[0].title || "").trim();
                return t.length > 0 ? t : name;
            }
            const lines = [name];
            const cap = Math.min(4, wins.length);
            for (let i = 0; i < cap; i++) {
                const t = String(wins[i].title || "").trim();
                lines.push("• " + (t.length > 0 ? t : name));
            }
            if (wins.length > cap) {
                lines.push("+" + (wins.length - cap) + " more");
            }
            return lines.join("\n");
        }
        return name;
    }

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
        tooltipHidden(true);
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

        // Reset drag state BEFORE mutating the ListModel so delegates don't snap/jump.
        dragActive = false;
        dragSection = "";
        dragFromIdx = -1;
        dragToIdx = -1;
        dragAppId = "";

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
                        SpringAnimation { target: dockTranslate; property: "y"; spring: Motion.springsEnabled ? 7.8 : 0; damping: 0.34; epsilon: 0.05 }
                        SpringAnimation { target: surface; property: "scale"; spring: Motion.springsEnabled ? 7.8 : 0; damping: 0.34; epsilon: 0.004 }
                        SpringAnimation { target: iconsTranslate; property: "y"; spring: Motion.springsEnabled ? 9.0 : 0; damping: 0.38; epsilon: 0.05 }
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
                        onEntered: {
                            if (dock.revealed) {
                                Core.playSound("hover", 0);
                                if (dock.dockTooltips !== "none") {
                                    const pt = parent.mapToItem(null, parent.width / 2, 0);
                                    dock.tooltipRequested("Launcher", pt.x, dock.isPopupMode ? 68 : 54, dock.myScreenName);
                                }
                            }
                        }
                        onExited: dock.tooltipHidden(false)
                        onClicked: {
                            dock.tooltipHidden(true);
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
                        delegate: DockSlot {
                            section: "pinned"
                            pinned: true
                            sectionContainer: pinnedContainer
                            sectionCount: pinnedModel.count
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
                        delegate: DockSlot {
                            section: "unpinned"
                            pinned: false
                            sectionContainer: unpinnedContainer
                            sectionCount: unpinnedModel.count
                        }
                    }
                }
            }
        }
    }
}
