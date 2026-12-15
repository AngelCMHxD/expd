import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "../theme"
import "../services"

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

            Image {
                anchors.centerIn: parent
                width: 28
                height: 28
                sourceSize.width: 56
                sourceSize.height: 56
                smooth: true
                mipmap: true
                source: dockDragBadge.iconSource
            }
        }
    }

    function beginDockAppDrag(dragKind, appId) {
        if (!appId || DragState.active) return;
        closePreviewNow();
        const iconSrc = Umbriel.iconForAppId(appId);
        dockDragBadge.iconSource = iconSrc;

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

                delegate: Item {
                    id: pinnedItem
                    required property string modelData
                    readonly property int winCount: dock.appWindowCount(modelData)
                    readonly property int activeDot: dock.activeWindowDotIndex(modelData)
                    readonly property bool running: winCount > 0
                    readonly property bool focused: dock.isAppFocused(modelData)
                    readonly property bool isDropHover: dock.dropTargetAppId === modelData
                    readonly property bool isBeingDragged: DragState.active && DragState.kind === "dock-pinned" && DragState.appId === modelData

                    Layout.preferredWidth: 40
                    Layout.preferredHeight: 42

                    Rectangle {
                        id: iconBg
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.top: parent.top
                        anchors.topMargin: 2
                        width: 34
                        height: 34
                        radius: (pinnedMouse.containsMouse || pinnedItem.isDropHover) ? 12 : 17
                        color: pinnedItem.isDropHover
                            ? Theme.primaryContainer
                            : (pinnedItem.focused
                                ? Theme.primaryContainer
                                : (pinnedMouse.containsMouse ? Theme.surfaceContainerHigh : "transparent"))
                        border.width: pinnedItem.isDropHover ? 1.5 : 0
                        border.color: Theme.primary

                        opacity: pinnedItem.isBeingDragged ? 0.32 : 1.0
                        scale: pinnedItem.isBeingDragged ? 0.72 : (pinnedMouse.pressed ? 0.88 : ((pinnedMouse.containsMouse || pinnedItem.isDropHover) ? 1.14 : 1.0))
                        Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
                        Behavior on scale {
                            SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                        }
                        Behavior on radius { NumberAnimation { duration: Motion.fast } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Image {
                            anchors.centerIn: parent
                            width: 24
                            height: 24
                            sourceSize.width: 48
                            sourceSize.height: 48
                            smooth: true
                            mipmap: true
                            source: Umbriel.iconForAppId(pinnedItem.modelData)
                            onStatusChanged: {
                                if (status === Image.Error && String(source) !== "image://icon/application-x-executable") {
                                    source = "image://icon/application-x-executable";
                                }
                            }
                        }
                        // Multi-window count badge (top-right) when > 1 window is open
                        Rectangle {
                            visible: pinnedItem.winCount > 1
                            anchors.top: parent.top
                            anchors.right: parent.right
                            anchors.topMargin: -3
                            anchors.rightMargin: -4
                            height: 15
                            width: Math.max(15, pinnedBadgeTxt.implicitWidth + 7)
                            radius: 7.5
                            color: pinnedItem.focused ? Theme.primary : Theme.surfaceContainerHighest
                            border.width: 1
                            border.color: Theme.glassBorder

                            Text {
                                id: pinnedBadgeTxt
                                anchors.centerIn: parent
                                text: pinnedItem.winCount > 9 ? "9+" : String(pinnedItem.winCount)
                                color: pinnedItem.focused ? Theme.fgPrimary : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 9
                                font.weight: Font.Bold
                            }
                        }
                    }

                    // Active / running / multi-window indicator pills
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 1
                        spacing: 2

                        Repeater {
                            model: Math.min(3, pinnedItem.winCount)
                            delegate: Rectangle {
                                required property int index
                                readonly property bool isDotActive: index === pinnedItem.activeDot
                                height: 3
                                width: pinnedItem.winCount > 1
                                    ? (isDotActive ? (pinnedItem.focused ? 12 : 8) : 4)
                                    : (pinnedItem.focused ? 16 : 6)
                                radius: 2
                                color: pinnedItem.winCount > 1
                                    ? (isDotActive ? (pinnedItem.focused ? Theme.primary : Theme.alpha(Theme.primary, 0.72)) : Theme.fgSurfaceVariant)
                                    : (pinnedItem.focused ? Theme.primary : Theme.fgSurfaceVariant)

                                Behavior on width {
                                    SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping }
                                }
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                            }
                        }
                    }

                    MouseArea {
                        id: pinnedMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        property real pressX: 0
                        property real pressY: 0
                        property bool dragStarted: false

                        onEntered: dock.schedulePreview(pinnedItem.modelData, pinnedItem)
                        onExited: dock.leavePreviewIcon()
                        onPressed: mouse => {
                            if (mouse.button === Qt.LeftButton) {
                                pressX = mouse.x;
                                pressY = mouse.y;
                                dragStarted = false;
                            }
                        }
                        onPositionChanged: mouse => {
                            if ((mouse.buttons & Qt.LeftButton) && !dragStarted) {
                                if (Math.hypot(mouse.x - pressX, mouse.y - pressY) >= 8) {
                                    dragStarted = true;
                                    dock.beginDockAppDrag("dock-pinned", pinnedItem.modelData);
                                }
                            }
                        }
                        onClicked: mouse => {
                            if (dragStarted) { dragStarted = false; return; }
                            if (mouse.button === Qt.RightButton) {
                                dock.closePreviewNow();
                                const pt = pinnedItem.mapToItem(null, pinnedItem.width / 2, 0);
                                ShellState.openAppMenu(pinnedItem.modelData, pinnedItem.modelData, pt.x, pt.y, true);
                            } else if (pinnedItem.winCount > 1) {
                                dock.cycleAppWindow(pinnedItem.modelData);
                            } else {
                                dock.closePreviewNow();
                                Umbriel.launchAppId(pinnedItem.modelData);
                            }
                        }
                    }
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

                delegate: Item {
                    id: runItem
                    required property string modelData
                    readonly property int winCount: dock.appWindowCount(modelData)
                    readonly property int activeDot: dock.activeWindowDotIndex(modelData)
                    readonly property bool focused: dock.isAppFocused(modelData)
                    readonly property bool isDropHover: dock.dropTargetAppId === modelData
                    readonly property bool isBeingDragged: DragState.active && DragState.kind === "dock-running" && DragState.appId === modelData

                    Layout.preferredWidth: 40
                    Layout.preferredHeight: 42

                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.top: parent.top
                        anchors.topMargin: 2
                        width: 34
                        height: 34
                        radius: (runMouse.containsMouse || runItem.isDropHover) ? 12 : 17
                        color: runItem.isDropHover
                            ? Theme.primaryContainer
                            : (runItem.focused
                                ? Theme.secondaryContainer
                                : (runMouse.containsMouse ? Theme.surfaceContainerHigh : "transparent"))
                        border.width: runItem.isDropHover ? 1.5 : 0
                        border.color: Theme.primary

                        opacity: runItem.isBeingDragged ? 0.32 : 1.0
                        scale: runItem.isBeingDragged ? 0.72 : (runMouse.pressed ? 0.88 : ((runMouse.containsMouse || runItem.isDropHover) ? 1.14 : 1.0))
                        Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
                        Behavior on scale {
                            SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                        }
                        Behavior on radius { NumberAnimation { duration: Motion.fast } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Image {
                            anchors.centerIn: parent
                            width: 24
                            height: 24
                            sourceSize.width: 48
                            sourceSize.height: 48
                            smooth: true
                            mipmap: true
                            source: Umbriel.iconForAppId(runItem.modelData)
                            onStatusChanged: {
                                if (status === Image.Error && String(source) !== "image://icon/application-x-executable") {
                                    source = "image://icon/application-x-executable";
                                }
                            }
                        }
                        // Multi-window count badge (top-right) when > 1 window is open
                        Rectangle {
                            visible: runItem.winCount > 1
                            anchors.top: parent.top
                            anchors.right: parent.right
                            anchors.topMargin: -3
                            anchors.rightMargin: -4
                            height: 15
                            width: Math.max(15, runBadgeTxt.implicitWidth + 7)
                            radius: 7.5
                            color: runItem.focused ? Theme.primary : Theme.surfaceContainerHighest
                            border.width: 1
                            border.color: Theme.glassBorder

                            Text {
                                id: runBadgeTxt
                                anchors.centerIn: parent
                                text: runItem.winCount > 9 ? "9+" : String(runItem.winCount)
                                color: runItem.focused ? Theme.fgPrimary : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 9
                                font.weight: Font.Bold
                            }
                        }
                    }

                    // Active / running / multi-window indicator pills
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 1
                        spacing: 2

                        Repeater {
                            model: Math.min(3, Math.max(1, runItem.winCount))
                            delegate: Rectangle {
                                required property int index
                                readonly property bool isDotActive: index === runItem.activeDot
                                height: 3
                                width: runItem.winCount > 1
                                    ? (isDotActive ? (runItem.focused ? 12 : 8) : 4)
                                    : (runItem.focused ? 16 : 6)
                                radius: 2
                                color: runItem.winCount > 1
                                    ? (isDotActive ? (runItem.focused ? Theme.primary : Theme.alpha(Theme.primary, 0.72)) : Theme.fgSurfaceVariant)
                                    : (runItem.focused ? Theme.primary : Theme.fgSurfaceVariant)

                                Behavior on width {
                                    SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping }
                                }
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                            }
                        }
                    }

                    MouseArea {
                        id: runMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        property real pressX: 0
                        property real pressY: 0
                        property bool dragStarted: false

                        onEntered: dock.schedulePreview(runItem.modelData, runItem)
                        onExited: dock.leavePreviewIcon()
                        onPressed: mouse => {
                            if (mouse.button === Qt.LeftButton) {
                                pressX = mouse.x;
                                pressY = mouse.y;
                                dragStarted = false;
                            }
                        }
                        onPositionChanged: mouse => {
                            if ((mouse.buttons & Qt.LeftButton) && !dragStarted) {
                                if (Math.hypot(mouse.x - pressX, mouse.y - pressY) >= 8) {
                                    dragStarted = true;
                                    dock.beginDockAppDrag("dock-running", runItem.modelData);
                                }
                            }
                        }
                        onClicked: mouse => {
                            if (dragStarted) { dragStarted = false; return; }
                            if (mouse.button === Qt.RightButton) {
                                dock.closePreviewNow();
                                const pt = runItem.mapToItem(null, runItem.width / 2, 0);
                                ShellState.openAppMenu(runItem.modelData, runItem.modelData, pt.x, pt.y, true);
                            } else if (runItem.winCount > 1) {
                                dock.cycleAppWindow(runItem.modelData);
                            } else {
                                dock.closePreviewNow();
                                const wid = dock.firstWindowId(runItem.modelData);
                                if (wid) Umbriel.focusWindow(wid);
                            }
                        }
                    }
                }
            }
        }
    }

    // =========================================================================
    // COMPACT APP NAME TOOLTIP POPUP
    // =========================================================================
    PopupWindow {
        id: nameTooltipPopup
        visible: ShellState.dockTooltipMode === "name" && dock.tooltipVisible && dock.tooltipAppName.length > 0 && dock.revealed
        color: "transparent"

        anchor.window: dock
        anchor.rect.x: Math.max(10, Math.min(dock.width - implicitWidth - 10, Math.round(dock.tooltipAnchorX - implicitWidth / 2)))
        anchor.rect.y: -implicitHeight + (dock.isPopupMode ? 4 : 0)
        anchor.rect.width: 1
        anchor.rect.height: 1

        implicitWidth: nameTipTxt.implicitWidth + 24
        implicitHeight: 30

        Rectangle {
            anchors.fill: parent
            radius: 15
            color: Theme.glassSurfaceHigh
            border.width: 1
            border.color: Theme.glassBorder

            Text {
                id: nameTipTxt
                anchors.centerIn: parent
                text: dock.tooltipAppName
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
        }
    }

    // =========================================================================
    // DRAG-AND-DROP "OPEN WITH <APP>" MORPHING TOOLTIP POPUP
    // Full-width transparent strip anchored at x=0 so Wayland never flashes at
    // (0,0) and the pill smoothly glides & morphs between dock apps.
    // =========================================================================
    PopupWindow {
        id: dropActionTooltipPopup
        visible: dock.dropTipWindowVisible && dock.revealed
        color: "transparent"

        anchor.window: dock
        anchor.rect.x: 0
        anchor.rect.y: -implicitHeight + (dock.isPopupMode ? 6 : 0)
        anchor.rect.width: 1
        anchor.rect.height: 1

        implicitWidth: Math.max(1, dock.width)
        implicitHeight: 42

        Item { id: dropTipEmptyMask; width: 0; height: 0 }
        mask: Region { item: dropTipEmptyMask }

        Rectangle {
            id: dropTipPill
            readonly property real targetW: dropActionTipTxt.implicitWidth + 24
            width: targetW
            height: 28
            x: Math.max(10, Math.min(dropActionTooltipPopup.width - targetW - 10, Math.round(dock.dropTipAnchorX - targetW / 2)))
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 4
            radius: 14
            color: Theme.primary
            border.width: 1
            border.color: Theme.glassBorder
            clip: true

            transformOrigin: Item.Bottom
            opacity: dock.dropTipOpen ? 1.0 : 0.0
            scale: dock.dropTipOpen ? 1.0 : 0.86
            transform: Translate {
                y: dock.dropTipOpen ? 0 : 10
                Behavior on y {
                    SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                }
            }

            Behavior on x {
                enabled: dock.dropTipSlideEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on width {
                enabled: dock.dropTipSlideEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on opacity { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
            Behavior on scale {
                SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
            }

            Text {
                id: dropActionTipTxt
                anchors.centerIn: parent
                text: dock.dropTipAppName.length > 0 ? ("Open with " + dock.dropTipAppName) : ""
                color: Theme.fgPrimary
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
        }
    }

    // =========================================================================
    // WINDOWS-STYLE WINDOW PREVIEW POPUP
    // =========================================================================
    PopupWindow {
        id: previewPopup
        visible: ShellState.dockTooltipMode === "window" && dock.previewWindowVisible && dock.previewWindows.length > 0 && dock.revealed
        color: "transparent"

        readonly property real cardAreaW: Math.min(dock.width - 24, previewRow.implicitWidth + 20)
        readonly property real cardAreaH: previewRow.implicitHeight + 20

        anchor.window: dock
        anchor.rect.x: Math.max(10, Math.min(dock.width - implicitWidth - 10, Math.round(dock.previewAnchorX - implicitWidth / 2)))
        anchor.rect.y: -implicitHeight - (dock.isPopupMode ? 2 : 6)
        anchor.rect.width: 1
        anchor.rect.height: 1

        implicitWidth: cardAreaW + 16
        implicitHeight: cardAreaH + 20

        Rectangle {
            id: previewContainer
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 6
            width: previewPopup.cardAreaW
            height: previewPopup.cardAreaH
            radius: 18
            color: Theme.glassSurfaceHigh
            border.width: 1
            border.color: Theme.glassBorder
            clip: true

            // Smooth open/close spring animation
            transformOrigin: Item.Bottom
            opacity: dock.previewOpen ? 1.0 : 0.0
            scale: dock.previewOpen ? 1.0 : 0.90
            transform: Translate {
                y: dock.previewOpen ? 0 : 12
                Behavior on y {
                    SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                }
            }
            Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
            Behavior on scale {
                SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
            }

            HoverHandler {
                onHoveredChanged: {
                    dock.previewPopupHovered = hovered;
                    if (hovered) {
                        dock.previewCloseTimer.stop();
                    } else if (!dock.previewIconHovered) {
                        dock.previewCloseTimer.restart();
                    }
                }
            }

            Row {
                id: previewRow
                anchors.centerIn: parent
                spacing: 10

                Repeater {
                    model: dock.previewWindows

                    delegate: Rectangle {
                        id: previewCard
                        required property var modelData
                        required property int index

                        readonly property bool isActive: Boolean(modelData && modelData.active)

                        width: 212
                        height: 146
                        radius: 14
                        color: cardMouse.containsMouse
                            ? Theme.surfaceContainerHighest
                            : (isActive ? Theme.alpha(Theme.primaryContainer, 0.35) : Theme.surfaceContainer)
                        border.width: isActive ? 2 : 1
                        border.color: isActive
                            ? Theme.primary
                            : (cardMouse.containsMouse ? Theme.alpha(Theme.primary, 0.70) : Theme.glassBorder)

                        scale: cardMouse.pressed ? 0.96 : (cardMouse.containsMouse ? 1.03 : 1.0)
                        transform: Translate {
                            y: cardMouse.containsMouse ? -3 : 0
                            Behavior on y {
                                SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                            }
                        }
                        Behavior on scale {
                            SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                        }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                        MouseArea {
                            id: cardMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (previewCard.modelData && previewCard.modelData.id !== undefined) {
                                    Umbriel.focusWindow(previewCard.modelData.id);
                                }
                                dock.closePreviewNow();
                            }
                        }

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 8
                            spacing: 6

                            // Card Header: App icon + Window title
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6

                                Image {
                                    Layout.preferredWidth: 14
                                    Layout.preferredHeight: 14
                                    sourceSize.width: 28
                                    sourceSize.height: 28
                                    smooth: true
                                    source: Umbriel.iconForAppId(previewCard.modelData ? previewCard.modelData.app_id : "")
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: (previewCard.modelData && previewCard.modelData.title)
                                        ? previewCard.modelData.title
                                        : (previewCard.modelData ? previewCard.modelData.app_id : "")
                                    color: Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    font.weight: previewCard.isActive ? Font.DemiBold : Font.Medium
                                    elide: Text.ElideRight
                                }

                                // Force-terminate button for this window
                                Rectangle {
                                    Layout.preferredWidth: 18
                                    Layout.preferredHeight: 18
                                    radius: 9
                                    color: killBtnM.containsMouse ? "#EF4444" : "transparent"
                                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                                    Text {
                                        anchors.centerIn: parent
                                        text: "󰅖"
                                        color: killBtnM.containsMouse ? "#FFFFFF" : Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 11
                                    }

                                    MouseArea {
                                        id: killBtnM
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: mouse => {
                                            mouse.accepted = true;
                                            Umbriel.terminateWindow(previewCard.modelData);
                                            dock.closePreviewNow();
                                        }
                                    }
                                }
                            }

                            // Window Preview Card Body
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                radius: 9
                                clip: true
                                color: Theme.alpha(Theme.surfaceContainerLowest, 0.85)
                                border.width: 1
                                border.color: Theme.alpha(Theme.glassBorder, 0.6)

                                Image {
                                    anchors.centerIn: parent
                                    width: 34
                                    height: 34
                                    sourceSize.width: 68
                                    sourceSize.height: 68
                                    opacity: 0.8
                                    smooth: true
                                    source: Umbriel.iconForAppId(previewCard.modelData ? previewCard.modelData.app_id : "")
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
