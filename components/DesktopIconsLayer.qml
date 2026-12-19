import QtQuick
import QtQuick.Effects
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "../theme"
import "../services"
import "desktopicons"

// M3 Expressive Desktop Icons on the wallpaper layer
// - Fullscreen WlrLayer.Bottom canvas: supports drag-anywhere & wiggly rubber-band multi-select
Scope {
    id: root
    required property var modelData

    property var selectedNames: []
    property bool menuOpen: false
    property bool menuWindowVisible: false
    property var menuItem: null
    property real menuX: 0
    property real menuY: 0

    property bool overflowOpen: false
    property bool overflowWindowVisible: false
    property var overflowItems: []
    property var displacedNames: []

    // Smooth Gaussian drop shadow for desktop icon labels (replaces jaggy Text.Outline)
    Component {
        id: labelShadowEffect
        MultiEffect {
            shadowEnabled: true
            shadowColor: Qt.rgba(0, 0, 0, 0.90)
            shadowBlur: 0.38
            blurMax: 16
            shadowScale: 1.03
            shadowHorizontalOffset: 0
            shadowVerticalOffset: 1
            shadowOpacity: 1.0
        }
    }

    // Active drag-over-folder state for Move / Copy tooltip
    property string dropFolderName: ""
    property string dropActionLabel: ""
    property real dropTipX: 0
    property real dropTipY: 0

    readonly property real iconScale: ShellState.desktopIconScale || 1.0
    readonly property int gridOriginX: 10
    readonly property int gridOriginY: 8
    readonly property int cellW: Math.round(88 * iconScale)
    readonly property int cellH: Math.round(96 * iconScale)
    readonly property int gridStepX: Math.round(94 * iconScale)
    readonly property int gridStepY: Math.round(102 * iconScale)
    readonly property int imgSize: Math.round(46 * iconScale)
    readonly property int labelSize: Math.max(9, Math.round(11 * Math.min(1.2, iconScale)))

    function widgetSizeFor(wType) {
        const w = (wType === "mediacard") ? 340
            : (wType === "notifications" ? 284
                : ((wType === "media" || wType === "calendar") ? 268
                    : (wType === "clock_analog" ? 208 : 244)));
        const h = (wType === "clock") ? 286
            : (wType === "calendar" ? 266
                : (wType === "notifications" ? 216
                    : (wType === "clock_analog" ? 208
                        : (wType === "agenda" ? 186
                            : (wType === "mediacard" ? 174
                                : (wType === "sysmon" ? 148
                                    : ((wType === "storage" || wType === "quicktoggles") ? 144
                                        : (wType === "battery" ? 112
                                            : (wType === "clock_digital" ? 124 : 136)))))))));
        return { w: w, h: h };
    }

    function addWidgetOccupiedCells(occupied, originX, originY, maxCol, maxRow) {
        if (!ShellState.desktopWidgetsVisible || !ShellState.desktopIconsAvoidWidgets) return;
        const widgets = ShellState.desktopWidgets || [];
        for (let i = 0; i < widgets.length; i++) {
            const w = widgets[i];
            const wx = Number(w.x || 24);
            const wy = Number(w.y || 52);
            const sz = widgetSizeFor(w.type || "clock");
            for (let c = 0; c <= maxCol; c++) {
                const cx = originX + c * gridStepX;
                if (cx + cellW <= wx || cx >= wx + sz.w) continue;
                for (let r = 0; r <= maxRow; r++) {
                    const cy = originY + r * gridStepY;
                    if (cy + cellH <= wy || cy >= wy + sz.h) continue;
                    occupied.add(c + "," + r);
                }
            }
        }

    }

    function snapIconPosFree(rawX, rawY, excludeNames, extraOccupied) {
        const sw = desktopWin.width > 0 ? desktopWin.width : (root.modelData ? root.modelData.width : 1920);
        const sh = desktopWin.height > 0 ? desktopWin.height : (root.modelData ? root.modelData.height : 1080);
        const maxX = Math.max(gridOriginX, sw - cellW - 8);
        const maxY = Math.max(gridOriginY, sh - cellH - 8);
        if (!ShellState.desktopIconsSnapGrid) {
            return {
                x: Math.max(8, Math.min(maxX, Math.round(rawX))),
                y: Math.max(4, Math.min(maxY, Math.round(rawY)))
            };
        }

        const originX = gridOriginX;
        const originY = gridOriginY;
        const minCol = 0;
        const maxCol = Math.max(0, Math.floor((maxX - originX) / gridStepX));
        const minRow = 0;
        const maxRow = Math.max(0, Math.floor((maxY - originY) / gridStepY));

        function clampCol(c) { return Math.max(minCol, Math.min(maxCol, c)); }
        function clampRow(r) { return Math.max(minRow, Math.min(maxRow, r)); }
        function keyOf(c, r) { return c + "," + r; }
        function coordsOf(c, r) {
            return {
                x: Math.max(8, Math.min(maxX, originX + c * gridStepX)),
                y: Math.max(4, Math.min(maxY, originY + r * gridStepY))
            };
        }

        const occupied = new Set(extraOccupied || []);
        addWidgetOccupiedCells(occupied, originX, originY, maxCol, maxRow);
        if (desktopWin.overflowCount > 0) {
            const ovc = clampCol(Math.round((desktopWin.overflowX - originX) / gridStepX));
            const ovr = clampRow(Math.round((desktopWin.overflowY - originY) / gridStepY));
            occupied.add(keyOf(ovc, ovr));
        }
        const excl = excludeNames || [];
        for (let i = 0; i < iconModel.count; i++) {
            const row = iconModel.get(i);
            if (excl.indexOf(row.name) !== -1) continue;
            const oc = clampCol(Math.round((row.ix - originX) / gridStepX));
            const orow = clampRow(Math.round((row.iy - originY) / gridStepY));
            occupied.add(keyOf(oc, orow));
        }

        const startC = clampCol(Math.round((rawX - originX) / gridStepX));
        const startR = clampRow(Math.round((rawY - originY) / gridStepY));
        if (!occupied.has(keyOf(startC, startR))) {
            return coordsOf(startC, startR);
        }

        const maxRadius = Math.max(maxCol - minCol, maxRow - minRow) + 2;
        for (let rad = 1; rad <= maxRadius; rad++) {
            let best = null;
            let bestDist = 1e9;
            for (let dc = -rad; dc <= rad; dc++) {
                for (let dr = -rad; dr <= rad; dr++) {
                    if (Math.abs(dc) !== rad && Math.abs(dr) !== rad) continue;
                    const c = startC + dc;
                    const r = startR + dr;
                    if (c < minCol || c > maxCol || r < minRow || r > maxRow) continue;
                    if (occupied.has(keyOf(c, r))) continue;
                    const d = dc * dc + dr * dr;
                    if (d < bestDist) {
                        bestDist = d;
                        best = { c: c, r: r };
                    }
                }
            }
            if (best) return coordsOf(best.c, best.r);
        }
        return coordsOf(startC, startR);
    }

    function isSelected(name) {
        return selectedNames.indexOf(name) !== -1;
    }

    function defaultPos(idx) {
        const sw = desktopWin.width > 0 ? desktopWin.width : (root.modelData ? root.modelData.width : 1920);
        const sh = desktopWin.height > 0 ? desktopWin.height : (root.modelData ? root.modelData.height : 1080);
        const usableH = Math.max(200, sh - 140);
        const rowsPerCol = Math.max(1, Math.floor(usableH / gridStepY));
        const col = Math.floor(idx / rowsPerCol);
        const row = idx % rowsPerCol;
        return {
            x: Math.min(Math.max(gridOriginX, sw - cellW - 8), gridOriginX + col * gridStepX),
            y: gridOriginY + row * gridStepY
        };
    }

    function posFor(name, idx) {
        const saved = ShellState.desktopIconPositions ? ShellState.desktopIconPositions[name] : null;
        if (saved && typeof saved.x === "number" && typeof saved.y === "number") {
            return { x: saved.x, y: saved.y };
        }
        const sw = desktopWin.width > 0 ? desktopWin.width : (root.modelData ? root.modelData.width : 1920);
        const sh = desktopWin.height > 0 ? desktopWin.height : (root.modelData ? root.modelData.height : 1080);
        const maxX = Math.max(gridOriginX, sw - cellW - 8);
        const maxY = Math.max(gridOriginY, sh - cellH - 8);
        const maxCol = Math.max(0, Math.floor((maxX - gridOriginX) / gridStepX));
        const maxRow = Math.max(0, Math.floor((maxY - gridOriginY) / gridStepY));
        const occupied = new Set();
        addWidgetOccupiedCells(occupied, gridOriginX, gridOriginY, maxCol, maxRow);
        for (let i = 0; i < iconModel.count; i++) {
            const row = iconModel.get(i);
            if (row.name === name) continue;
            const oc = Math.max(0, Math.min(maxCol, Math.round((row.ix - gridOriginX) / gridStepX)));
            const orow = Math.max(0, Math.min(maxRow, Math.round((row.iy - gridOriginY) / gridStepY)));
            occupied.add(oc + "," + orow);
        }
        let seenFree = 0;
        for (let c = 0; c <= maxCol; c++) {
            for (let r = 0; r <= maxRow; r++) {
                if (occupied.has(c + "," + r)) continue;
                if (seenFree === 0 || (c * (maxRow + 1) + r) >= idx) {
                    return {
                        x: Math.min(maxX, gridOriginX + c * gridStepX),
                        y: Math.min(maxY, gridOriginY + r * gridStepY)
                    };
                }
                seenFree++;
            }
        }
        return defaultPos(idx);
    }

    function openContextMenu(item, mx, my) {
        menuCloseTimer.stop();
        menuItem = item;
        menuX = mx;
        menuY = my;
        menuWindowVisible = true;
        menuOpen = true;
    }

    function closeContextMenu() {
        menuOpen = false;
        menuCloseTimer.restart();
    }

    function openOverflowMenu() {
        overflowCloseTimer.stop();
        overflowWindowVisible = true;
        overflowOpen = true;
    }

    function closeOverflowMenu() {
        overflowOpen = false;
        overflowCloseTimer.restart();
    }

    Timer {
        id: overflowCloseTimer
        interval: 150
        onTriggered: {
            if (!root.overflowOpen) root.overflowWindowVisible = false;
        }
    }

    Timer {
        id: menuCloseTimer
        interval: 150
        onTriggered: {
            if (!root.menuOpen) root.menuWindowVisible = false;
        }
    }

    PanelWindow {
        id: desktopWin
        screen: root.modelData
        visible: ShellState.ready

        anchors { top: true; bottom: true; left: true; right: true }
        exclusiveZone: 0
        color: "transparent"

        WlrLayershell.namespace: "expressive-desktop-icon"
        WlrLayershell.layer: WlrLayer.Bottom

        // Incremental ListModel so position updates never destroy/twitch delegates
        ListModel { id: iconModel }
        property real lastScale: root.iconScale
        property int overflowCount: 0
        property real overflowX: 0
        property real overflowY: 0

        // Native Wayland drag-and-drop state
        property bool dragLeftDesktop: false
        property bool externalDropActive: false
        property string externalDropLabel: ""
        property string externalDropIcon: ""
        property real externalDropX: 0
        property real externalDropY: 0
        property string pendingDropFileName: ""
        property string preparedDragImgUrl: ""
        property string preparedDragName: ""

        // Smooth 60/120fps lift-off morph (full desktop tile -> 56x56 Wayland drag badge)
        // Runs before handing off to Wayland QDrag so drag-start is a real continuous morph
        // with zero disappear/pop and ultra-smooth short drags.
        property bool liftActive: false
        property bool liftHandedOff: false
        property real liftProgress: 0.0
        property real liftStartX: 0
        property real liftStartY: 0
        property real liftCursorX: 0
        property real liftCursorY: 0
        property string liftLeadName: ""
        property string liftLabel: ""
        property string liftIcon: ""
        property bool liftIsThumb: false
        property int liftItemCount: 1
        property real liftPressX: 0
        property real liftPressY: 0
        property var liftStartPositions: ({})

        NumberAnimation {
            id: liftMorphAnim
            target: desktopWin
            property: "liftProgress"
            from: 0.0
            to: 1.0
            duration: 145
            easing.type: Easing.OutCubic
            onFinished: {
                if (desktopWin.liftActive && !desktopWin.liftHandedOff) {
                    // Defer out of QUnifiedTimer::updateAnimationTimers() before entering QDrag::exec(),
                    // otherwise Qt's animation driver stays re-entrancy locked and freezes all SpringAnimations!
                    Qt.callLater(() => desktopWin.handoffLiftToNativeDrag());
                }
            }
        }

        // Keep liftMorphTile visible for ~2 frames after Wayland start_drag so the
        // compositor has painted the drag icon surface before hiding the QML morph tile.
        Timer {
            id: liftHideOverlapTimer
            interval: 34
            onTriggered: {
                desktopWin.liftActive = false;
                desktopWin.liftHandedOff = false;
            }
        }

        function prepareDesktopDragBadge(name, iconSrc, isThumb, count) {
            preparedDragName = name || "";
            preparedDragImgUrl = "";
            desktopDragBadge.iconSource = iconSrc || "";
            desktopDragBadge.isThumb = Boolean(isThumb);
            desktopDragBadge.itemCount = Math.max(1, count || 1);
            desktopDragBadge.grabToImage(result => {
                if (desktopWin.preparedDragName === name && result && result.url) {
                    desktopWin.preparedDragImgUrl = result.url;
                }
            }, Qt.size(56, 56));
        }

        function startLiftMorph(leadName, pressX, pressY, curX, curY, startPositions) {
            if (DragState.active || liftActive) return;
            let leadIt = null;
            let count = 0;
            for (let i = 0; i < iconRepeater.count; i++) {
                const it = iconRepeater.itemAt(i);
                if (it && startPositions[it.name]) {
                    count++;
                    if (it.name === leadName) leadIt = it;
                }
            }
            if (!leadIt || count === 0) return;

            liftHideOverlapTimer.stop();
            liftLeadName = leadIt.name;
            liftLabel = leadIt.label;
            liftIcon = leadIt.iconSource || "";
            liftIsThumb = Boolean(leadIt.isThumb);
            liftItemCount = count;
            liftPressX = pressX;
            liftPressY = pressY;
            liftStartPositions = startPositions;
            const s = startPositions[leadIt.name] || { x: leadIt.targetX, y: leadIt.targetY };
            liftStartX = s.x;
            liftStartY = s.y;
            liftCursorX = curX;
            liftCursorY = curY;
            liftProgress = 0.0;
            liftHandedOff = false;
            liftActive = true;

            // Hide real tiles on the exact same frame liftMorphTile appears at p=0 (exact visual match)
            for (let i = 0; i < iconRepeater.count; i++) {
                const it = iconRepeater.itemAt(i);
                if (it && startPositions[it.name]) {
                    it.dragging = true;
                }
            }
            updateLiftCursor(curX, curY, false);
            liftMorphAnim.restart();
        }

        function updateLiftCursor(curX, curY, copyMod) {
            if (!liftActive || liftHandedOff) return;
            liftCursorX = curX;
            liftCursorY = curY;
            const starts = liftStartPositions || {};
            const dx = curX - liftPressX;
            const dy = curY - liftPressY;
            const maxX = Math.max(24, desktopWin.width - root.cellW - 8);
            const maxY = Math.max(8, desktopWin.height - root.cellH - 8);
            for (let i = 0; i < iconRepeater.count; i++) {
                const it = iconRepeater.itemAt(i);
                if (it && starts[it.name]) {
                    it.targetX = Math.max(8, Math.min(maxX, starts[it.name].x + dx));
                    it.targetY = Math.max(4, Math.min(maxY, starts[it.name].y + dy));
                }
            }
            const folderHit = findFolderAt(curX, curY, starts);
            if (folderHit) {
                root.dropFolderName = folderHit.name;
                root.dropActionLabel = copyMod ? "Copy" : "Move";
                root.dropTipX = folderHit.targetX + root.cellW / 2;
                root.dropTipY = folderHit.targetY - 28;
            } else {
                root.dropFolderName = "";
                root.dropActionLabel = "";
            }
        }

        function finishShortLiftDrop(curX, curY, isCopy) {
            if (!liftActive || liftHandedOff) return;
            liftMorphAnim.stop();
            liftHideOverlapTimer.stop();
            const starts = liftStartPositions || {};
            const pNow = liftProgress;
            liftActive = false;
            liftHandedOff = false;
            root.dropFolderName = "";
            root.dropActionLabel = "";
            completeDesktopDrop(curX, curY, isCopy, starts, pNow);
        }

        function handoffLiftToNativeDrag() {
            if (!liftActive || liftHandedOff) return;
            liftHandedOff = true;
            beginDesktopItemsDrag(liftLeadName, liftPressX, liftPressY, liftStartPositions);
        }

        function completeDesktopDrop(dropX, dropY, isCopy, starts, startMorphP) {
            const draggedItems = [];
            const draggedNames = [];
            for (let i = 0; i < iconRepeater.count; i++) {
                const it = iconRepeater.itemAt(i);
                if (it && starts[it.name]) {
                    draggedItems.push(it);
                    draggedNames.push(it.name);
                }
            }
            if (draggedItems.length === 0) return false;

            let hitTarget = null;
            for (let i = 0; i < iconRepeater.count; i++) {
                const it = iconRepeater.itemAt(i);
                if (!it || starts[it.name]) continue;
                if (dropX >= it.targetX && dropX <= it.targetX + root.cellW &&
                    dropY >= it.targetY && dropY <= it.targetY + root.cellH) {
                    hitTarget = it;
                    break;
                }
            }

            // 1a. Folder Move / Copy
            if (hitTarget && hitTarget.isDir) {
                const paths = draggedItems.map(it => it.path);
                const dest = hitTarget.path;
                if (isCopy) {
                    for (const it of draggedItems) {
                        it.dragging = false;
                        it.smoothMove = true;
                        if (starts[it.name]) {
                            it.targetX = starts[it.name].x;
                            it.targetY = starts[it.name].y;
                        }
                    }
                    DesktopIcons.copyItemsToFolder(paths, dest);
                } else {
                    for (const it of draggedItems) {
                        it.dragging = false;
                        it.targetX = hitTarget.targetX;
                        it.targetY = hitTarget.targetY;
                        it.absorbed = true;
                    }
                    DesktopIcons.moveItemsToFolder(paths, dest);
                }
                return true;
            }

            // 1b. Single-icon swap
            if (draggedItems.length === 1 && hitTarget) {
                const src = draggedItems[0];
                const srcStart = starts[src.name];
                const dstX = hitTarget.targetX;
                const dstY = hitTarget.targetY;
                startLandMorph(src.name, src.label, src.iconSource, src.isThumb, dropX, dropY, dstX, dstY, startMorphP, true, false);
                hitTarget.smoothMove = true;
                hitTarget.targetX = srcStart.x;
                hitTarget.targetY = srcStart.y;
                const updates = {};
                updates[src.name] = { x: dstX, y: dstY };
                updates[hitTarget.name] = { x: srcStart.x, y: srcStart.y };
                ShellState.setDesktopIconPositions(updates);
                return true;
            }

            // 1c. Normal drop (grid-snapped or free) — symmetrical reverse morph onto silhouette
            const updates = {};
            const claimed = [];
            for (let i = 0; i < draggedItems.length; i++) {
                const it = draggedItems[i];
                const snapped = root.snapIconPosFree(it.targetX, it.targetY, draggedNames, claimed);
                if (draggedItems.length === 1) {
                    startLandMorph(it.name, it.label, it.iconSource, it.isThumb, dropX, dropY, snapped.x, snapped.y, startMorphP, true, false);
                } else {
                    it.dragging = false;
                    it.smoothMove = true;
                    it.targetX = snapped.x;
                    it.targetY = snapped.y;
                }
                updates[it.name] = snapped;
                const cc = Math.round((snapped.x - root.gridOriginX) / root.gridStepX);
                const cr = Math.round((snapped.y - root.gridOriginY) / root.gridStepY);
                claimed.push(cc + "," + cr);
            }
            ShellState.setDesktopIconPositions(updates);
            return true;
        }

        // Symmetrical landing morph tile: exact reverse of liftMorphTile (p: 1.0 -> 0.0)
        // Smoothly expands 56x56 badge -> full cellW x cellH desktop tile (width, height,
        // icon size/offset, radius, border, bg, and label fade-in) while gliding to target slot.
        property bool landActive: false
        property real landProgress: 0.0
        property real landFromX: 0
        property real landFromY: 0
        property real landToX: 0
        property real landToY: 0
        property string landTargetName: ""
        property string landLabel: ""
        property string landIcon: ""
        property bool landIsThumb: false
        property bool landSelectedStyle: true
        property bool landWaitForFile: false

        NumberAnimation {
            id: landMorphAnim
            target: desktopWin
            property: "landProgress"
            to: 0.0
            duration: 185
            easing.type: Easing.OutCubic
            onFinished: {
                if (!desktopWin.landWaitForFile) {
                    desktopWin.finishLandMorph();
                }
            }
        }

        function finishLandMorph() {
            pendingDropTimeout.stop();
            const targetName = landTargetName;
            landActive = false;
            landWaitForFile = false;
            landTargetName = "";
            pendingDropFileName = "";
            externalDropActive = false;
            if (targetName) {
                for (let i = 0; i < iconRepeater.count; i++) {
                    const it = iconRepeater.itemAt(i);
                    if (it && it.name === targetName) {
                        it.morphLanding = false;
                        break;
                    }
                }
            }
        }

        function startLandMorph(targetName, label, iconSrc, isThumb, fromCursorX, fromCursorY, toX, toY, startP, selectedStyle, waitForFile) {
            // Release any previously landing icon first
            if (landActive) finishLandMorph();

            landMorphAnim.stop();
            pendingDropTimeout.stop();
            landTargetName = targetName || "";
            landLabel = label || "";
            landIcon = iconSrc || "";
            landIsThumb = Boolean(isThumb);
            landFromX = fromCursorX - 28;
            landFromY = fromCursorY - 28;
            landToX = toX;
            landToY = toY;
            landSelectedStyle = Boolean(selectedStyle);
            landWaitForFile = Boolean(waitForFile);
            pendingDropFileName = waitForFile ? (targetName || "") : "";

            const p0 = (typeof startP === "number" && startP > 0.02) ? Math.min(1.0, startP) : 1.0;
            landProgress = p0;
            landActive = true;
            externalDropActive = false;

            // Keep the real target icon hidden at its destination until landMorphTile reaches p=0
            if (targetName) {
                for (let i = 0; i < iconRepeater.count; i++) {
                    const it = iconRepeater.itemAt(i);
                    if (it && it.name === targetName) {
                        it.morphLanding = true;
                        it.dragging = false;
                        it.smoothMove = false;
                        it.targetX = toX;
                        it.targetY = toY;
                        break;
                    }
                }
            }

            landMorphAnim.from = p0;
            landMorphAnim.duration = Math.max(95, Math.round(185 * p0));
            landMorphAnim.restart();
            if (waitForFile) pendingDropTimeout.restart();
        }

        Timer {
            id: pendingDropTimeout
            interval: 1200
            onTriggered: desktopWin.finishLandMorph()
        }

        Item {
            id: desktopDragProxy
            width: 56
            height: 56
            opacity: 0
            Drag.dragType: Drag.None
            Drag.supportedActions: Qt.CopyAction | Qt.MoveAction
            Drag.hotSpot: Qt.point(28, 28)
            Drag.onDragStarted: {
                // Keep liftMorphTile visible briefly so Wayland commits the drag badge before hiding it
                if (desktopWin.liftActive) {
                    liftHideOverlapTimer.restart();
                }
                const starts = DragState.startPositions || {};
                for (let i = 0; i < iconRepeater.count; i++) {
                    const it = iconRepeater.itemAt(i);
                    if (it && starts[it.name]) {
                        it.dragging = true;
                    }
                }
            }
        }

        Item {
            width: 0
            height: 0
            clip: true

            Rectangle {
                id: desktopDragBadge
                width: 56
                height: 56
                radius: 14
                color: Theme.glassSurfaceHigh
                border.width: 1.5
                border.color: Theme.primary
                property string iconSource: ""
                property bool isThumb: false
                property int itemCount: 1

                ClippingRectangle {
                    anchors.centerIn: parent
                    width: 38
                    height: 38
                    radius: desktopDragBadge.isThumb ? 8 : 10
                    color: "transparent"

                    Image {
                        anchors.fill: parent
                        source: desktopDragBadge.iconSource
                        fillMode: desktopDragBadge.isThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                        smooth: true
                        mipmap: true
                    }
                }

                Rectangle {
                    visible: desktopDragBadge.itemCount > 1
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.margins: 2
                    height: 18
                    width: Math.max(18, dragCountTxt.implicitWidth + 8)
                    radius: 9
                    color: Theme.primary

                    Text {
                        id: dragCountTxt
                        anchors.centerIn: parent
                        text: String(desktopDragBadge.itemCount)
                        color: Theme.fgPrimary
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.Bold
                    }
                }
            }
        }

        function findFolderAt(px, py, excludeMap) {
            for (let i = 0; i < iconRepeater.count; i++) {
                const it = iconRepeater.itemAt(i);
                if (!it || !it.isDir) continue;
                if (excludeMap && excludeMap[it.name]) continue;
                if (px >= it.targetX && px <= it.targetX + root.cellW &&
                    py >= it.targetY && py <= it.targetY + root.cellH) {
                    return it;
                }
            }
            return null;
        }

        function beginDesktopItemsDrag(leadName, pressX, pressY, startPositions) {
            if (DragState.active) return;
            const items = [];
            let leadItem = null;
            for (let i = 0; i < iconRepeater.count; i++) {
                const it = iconRepeater.itemAt(i);
                if (it && startPositions[it.name]) {
                    const info = {
                        name: it.name,
                        label: it.label,
                        path: it.path,
                        isDir: it.isDir,
                        isDesktop: it.isDesktop,
                        iconSource: it.iconSource,
                        isThumb: it.isThumb,
                        execCmd: it.execCmd
                    };
                    items.push(info);
                    if (it.name === leadName) leadItem = info;
                }
            }
            if (items.length === 0) return;
            if (!leadItem) leadItem = items[0];

            const paths = items.map(it => it.path);
            const uriList = DragState.buildUriList(paths);
            const leadStart = startPositions[leadItem.name] || { x: pressX, y: pressY };
            const offX = pressX - leadStart.x;
            const offY = pressY - leadStart.y;

            desktopDragBadge.iconSource = leadItem.iconSource || "";
            desktopDragBadge.isThumb = Boolean(leadItem.isThumb);
            desktopDragBadge.itemCount = items.length;

            DragState.startDesktopDrag(items, startPositions, offX, offY);
            desktopWin.dragLeftDesktop = false;

            function launchNativeDrag(imgUrl) {
                desktopDragProxy.Drag.mimeData = {
                    "text/uri-list": uriList,
                    "text/plain": paths.join("\n")
                };
                desktopDragProxy.Drag.imageSource = imgUrl || "";
                // Always hide liftMorphTile right after Wayland paints the drag badge (even if onDragStarted doesn't fire for Drag.None)
                if (desktopWin.liftActive) {
                    liftHideOverlapTimer.restart();
                }
                desktopDragProxy.Drag.active = true;
                desktopDragProxy.Drag.startDrag(Qt.CopyAction | Qt.MoveAction);
                desktopDragProxy.Drag.active = false;

                const wasInternal = DragState.droppedInternally;
                const savedStarts = DragState.startPositions || {};
                liftHideOverlapTimer.stop();
                desktopWin.liftActive = false;
                desktopWin.liftHandedOff = false;
                root.dropFolderName = "";
                root.dropActionLabel = "";
                desktopWin.dragLeftDesktop = false;
                desktopWin.externalDropActive = false;

                if (!wasInternal) {
                    for (let i = 0; i < iconRepeater.count; i++) {
                        const it = iconRepeater.itemAt(i);
                        if (it && savedStarts[it.name]) {
                            it.dragging = false;
                            it.smoothMove = true;
                            it.targetX = savedStarts[it.name].x;
                            it.targetY = savedStarts[it.name].y;
                        }
                    }
                    // Refresh in case an external app moved a desktop file
                    externalDropRefreshTimer.restart();
                }
                DragState.endDrag();
            }

            if (desktopWin.preparedDragName === leadItem.name && desktopWin.preparedDragImgUrl.length > 0) {
                // Instant synchronous startDrag using the badge pre-grabbed on mouse press
                launchNativeDrag(desktopWin.preparedDragImgUrl);
            } else if (!desktopDragBadge.grabToImage(result => {
                launchNativeDrag(result ? result.url : "");
            }, Qt.size(56, 56))) {
                launchNativeDrag("");
            }
        }

        Timer {
            id: externalDropRefreshTimer
            interval: 400
            onTriggered: DesktopIcons.refresh()
        }

        function computeFreeSlots() {
            const sw = desktopWin.width > 0 ? desktopWin.width : (root.modelData ? root.modelData.width : 1920);
            const sh = desktopWin.height > 0 ? desktopWin.height : (root.modelData ? root.modelData.height : 1080);
            const maxX = Math.max(root.gridOriginX, sw - root.cellW - 8);
            const maxY = Math.max(root.gridOriginY, sh - root.cellH - 8);
            const maxCol = Math.max(0, Math.floor((maxX - root.gridOriginX) / root.gridStepX));
            const maxRow = Math.max(0, Math.floor((maxY - root.gridOriginY) / root.gridStepY));
            const widgetOcc = new Set();
            root.addWidgetOccupiedCells(widgetOcc, root.gridOriginX, root.gridOriginY, maxCol, maxRow);
            const slots = [];
            for (let c = 0; c <= maxCol; c++) {
                for (let r = 0; r <= maxRow; r++) {
                    if (widgetOcc.has(c + "," + r)) continue;
                    slots.push({
                        x: Math.min(maxX, root.gridOriginX + c * root.gridStepX),
                        y: Math.min(maxY, root.gridOriginY + r * root.gridStepY)
                    });
                }
            }
            return slots;
        }

        function syncModel() {
            const prevOverflowSet = new Set((root.overflowItems || []).map(x => x.name));
            const rawAll = DesktopIcons.items || [];
            const savedMap = ShellState.desktopIconPositions || {};
            // Keep explicitly placed items prioritized and displaced items at the end
            // so swapping an overflow item onto an icon swaps only those two
            const dispSet = new Set(root.displacedNames || []);
            const placed = [];
            const unplaced = [];
            const displaced = [];
            for (let i = 0; i < rawAll.length; i++) {
                const it = rawAll[i];
                if (savedMap[it.name]) placed.push(it);
                else if (dispSet.has(it.name)) displaced.push(it);
                else unplaced.push(it);
            }
            const all = placed.concat(unplaced).concat(displaced);

            const slots = computeFreeSlots();
            let cap = all.length;
            if (slots.length > 0 && all.length > slots.length) {
                cap = Math.max(0, slots.length - 1);
                overflowCount = all.length - cap;
                overflowX = slots[slots.length - 1].x;
                overflowY = slots[slots.length - 1].y;
                root.overflowItems = all.slice(cap);
            } else {
                overflowCount = 0;
                root.overflowItems = [];
            }
            const list = all.slice(0, cap);
            const nextNames = new Set(list.map(it => it.name));
            for (let i = iconModel.count - 1; i >= 0; i--) {
                if (!nextNames.has(iconModel.get(i).name)) {
                    iconModel.remove(i);
                }
            }
            for (let target = 0; target < list.length; target++) {
                const it = list[target];
                const p = root.posFor(it.name, target);
                let cur = -1;
                for (let j = target; j < iconModel.count; j++) {
                    if (iconModel.get(j).name === it.name) { cur = j; break; }
                }
                if (cur === -1) {
                    const isPendingDrop = (desktopWin.pendingDropFileName.length > 0 && it.name === desktopWin.pendingDropFileName);
                    if (isPendingDrop) {
                        desktopWin.landWaitForFile = false;
                        desktopWin.pendingDropFileName = "";
                        if (!landMorphAnim.running) {
                            desktopWin.finishLandMorph();
                        }
                    }
                    iconModel.insert(target, {
                        name: it.name,
                        label: it.label,
                        path: it.path,
                        isDir: Boolean(it.isDir),
                        isDesktop: Boolean(it.isDesktop),
                        iconSource: it.iconSource || "",
                        isThumb: Boolean(it.isThumb),
                        execCmd: it.execCmd || "",
                        ix: p.x,
                        iy: p.y,
                        fromOverflow: prevOverflowSet.has(it.name),
                        ovStartX: overflowX,
                        ovStartY: overflowY
                    });
                } else {
                    if (desktopWin.pendingDropFileName.length > 0 && it.name === desktopWin.pendingDropFileName) {
                        desktopWin.landWaitForFile = false;
                        desktopWin.pendingDropFileName = "";
                        if (!landMorphAnim.running) {
                            desktopWin.finishLandMorph();
                        }
                    }
                    if (cur !== target) iconModel.move(cur, target, 1);
                    const row = iconModel.get(target);
                    if (row.label !== it.label) iconModel.setProperty(target, "label", it.label);
                    if (row.iconSource !== (it.iconSource || "")) iconModel.setProperty(target, "iconSource", it.iconSource || "");
                    if (savedMap[it.name]) {
                        if (row.ix !== p.x) iconModel.setProperty(target, "ix", p.x);
                        if (row.iy !== p.y) iconModel.setProperty(target, "iy", p.y);
                    }
                }
            }
        }

        function snapAllIconsToGrid() {
            if (!ShellState.desktopIconsSnapGrid || iconModel.count === 0) return;
            const allNames = [];
            for (let i = 0; i < iconModel.count; i++) allNames.push(iconModel.get(i).name);
            const claimed = [];
            const updates = {};
            for (let i = 0; i < iconModel.count; i++) {
                const row = iconModel.get(i);
                const snapped = root.snapIconPosFree(row.ix, row.iy, allNames, claimed);
                updates[row.name] = snapped;
                const cc = Math.round((snapped.x - root.gridOriginX) / root.gridStepX);
                const cr = Math.round((snapped.y - root.gridOriginY) / root.gridStepY);
                claimed.push(cc + "," + cr);
            }
            ShellState.setDesktopIconPositions(updates);
        }

        function rescaleGridSlots() {
            const prevStepX = Math.max(1, Math.round(94 * lastScale));
            const prevStepY = Math.max(1, Math.round(102 * lastScale));
            lastScale = root.iconScale;
            if (!ShellState.desktopIconsSnapGrid || iconModel.count === 0) return;

            const sw = desktopWin.width > 0 ? desktopWin.width : (root.modelData ? root.modelData.width : 1920);
            const sh = desktopWin.height > 0 ? desktopWin.height : (root.modelData ? root.modelData.height : 1080);
            const maxX = Math.max(root.gridOriginX, sw - root.cellW - 8);
            const maxY = Math.max(root.gridOriginY, sh - root.cellH - 8);
            const allNames = [];
            for (let i = 0; i < iconModel.count; i++) allNames.push(iconModel.get(i).name);
            const claimed = [];
            const updates = {};
            for (let i = 0; i < iconModel.count; i++) {
                const row = iconModel.get(i);
                const col = Math.max(0, Math.round((row.ix - root.gridOriginX) / prevStepX));
                const rowIdx = Math.max(0, Math.round((row.iy - root.gridOriginY) / prevStepY));
                const targetX = Math.min(maxX, root.gridOriginX + col * root.gridStepX);
                const targetY = Math.min(maxY, root.gridOriginY + rowIdx * root.gridStepY);
                const snapped = root.snapIconPosFree(targetX, targetY, allNames, claimed);
                updates[row.name] = snapped;
                const cc = Math.round((snapped.x - root.gridOriginX) / root.gridStepX);
                const cr = Math.round((snapped.y - root.gridOriginY) / root.gridStepY);
                claimed.push(cc + "," + cr);
            }
            ShellState.setDesktopIconPositions(updates);
            function onWidthChanged() { desktopWin.syncModel(); }
            function onHeightChanged() { desktopWin.syncModel(); }
        }

        Connections {
            target: DesktopIcons
            function onItemsChanged() { desktopWin.syncModel(); }
        }
        Connections {
            target: ShellState
            function onDesktopIconPositionsChanged() { desktopWin.syncModel(); }
            function onDesktopIconsSnapGridChanged() {
                if (ShellState.desktopIconsSnapGrid) desktopWin.snapAllIconsToGrid();
            }
            function onDesktopIconsAvoidWidgetsChanged() {
                if (ShellState.desktopIconsAvoidWidgets && ShellState.desktopIconsSnapGrid) {
                    desktopWin.snapAllIconsToGrid();
                } else {
                    desktopWin.syncModel();
                }
            }
            function onDesktopIconScaleChanged() {
                desktopWin.rescaleGridSlots();
            }
            function onReadyChanged() { if (ShellState.ready) desktopWin.syncModel(); }
        }
        Component.onCompleted: syncModel()

        // Rubber-band selection state (wiggly spring matching ScreenshotOverlay)
        property bool selecting: false
        property real selStartX: 0
        property real selStartY: 0
        property real selX: 0
        property real selY: 0
        property real selW: 0
        property real selH: 0
        property real visX: selX
        property real visY: selY
        property real visW: selW
        property real visH: selH
        property bool selSpringEnabled: false

        Behavior on visX { enabled: desktopWin.selSpringEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
        Behavior on visY { enabled: desktopWin.selSpringEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
        Behavior on visW { enabled: desktopWin.selSpringEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
        Behavior on visH { enabled: desktopWin.selSpringEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }

        // Background mouse area for drag-to-select & right-click
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton

            onPressed: mouse => {
                if (root.menuOpen) root.closeContextMenu();
                if (mouse.button === Qt.RightButton) {
                    root.selectedNames = [];
                    root.openContextMenu(null, mouse.x, mouse.y);
                    return;
                }
                if (!ShellState.desktopIconsVisible) return;
                desktopWin.selSpringEnabled = false;
                desktopWin.selStartX = mouse.x;
                desktopWin.selStartY = mouse.y;
                desktopWin.selX = mouse.x;
                desktopWin.selY = mouse.y;
                desktopWin.selW = 0;
                desktopWin.selH = 0;
                desktopWin.selecting = true;
                desktopWin.selSpringEnabled = true;
                if (!(mouse.modifiers & Qt.ControlModifier)) {
                    root.selectedNames = [];
                }
            }

            onPositionChanged: mouse => {
                if (!desktopWin.selecting) return;
                const x1 = Math.min(desktopWin.selStartX, mouse.x);
                const y1 = Math.min(desktopWin.selStartY, mouse.y);
                const x2 = Math.max(desktopWin.selStartX, mouse.x);
                const y2 = Math.max(desktopWin.selStartY, mouse.y);
                desktopWin.selX = x1;
                desktopWin.selY = y1;
                desktopWin.selW = x2 - x1;
                desktopWin.selH = y2 - y1;

                if (desktopWin.selW > 4 || desktopWin.selH > 4) {
                    const hits = [];
                    for (let i = 0; i < iconModel.count; i++) {
                        const row = iconModel.get(i);
                        const rx = row.ix;
                        const ry = row.iy;
                        if (rx < x2 && rx + root.cellW > x1 && ry < y2 && ry + root.cellH > y1) {
                            hits.push(row.name);
                        }
                    }
                    root.selectedNames = hits;
                }
            }

            onReleased: {
                desktopWin.selecting = false;
            }
        }

        // Wiggly rubber-band selection box
        Rectangle {
            visible: desktopWin.selecting && (desktopWin.visW > 2 || desktopWin.visH > 2)
            x: desktopWin.visX
            y: desktopWin.visY
            width: desktopWin.visW
            height: desktopWin.visH
            radius: 12
            color: Theme.alpha(Theme.primary, 0.16)
            border.width: 1.5
            border.color: Theme.primary
        }

        // Overflow indicator tile (styled like a normal desktop icon; clicking opens overflow list)
        Rectangle {
            visible: ShellState.desktopIconsVisible && desktopWin.overflowCount > 0
            x: desktopWin.overflowX
            y: desktopWin.overflowY
            width: root.cellW
            height: root.cellH
            z: 5
            radius: Theme.radiusMedium
            color: ovM.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.52) : "transparent"
            scale: ovM.pressed ? 0.94 : 1.0
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

            Column {
                anchors.fill: parent
                anchors.margins: 6
                spacing: 5

                Item {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: root.imgSize
                    height: root.imgSize

                    Text {
                        anchors.centerIn: parent
                        text: "󰉋"
                        color: Theme.primary
                        font.family: Theme.fontMono
                        font.pixelSize: Math.round(38 * root.iconScale)
                    }

                    Rectangle {
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        height: Math.max(15, Math.round(16 * root.iconScale))
                        width: ovBadgeTxt.implicitWidth + 8
                        radius: height / 2
                        color: Theme.primaryContainer
                        Text {
                            id: ovBadgeTxt
                            anchors.centerIn: parent
                            text: "+" + desktopWin.overflowCount
                            color: Theme.fgPrimaryContainer
                            font.family: Theme.fontSans
                            font.pixelSize: Math.max(9, Math.round(10 * root.iconScale))
                            font.weight: Font.Bold
                        }
                    }
                }

                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: "+" + desktopWin.overflowCount + " more"
                    wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    color: "#FFFFFF"
                    font.family: Theme.fontSans
                    font.pixelSize: root.labelSize
                    font.weight: Font.Medium
                    topPadding: 1
                    bottomPadding: 3
                    layer.enabled: true
                    layer.effect: labelShadowEffect
                }
            }

            MouseArea {
                id: ovM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    if (root.overflowOpen) root.closeOverflowMenu();
                    else root.openOverflowMenu();
                }
            }
        }

        // Desktop Icons
        Repeater {
            id: iconRepeater
            model: ShellState.desktopIconsVisible ? iconModel : []

            delegate: DesktopIconTile {
                iconsLayer: root
                win: desktopWin
                repeater: iconRepeater
                shadowEffect: labelShadowEffect
            }
        }

        DesktopDropArea {
            iconsLayer: root
            win: desktopWin
            repeater: iconRepeater
            liftHideTimer: liftHideOverlapTimer
        }

        DesktopDragOverlays {
            iconsLayer: root
            win: desktopWin
            shadowEffect: labelShadowEffect
        }
    }

    DesktopIconsContextMenu {
        iconsLayer: root
    }

    DesktopOverflowPopup {
        iconsLayer: root
        win: desktopWin
        desktopIconModel: iconModel
    }
}
