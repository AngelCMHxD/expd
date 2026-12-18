import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "../theme"
import "../services"
import "dock"

PanelWindow {
    id: dock

    required property var modelData
    screen: modelData

    readonly property string outputName: modelData ? modelData.name : ""
    readonly property bool isFullscreen: Umbriel.hasFullscreenOnOutput(outputName)
    readonly property bool isPopupMode: ShellState.dockMode === "popup"
    readonly property bool isOff: ShellState.dockMode === "off"
    property bool hovered: false
    readonly property bool bottomOverlayHere: (ShellState.activeOverlay === "launcher" || ShellState.activeOverlay === "wallpapers" || ShellState.activeOverlay === "session") && Umbriel.isOverlayOutput(modelData)
    readonly property bool dragRevealing: DragState.active && (DragState.kind === "launcher-app" || DragState.kind === "dock-pinned" || DragState.kind === "dock-running" || DragState.kind === "desktop-items")
    readonly property bool revealed: ShellState.ready && !isOff && (!isPopupMode || (hovered && !isFullscreen) || bottomOverlayHere || dragRevealing || (ShellState.appMenuOpen && ShellState.appMenuFromBottom)) && (!isFullscreen || bottomOverlayHere)

    // Drag-and-drop state for pinning, reordering, and opening files on dock apps
    property bool dropPinActive: false
    property int dropInsertIdx: -1
    property real dropIndicatorX: 0
    property string dropTargetAppId: ""
    property real dropTargetAnchorX: 0

    // Animated morphing tooltip state for "Open with <App>"
    property bool dropTipOpen: false
    property bool dropTipWindowVisible: false
    property bool dropTipSlideEnabled: false
    property string dropTipAppName: ""
    property real dropTipAnchorX: 0

    function showDropTipFor(appId, anchorX) {
        if (!appId) {
            scheduleDropTipClose();
            return;
        }
        dropTipCloseTimer.stop();
        dropTipHideTimer.stop();
        dropTipAppName = appDisplayName(appId);
        dropTipAnchorX = anchorX;
        if (!dropTipWindowVisible) {
            dropTipSlideEnabled = false;
            dropTipWindowVisible = true;
            dropTipSlideEnableTimer.restart();
        }
        dropTipOpen = true;
    }

    function scheduleDropTipClose() {
        if (dropTipOpen) {
            dropTipCloseTimer.restart();
        }
    }

    function closeDropTipNow() {
        dropTipCloseTimer.stop();
        dropTipSlideEnableTimer.stop();
        dropTipOpen = false;
        if (dropTipWindowVisible) {
            dropTipHideTimer.restart();
        }
    }

    Timer {
        id: dropTipCloseTimer
        interval: 180
        onTriggered: {
            if (dock.dropTargetAppId.length === 0) {
                dock.dropTipOpen = false;
                dropTipHideTimer.restart();
            }
        }
    }

    Timer {
        id: dropTipSlideEnableTimer
        interval: 30
        onTriggered: dock.dropTipSlideEnabled = true
    }

    Timer {
        id: dropTipHideTimer
        interval: 170
        onTriggered: {
            if (!dock.dropTipOpen) {
                dock.dropTipWindowVisible = false;
                dock.dropTipSlideEnabled = false;
                dock.dropTipAppName = "";
            }
        }
    }

    Item {
        id: dockDragProxy
        width: 44
        height: 44
        opacity: 0
        Drag.dragType: Drag.None
        Drag.supportedActions: Qt.CopyAction | Qt.MoveAction | Qt.LinkAction
        Drag.hotSpot: Qt.point(22, 22)
    }

    Item {
        width: 0
        height: 0
        clip: true

        Rectangle {
            id: dockDragBadge
            width: 44
            height: 44
            radius: 13
            color: Theme.glassSurfaceHigh
            border.width: 1.5
            border.color: Theme.primary
            property string iconSource: ""
            property string appName: ""

            AppIcon {
                anchors.centerIn: parent
                width: 28
                height: 28
                source: dockDragBadge.iconSource
                fallbackName: dockDragBadge.appName
                badgeRadius: 8
                fontPixelSize: 13
            }
        }
    }

    function beginDockAppDrag(dragKind, appId) {
        if (!appId || DragState.active) return;
        closePreviewNow();
        const iconSrc = Umbriel.iconForAppId(appId, false);
        dockDragBadge.iconSource = iconSrc;
        dockDragBadge.appName = appDisplayName(appId);

        function launchNativeDrag(imgUrl) {
            if (DragState.active) return;
            dockDragProxy.Drag.mimeData = {
                "application/x-expressive-app": String(appId),
                "text/plain": String(appId)
            };
            dockDragProxy.Drag.imageSource = imgUrl || "";
            DragState.startAppDrag(dragKind, appId, appDisplayName(appId), iconSrc);
            dockDragProxy.Drag.active = true;
            dockDragProxy.Drag.startDrag(Qt.CopyAction | Qt.MoveAction | Qt.LinkAction);
            dockDragProxy.Drag.active = false;
            DragState.endDrag();
        }

        if (!dockDragBadge.grabToImage(result => {
            launchNativeDrag(result ? result.url : "");
        }, Qt.size(44, 44))) {
            launchNativeDrag("");
        }
    }

    function computePinnedInsertSlot(surfaceX) {
        const count = pinnedRepeater.count;
        if (count === 0) {
            const pt = dockDivider.mapToItem(surface, dockDivider.width + 6, 0);
            return { idx: 0, x: pt.x };
        }
        for (let i = 0; i < count; i++) {
            const it = pinnedRepeater.itemAt(i);
            if (!it) continue;
            const leftPt = it.mapToItem(surface, 0, 0);
            const centerX = leftPt.x + it.width / 2;
            if (surfaceX < centerX) {
                return { idx: i, x: leftPt.x - 5 };
            }
        }
        const last = pinnedRepeater.itemAt(count - 1);
        const rightPt = last ? last.mapToItem(surface, last.width + 5, 0) : Qt.point(surfaceX, 0);
        return { idx: count, x: rightPt.x };
    }

    function hitTestDockApp(surfaceX) {
        for (let i = 0; i < pinnedRepeater.count; i++) {
            const it = pinnedRepeater.itemAt(i);
            if (!it) continue;
            const pt = it.mapToItem(surface, 0, 0);
            if (surfaceX >= pt.x - 4 && surfaceX <= pt.x + it.width + 4) {
                const winPt = it.mapToItem(null, it.width / 2, 0);
                return { appId: it.modelData, anchorX: winPt.x };
            }
        }
        for (let i = 0; i < unpinnedRepeater.count; i++) {
            const it = unpinnedRepeater.itemAt(i);
            if (!it) continue;
            const pt = it.mapToItem(surface, 0, 0);
            if (surfaceX >= pt.x - 4 && surfaceX <= pt.x + it.width + 4) {
                const winPt = it.mapToItem(null, it.width / 2, 0);
                return { appId: it.modelData, anchorX: winPt.x };
            }
        }
        return { appId: "", anchorX: 0 };
    }

    function resolveAppIdFromDrop(drop) {
        if (DragState.active && (DragState.kind === "launcher-app" || DragState.kind === "dock-pinned" || DragState.kind === "dock-running")) {
            return DragState.appId;
        }
        if (drop && typeof drop.getDataAsString === "function") {
            const custom = (drop.getDataAsString("application/x-expressive-app") || "").trim();
            if (custom) return custom;
        }
        const paths = DragState.extractDropPaths(drop);
        if (paths.length === 1 && paths[0].toLowerCase().endsWith(".desktop")) {
            const base = paths[0].split("/").pop();
            return base ? base.replace(/\.desktop$/i, "") : "";
        }
        return "";
    }

    function clearDropVisuals(immediateTip) {
        dropPinActive = false;
        dropInsertIdx = -1;
        dropTargetAppId = "";
        if (immediateTip) closeDropTipNow();
        else scheduleDropTipClose();
    }

    // Keep window alive during close animation so switching to "off" animates smoothly
    property bool windowVisible: !isOff
    visible: ShellState.ready && windowVisible

    onIsOffChanged: {
        if (!isOff) {
            windowVisible = true;
        }
    }

    anchors {
        bottom: true
        left: true
        right: true
    }

    // Constant Wayland surface height: 54px in Fixed mode, 74px in Pop-up mode
    // (gives generous room for the floating M3E pill + spring overshoot without clipping)
    implicitHeight: isPopupMode ? 74 : 54
    exclusiveZone: (ShellState.ready && ShellState.dockMode === "always") ? 54 : 0
    color: "transparent"

    // Only use an input region mask in Pop-up mode; Fixed mode needs no mask so clicks never break.
    // Use stationary `popupZone` (full resting footprint) while revealed so fast upward flicks
    // during the spring pop-in stay inside the hover zone instead of triggering auto-hide.
    Region {
        id: popupMask
        item: dock.revealed ? popupZone : (dock.isFullscreen ? emptyZone : triggerStrip)
    }
    mask: (dock.isPopupMode || dock.isFullscreen) ? popupMask : null

    Item {
        id: emptyZone
        width: 0
        height: 0
    }

    WlrLayershell.namespace: "expressive-dock"
    WlrLayershell.layer: WlrLayer.Overlay

    // Stable list of unpinned running app_ids (preserves order across focus changes)
    property var unpinnedAppIds: []

    function syncUnpinnedApps() {
        const pinned = new Set(ShellState.pinnedApps);
        const present = new Set();
        for (const w of Umbriel.windows) {
            if (!w.app_id || w.scratchpad || pinned.has(w.app_id)) continue;
            present.add(w.app_id);
        }
        const next = unpinnedAppIds.filter(id => present.has(id));
        const existing = new Set(next);
        for (const id of present) {
            if (!existing.has(id)) {
                next.push(id);
                existing.add(id);
            }
        }
        if (next.length !== unpinnedAppIds.length || next.some((id, i) => id !== unpinnedAppIds[i])) {
            unpinnedAppIds = next;
        }
    }

    Connections {
        target: Umbriel
        function onWindowsChanged() {
            dock.syncUnpinnedApps();
            let changed = false;
            const map = Object.assign({}, dock.lastCycledWindowByApp);
            for (const w of Umbriel.windows) {
                if (w.active && w.app_id && !w.scratchpad && map[w.app_id] !== w.id) {
                    map[w.app_id] = w.id;
                    changed = true;
                }
            }
            if (changed) dock.lastCycledWindowByApp = map;
        }
    }

    Component.onCompleted: syncUnpinnedApps()

    function isAppRunning(appId) {
        return Umbriel.windows.some(w => w.app_id === appId && !w.scratchpad);
    }

    function isAppFocused(appId) {
        return Umbriel.windows.some(w => w.app_id === appId && !w.scratchpad && w.active);
    }

    function appWindows(appId) {
        if (!appId) return [];
        return Umbriel.windows
            .filter(w => w.app_id === appId && !w.scratchpad)
            .sort((a, b) => {
                const na = Number(a.id);
                const nb = Number(b.id);
                if (!isNaN(na) && !isNaN(nb)) return na - nb;
                return String(a.id).localeCompare(String(b.id));
            });
    }

    function appWindowCount(appId) {
        return appWindows(appId).length;
    }

    function firstWindowId(appId) {
        const w = Umbriel.windows.find(win => win.app_id === appId && !win.scratchpad);
        return w ? w.id : "";
    }

    property var lastCycledWindowByApp: ({})

    function activeWindowDotIndex(appId) {
        const wins = appWindows(appId);
        if (wins.length === 0) return -1;
        let idx = wins.findIndex(w => w.active);
        if (idx < 0 && lastCycledWindowByApp[appId] !== undefined) {
            idx = wins.findIndex(w => String(w.id) === String(lastCycledWindowByApp[appId]));
        }
        if (idx < 0) return 0;
        return Math.min(2, idx);
    }

    function cycleAppWindow(appId) {
        const wins = appWindows(appId);
        if (wins.length === 0) return false;
        let curIdx = wins.findIndex(w => w.active);
        if (curIdx < 0 && lastCycledWindowByApp[appId] !== undefined) {
            curIdx = wins.findIndex(w => String(w.id) === String(lastCycledWindowByApp[appId]));
        }
        const nextIdx = curIdx >= 0 ? (curIdx + 1) % wins.length : 0;
        const targetId = wins[nextIdx].id;
        const map = Object.assign({}, lastCycledWindowByApp);
        map[appId] = targetId;
        lastCycledWindowByApp = map;
        Umbriel.focusWindow(targetId);
        return true;
    }

    // Windows-style hover preview state
    property string previewAppId: ""
    property real previewAnchorX: 0
    property bool previewOpen: false
    property bool previewWindowVisible: false
    property bool previewSlideEnabled: false
    property bool previewIconHovered: false
    property bool previewPopupHovered: false
    property string pendingPreviewAppId: ""
    property real pendingPreviewX: 0

    readonly property var previewWindows: previewWindowVisible ? appWindows(previewAppId) : []

    onPreviewOpenChanged: {
        if (previewOpen && ShellState.dockTooltipMode === "window") {
            previewHideTimer.stop();
            if (!previewWindowVisible) {
                previewSlideEnabled = false;
                previewWindowVisible = true;
                previewSlideEnableTimer.restart();
            }
        } else {
            previewSlideEnableTimer.stop();
            previewHideTimer.restart();
        }
    }

    onRevealedChanged: {
        if (!revealed) {
            closePreviewNow();
        }
    }

    onPreviewWindowsChanged: {
        if (previewOpen && previewWindows.length === 0) {
            closePreviewNow();
        }
    }

    property string tooltipAppName: ""
    property real tooltipAnchorX: 0
    property bool tooltipVisible: false

    function appDisplayName(appId) {
        if (!appId) return "";
        const entry = DesktopEntries.heuristicLookup(appId) || DesktopEntries.heuristicLookup(String(appId).toLowerCase());
        if (entry && entry.name) return entry.name;
        const wins = appWindows(appId);
        if (wins.length > 0 && wins[0].title) return wins[0].title;
        return String(appId);
    }

    function schedulePreview(appId, item) {
        const pt = item.mapToItem(null, item.width / 2, 0);
        if (ShellState.dockTooltipMode === "name") {
            tooltipAppName = appDisplayName(appId);
            tooltipAnchorX = pt.x;
            tooltipVisible = true;
        } else {
            tooltipVisible = false;
        }
        if (ShellState.dockTooltipMode !== "window" || !isAppRunning(appId)) {
            previewIconHovered = false;
            if (previewOpen) previewCloseTimer.restart();
            return;
        }
        previewIconHovered = true;
        previewCloseTimer.stop();
        if (previewOpen) {
            // Already open: glide smoothly to the new app like Windows taskbar
            previewAppId = appId;
            previewAnchorX = pt.x;
        } else {
            pendingPreviewAppId = appId;
            pendingPreviewX = pt.x;
            previewOpenTimer.restart();
        }
    }

    function togglePreviewFor(appId, item) {
        if (ShellState.dockTooltipMode !== "window") return;
        if (previewOpen && previewAppId === appId) {
            closePreviewNow();
            return;
        }
        const pt = item.mapToItem(null, item.width / 2, 0);
        previewOpenTimer.stop();
        previewCloseTimer.stop();
        previewAppId = appId;
        previewAnchorX = pt.x;
        previewOpen = true;
    }

    function leavePreviewIcon() {
        tooltipVisible = false;
        previewIconHovered = false;
        previewOpenTimer.stop();
        if (previewOpen && !previewPopupHovered) {
            previewCloseTimer.restart();
        }
    }

    function closePreviewNow() {
        tooltipVisible = false;
        previewOpenTimer.stop();
        previewCloseTimer.stop();
        previewSlideEnableTimer.stop();
        previewHideTimer.stop();
        previewOpen = false;
        previewWindowVisible = false;
        previewSlideEnabled = false;
        previewIconHovered = false;
        previewPopupHovered = false;
        previewAppId = "";
        pendingPreviewAppId = "";
    }

    Timer {
        id: previewOpenTimer
        interval: 200
        onTriggered: {
            if (ShellState.dockTooltipMode === "window" && dock.previewIconHovered && dock.isAppRunning(dock.pendingPreviewAppId)) {
                dock.previewAppId = dock.pendingPreviewAppId;
                dock.previewAnchorX = dock.pendingPreviewX;
                dock.previewOpen = true;
            }
        }
    }

    Timer {
        id: previewCloseTimer
        interval: 220
        onTriggered: {
            if (!dock.previewIconHovered && !dock.previewPopupHovered) {
                dock.previewOpen = false;
            }
        }
    }

    Timer {
        id: previewSlideEnableTimer
        interval: 30
        onTriggered: dock.previewSlideEnabled = true
    }

    Timer {
        id: previewHideTimer
        interval: 180
        onTriggered: {
            if (!dock.previewOpen) {
                dock.previewWindowVisible = false;
                dock.previewSlideEnabled = false;
                dock.previewAppId = "";
            }
        }
    }

    // Thin bottom-edge hover zone when hidden in pop-up mode
    Item {
        id: triggerStrip
        visible: !dock.isFullscreen
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 6

        HoverHandler {
            id: triggerHover
            enabled: !dock.isFullscreen
        }
    }

    // Stationary full resting footprint of the popped-up pill (prevents closing on fast upward flicks)
    Item {
        id: popupZone
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        width: surface.width + 16
        height: 68

        HoverHandler { id: zoneHover }
    }

    readonly property bool pointerInside: triggerHover.hovered || zoneHover.hovered || surfaceHover.hovered || previewPopupHovered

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
            if (!dock.pointerInside) dock.hovered = false;
        }
    }

    // Expressive-style tonal M3 bottom taskbar surface:
    // Full-width bar in Fixed mode; floating M3E rounded pill with spring pop-up in Pop-up mode!
    Rectangle {
        id: surface
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: dock.isPopupMode ? 10 : 0
        width: dock.isPopupMode ? Math.min(parent.width - 32, dockRow.implicitWidth + 32) : parent.width
        height: 54
        radius: dock.isPopupMode ? 27 : 0

        color: Theme.glassSurface
        border.width: dock.dropPinActive ? 1.5 : 1
        border.color: dock.dropPinActive ? Theme.primary : Theme.glassBorder
        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

        Behavior on width {
            enabled: dock.windowVisible
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping }
        }
        Behavior on radius { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        Behavior on anchors.bottomMargin { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }

        HoverHandler { id: surfaceHover }

        // Native Wayland DropArea: pin apps from Launcher/Desktop, reorder pinned apps, or open dropped files
        DropArea {
            id: dockDropArea
            anchors.fill: parent
            z: 50

            function updateHover(drag) {
                const appId = dock.resolveAppIdFromDrop(drag);
                if (appId) {
                    const slot = dock.computePinnedInsertSlot(drag.x);
                    dock.dropPinActive = true;
                    dock.dropInsertIdx = slot.idx;
                    dock.dropIndicatorX = slot.x;
                    dock.dropTargetAppId = "";
                    drag.accepted = true;
                    return;
                }
                const paths = DragState.extractDropPaths(drag);
                if (paths.length > 0 || drag.hasUrls) {
                    dock.dropPinActive = false;
                    dock.dropInsertIdx = -1;
                    const hit = dock.hitTestDockApp(drag.x);
                    dock.dropTargetAppId = hit.appId;
                    dock.dropTargetAnchorX = hit.anchorX;
                    if (hit.appId) {
                        dock.showDropTipFor(hit.appId, hit.anchorX);
                    } else {
                        dock.scheduleDropTipClose();
                    }
                    drag.accepted = dock.dropTargetAppId.length > 0;
                    return;
                }
                dock.clearDropVisuals(false);
                drag.accepted = false;
            }

            onEntered: drag => updateHover(drag)
            onPositionChanged: drag => updateHover(drag)
            onExited: dock.clearDropVisuals(false)
            onDropped: drop => {
                const appId = dock.resolveAppIdFromDrop(drop);
                if (appId) {
                    const slot = dock.computePinnedInsertSlot(drop.x);
                    ShellState.pinAppAt(appId, slot.idx);
                    DragState.droppedInternally = true;
                    dock.clearDropVisuals(true);
                    drop.accept(Qt.CopyAction);
                    return;
                }
                const hit = dock.hitTestDockApp(drop.x);
                const targetApp = hit.appId;
                const paths = DragState.extractDropPaths(drop);
                if (targetApp && paths.length > 0) {
                    ShellState.launchAppWithFiles(targetApp, paths);
                    DragState.droppedInternally = true;
                    dock.clearDropVisuals(true);
                    drop.accept(Qt.CopyAction);
                    return;
                }
                dock.clearDropVisuals(true);
            }
        }

        // Glowing M3 insertion pill indicator when pinning / reordering an app on the dock
        Rectangle {
            id: dropIndicator
            visible: dock.dropPinActive && dock.dropInsertIdx >= 0
            z: 40
            x: Math.max(8, Math.min(surface.width - width - 8, dock.dropIndicatorX - width / 2))
            anchors.verticalCenter: parent.verticalCenter
            width: 3.5
            height: 28
            radius: 2
            color: Theme.primary

            Behavior on x {
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
        }

        transformOrigin: Item.Bottom
        transform: Translate { id: dockTranslate; y: 0 }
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
                SequentialAnimation {
                    ParallelAnimation {
                        NumberAnimation { target: dockTranslate; property: "y"; duration: 170; easing.type: Easing.InCubic }
                        NumberAnimation { target: surface; property: "scale"; duration: 160; easing.type: Easing.InCubic }
                        NumberAnimation { target: iconsTranslate; property: "y"; duration: 150; easing.type: Easing.InCubic }
                    }
                    ScriptAction {
                        script: { if (dock.isOff) dock.windowVisible = false; }
                    }
                }
            }
        ]

        // Always centered cleanly (never swaps anchors across modes)
        RowLayout {
            id: dockRow
            anchors.centerIn: parent
            spacing: 10
            transform: Translate { id: iconsTranslate; y: 0 }

            // Accent Pill Launcher Button
            Rectangle {
                id: launcherBtn
                Layout.preferredWidth: 46
                Layout.preferredHeight: 34
                radius: launcherMouse.pressed ? Theme.radiusMedium : 17
                color: Theme.primary

                scale: launcherMouse.pressed ? 0.92 : (launcherMouse.containsMouse ? 1.07 : 1.0)
                Behavior on scale {
                    SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                }
                Behavior on radius { NumberAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: "󰀻"
                    color: Theme.fgPrimary
                    font.family: Theme.fontMono
                    font.pixelSize: 18
                }

                MouseArea {
                    id: launcherMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ShellState.toggleOverlay("launcher", modelData.name)
                }
            }

            // Divider
            Rectangle {
                id: dockDivider
                Layout.preferredWidth: 1
                Layout.preferredHeight: 22
                color: Theme.alpha(Theme.outlineVariant, 0.7)
            }

            // Pinned apps
            Repeater {
                id: pinnedRepeater
                model: ShellState.pinnedApps

                delegate: DockPinnedItem {
                    dockWin: dock
                }
            }

            // Divider before unpinned running apps
            Rectangle {
                visible: dock.unpinnedAppIds.length > 0
                Layout.preferredWidth: 1
                Layout.preferredHeight: 22
                color: Theme.alpha(Theme.outlineVariant, 0.7)
            }

            // Unpinned running apps (stable app_id model so focus animations work)
            Repeater {
                id: unpinnedRepeater
                model: dock.unpinnedAppIds

                delegate: DockRunningItem {
                    dockWin: dock
                }
            }
        }
    }

    DockAppTooltip {
        dockWin: dock
    }

    DockDragTooltip {
        dockWin: dock
    }

    DockWindowPreview {
        dockWin: dock
        closeTimer: previewCloseTimer
    }
}
