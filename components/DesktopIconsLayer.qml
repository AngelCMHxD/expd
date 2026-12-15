import QtQuick
import QtQuick.Effects
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "../theme"
import "../services"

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

            delegate: Item {
                id: iconDelegate
                required property string name
                required property string label
                required property string path
                required property bool isDir
                required property bool isDesktop
                required property string iconSource
                required property bool isThumb
                required property string execCmd
                required property real ix
                required property real iy
                required property bool fromOverflow
                required property real ovStartX
                required property real ovStartY
                required property int index

                readonly property bool isSel: root.selectedNames.indexOf(name) !== -1
                property alias targetX: iconBox.targetX
                property alias targetY: iconBox.targetY
                property alias dragging: iconBox.dragging
                property alias absorbed: iconBox.absorbed
                property alias smoothMove: iconBox.smoothMove
                property alias morphLanding: iconBox.morphLanding

                readonly property var snapTarget: iconBox.dragging
                    ? root.snapIconPosFree(iconBox.targetX, iconBox.targetY, [iconDelegate.name], [])
                    : ({ x: iconBox.targetX, y: iconBox.targetY })

                // Translucent snap-target ghost preview while dragging (softly dissolves as icon morphs onto it)
                Rectangle {
                    id: ghostTile
                    visible: opacity > 0.01
                    x: iconDelegate.snapTarget.x
                    y: iconDelegate.snapTarget.y
                    width: root.cellW
                    height: root.cellH
                    z: 0
                    radius: Theme.radiusMedium
                    color: Theme.alpha(Theme.primaryContainer, 0.28)
                    border.width: 1
                    border.color: Theme.alpha(Theme.primary, 0.45)
                    opacity: iconBox.dragging ? 0.42 : 0.0
                    scale: iconBox.dragging ? 0.94 : 0.88

                    Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                    Behavior on scale { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.005 } }
                    Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
                    Behavior on y { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }

                    Column {
                        anchors.fill: parent
                        anchors.margins: 6
                        spacing: 5

                        ClippingRectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: root.imgSize
                            height: root.imgSize
                            radius: iconDelegate.isThumb ? 10 : 12
                            color: iconDelegate.isThumb ? Theme.surfaceContainer : "transparent"

                            Image {
                                anchors.fill: parent
                                source: iconDelegate.iconSource
                                fillMode: iconDelegate.isThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                                asynchronous: true
                                smooth: true
                                mipmap: true
                            }
                        }

                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            text: iconDelegate.label
                            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            color: "#FFFFFF"
                            font.family: Theme.fontSans
                            font.pixelSize: root.labelSize
                            font.weight: Font.Medium
                        }
                    }
                }

                Item {
                    id: iconBox
                    readonly property string name: iconDelegate.name
                    readonly property string label: iconDelegate.label
                    readonly property string path: iconDelegate.path
                    readonly property bool isDir: iconDelegate.isDir
                    readonly property bool isDesktop: iconDelegate.isDesktop
                    readonly property string iconSource: iconDelegate.iconSource
                    readonly property bool isThumb: iconDelegate.isThumb
                    readonly property string execCmd: iconDelegate.execCmd
                    readonly property bool isSel: iconDelegate.isSel

                    property real targetX: iconDelegate.fromOverflow ? iconDelegate.ovStartX : iconDelegate.ix
                    property real targetY: iconDelegate.fromOverflow ? iconDelegate.ovStartY : iconDelegate.iy
                    property bool dragging: false
                    property bool absorbed: false
                    property bool smoothMove: iconDelegate.fromOverflow
                    property bool morphLanding: desktopWin.landActive && desktopWin.landTargetName === iconDelegate.name

                    Component.onCompleted: {
                        if (iconDelegate.fromOverflow) {
                            Qt.callLater(() => {
                                if (!iconBox.dragging) {
                                    iconBox.targetX = iconDelegate.ix;
                                    iconBox.targetY = iconDelegate.iy;
                                }
                            });
                        }
                    }

                    Connections {
                        target: iconDelegate
                        function onIxChanged() { if (!iconBox.dragging && !iconBox.morphLanding) iconBox.targetX = iconDelegate.ix; }
                        function onIyChanged() { if (!iconBox.dragging && !iconBox.morphLanding) iconBox.targetY = iconDelegate.iy; }
                    }

                    // Wiggly jelly spring on icon position (matches ScreenshotOverlay)
                    x: targetX
                    y: targetY
                    width: root.cellW
                    height: root.cellH
                    z: dragging ? 20 : (isSel ? 10 : 1)

                Behavior on x {
                    enabled: !iconBox.dragging && !iconBox.morphLanding
                    SpringAnimation {
                        id: xSpring
                        spring: iconBox.smoothMove ? 8.5 : 10.8
                        damping: iconBox.smoothMove ? 0.58 : 0.37
                        epsilon: 0.45
                        onRunningChanged: {
                            if (!running && iconBox.smoothMove && !ySpring.running) {
                                iconBox.smoothMove = false;
                            }
                        }
                    }
                }
                Behavior on y {
                    enabled: !iconBox.dragging && !iconBox.morphLanding
                    SpringAnimation {
                        id: ySpring
                        spring: iconBox.smoothMove ? 8.5 : 10.8
                        damping: iconBox.smoothMove ? 0.58 : 0.37
                        epsilon: 0.45
                        onRunningChanged: {
                            if (!running && iconBox.smoothMove && !xSpring.running) {
                                iconBox.smoothMove = false;
                            }
                        }
                    }
                }

                Rectangle {
                    id: tile
                    readonly property bool isDropTarget: root.dropFolderName === iconBox.name
                    anchors.fill: parent
                    radius: Theme.radiusMedium
                    color: isDropTarget
                        ? Theme.alpha(Theme.primaryContainer, 0.85)
                        : (iconBox.isSel
                            ? Theme.alpha(Theme.primaryContainer, 0.72)
                            : (iconM.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.52) : "transparent"))
                    border.width: (iconBox.isSel || isDropTarget) ? 1.5 : 0
                    border.color: isDropTarget ? Theme.primary : Theme.alpha(Theme.primary, 0.65)
                    opacity: (iconBox.absorbed || iconBox.dragging || iconBox.morphLanding) ? 0.0 : ((desktopWin.dragLeftDesktop && DragState.active && DragState.kind === "desktop-items" && DragState.startPositions[iconBox.name]) ? 0.45 : 1.0)
                    scale: iconBox.absorbed ? 0.42 : (isDropTarget ? 1.06 : (iconM.pressed ? 0.94 : 1.0))

                    Behavior on opacity { enabled: !iconBox.dragging && !iconBox.morphLanding; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                    Column {
                        anchors.fill: parent
                        anchors.margins: 6
                        spacing: 5

                        ClippingRectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: root.imgSize
                            height: root.imgSize
                            radius: iconBox.isThumb ? 10 : 12
                            color: iconBox.isThumb ? Theme.surfaceContainer : "transparent"

                            Image {
                                id: iconImg
                                anchors.fill: parent
                                source: iconBox.iconSource
                                fillMode: iconBox.isThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                                asynchronous: true
                                smooth: true
                                mipmap: true
                            }

                            Text {
                                anchors.centerIn: parent
                                visible: iconImg.status !== Image.Ready
                                text: iconBox.isDir ? "󰉋" : (iconBox.isDesktop ? "󰀻" : "󰈔")
                                color: Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: Math.round(28 * root.iconScale)
                            }
                        }

                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            text: iconBox.label
                            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            color: iconBox.isSel ? Theme.fgPrimaryContainer : "#FFFFFF"
                            font.family: Theme.fontSans
                            font.pixelSize: root.labelSize
                            font.weight: iconBox.isSel ? Font.DemiBold : Font.Medium
                            topPadding: 1
                            bottomPadding: 3
                            layer.enabled: !iconBox.isSel
                            layer.effect: labelShadowEffect
                        }
                    }

                    MouseArea {
                        id: iconM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: iconBox.dragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor
                        acceptedButtons: Qt.LeftButton | Qt.RightButton

                        property real pressX: 0
                        property real pressY: 0
                        property var startPositions: ({})
                        property bool moved: false

                        onPressed: mouse => {
                            if (root.menuOpen) root.closeContextMenu();
                            const pt = mapToItem(desktopWin.contentItem, mouse.x, mouse.y);
                            pressX = pt.x;
                            pressY = pt.y;
                            moved = false;

                            if (mouse.button === Qt.RightButton) {
                                if (!root.isSelected(iconBox.name)) {
                                    root.selectedNames = [iconBox.name];
                                }
                                root.openContextMenu({
                                    name: iconBox.name,
                                    label: iconBox.label,
                                    path: iconBox.path,
                                    isDir: iconBox.isDir,
                                    isDesktop: iconBox.isDesktop,
                                    execCmd: iconBox.execCmd
                                }, pt.x, pt.y);
                                return;
                            }

                            if (mouse.modifiers & Qt.ControlModifier) {
                                if (root.isSelected(iconBox.name)) {
                                    root.selectedNames = root.selectedNames.filter(n => n !== iconBox.name);
                                } else {
                                    root.selectedNames = [...root.selectedNames, iconBox.name];
                                }
                            } else if (!root.isSelected(iconBox.name)) {
                                root.selectedNames = [iconBox.name];
                            }

                            // Snapshot start positions for all selected icons so multi-drag moves together
                            const snap = {};
                            let snapCount = 0;
                            for (let i = 0; i < iconRepeater.count; i++) {
                                const it = iconRepeater.itemAt(i);
                                if (it && root.isSelected(it.name)) {
                                    snap[it.name] = { x: it.targetX, y: it.targetY };
                                    snapCount++;
                                }
                            }
                            startPositions = snap;
                            desktopWin.prepareDesktopDragBadge(iconBox.name, iconBox.iconSource, iconBox.isThumb, snapCount);
                        }

                        onPositionChanged: mouse => {
                            if (!(mouse.buttons & Qt.LeftButton)) return;
                            const pt = mapToItem(desktopWin.contentItem, mouse.x, mouse.y);
                            const dx = pt.x - pressX;
                            const dy = pt.y - pressY;
                            if (!moved && Math.hypot(dx, dy) < 6) return;
                            if (!moved) {
                                moved = true;
                                desktopWin.startLiftMorph(iconBox.name, pressX, pressY, pt.x, pt.y, startPositions);
                            } else if (desktopWin.liftActive && !desktopWin.liftHandedOff) {
                                desktopWin.updateLiftCursor(pt.x, pt.y, Boolean(mouse.modifiers & Qt.ControlModifier));
                            }
                        }

                        onReleased: mouse => {
                            if (moved && desktopWin.liftActive && !desktopWin.liftHandedOff) {
                                const pt = mapToItem(desktopWin.contentItem, mouse.x, mouse.y);
                                desktopWin.finishShortLiftDrop(pt.x, pt.y, Boolean(mouse.modifiers & Qt.ControlModifier));
                            }
                            moved = false;
                        }

                        onDoubleClicked: mouse => {
                            if (mouse.button === Qt.LeftButton) {
                                DesktopIcons.openItem({
                                    path: iconBox.path,
                                    isDesktop: iconBox.isDesktop,
                                    execCmd: iconBox.execCmd
                                });
                            }
                        }
                    }
                }
                }
            }
        }

        // Fullscreen native Wayland DropArea:
        // 1. Rearrange / swap / folder-drop desktop icons with wiggly spring
        // 2. Drop apps from Launcher or Dock to create .desktop shortcuts at drop position
        // 3. Drop external files from file managers / browsers onto Desktop or Desktop folders
        DropArea {
            id: desktopDropArea
            anchors.fill: parent
            z: 35

            function isAppDrag(drag) {
                if (DragState.active && (DragState.kind === "launcher-app" || DragState.kind === "dock-pinned" || DragState.kind === "dock-running")) {
                    return true;
                }
                if (drag && drag.formats && drag.formats.indexOf("application/x-expressive-app") !== -1) {
                    return true;
                }
                return false;
            }

            function handleDesktopItemsMove(drag) {
                if (desktopWin.liftActive) {
                    liftHideOverlapTimer.stop();
                    desktopWin.liftActive = false;
                    desktopWin.liftHandedOff = false;
                }
                desktopWin.dragLeftDesktop = false;
                desktopWin.externalDropActive = false;
                const starts = DragState.startPositions || {};
                const items = DragState.desktopItems || [];
                if (items.length === 0) return;

                const leadName = items[0].name;
                const leadStart = starts[leadName] || { x: 0, y: 0 };
                const dx = (drag.x - DragState.pressOffsetX) - leadStart.x;
                const dy = (drag.y - DragState.pressOffsetY) - leadStart.y;

                const maxX = Math.max(24, desktopWin.width - root.cellW - 8);
                const maxY = Math.max(8, desktopWin.height - root.cellH - 8);
                for (let i = 0; i < iconRepeater.count; i++) {
                    const it = iconRepeater.itemAt(i);
                    if (it && starts[it.name]) {
                        it.dragging = true;
                        it.targetX = Math.max(8, Math.min(maxX, starts[it.name].x + dx));
                        it.targetY = Math.max(4, Math.min(maxY, starts[it.name].y + dy));
                    }
                }

                const folderHit = desktopWin.findFolderAt(drag.x, drag.y, starts);
                if (folderHit) {
                    root.dropFolderName = folderHit.name;
                    root.dropActionLabel = (drag.proposedAction === Qt.CopyAction) ? "Copy" : "Move";
                    root.dropTipX = folderHit.targetX + root.cellW / 2;
                    root.dropTipY = folderHit.targetY - 28;
                } else {
                    root.dropFolderName = "";
                    root.dropActionLabel = "";
                }
                drag.accepted = true;
            }

            function handleExternalOrAppMove(drag) {
                if (isAppDrag(drag)) {
                    const snapped = root.snapIconPosFree(drag.x - root.cellW / 2, drag.y - root.cellH / 2, [], []);
                    desktopWin.externalDropActive = true;
                    desktopWin.externalDropLabel = DragState.appName || DragState.appId || "Shortcut";
                    desktopWin.externalDropIcon = DragState.appIcon || "";
                    desktopWin.externalDropX = snapped.x;
                    desktopWin.externalDropY = snapped.y;
                    root.dropFolderName = "";
                    root.dropActionLabel = "";
                    drag.accepted = true;
                    return;
                }
                const paths = DragState.extractDropPaths(drag);
                if (paths.length > 0 || drag.hasUrls) {
                    const folderHit = desktopWin.findFolderAt(drag.x, drag.y, null);
                    if (folderHit) {
                        desktopWin.externalDropActive = false;
                        root.dropFolderName = folderHit.name;
                        root.dropActionLabel = (drag.proposedAction === Qt.MoveAction) ? "Move" : "Copy";
                        root.dropTipX = folderHit.targetX + root.cellW / 2;
                        root.dropTipY = folderHit.targetY - 28;
                    } else {
                        root.dropFolderName = "";
                        root.dropActionLabel = "";
                        const snapped = root.snapIconPosFree(drag.x - root.cellW / 2, drag.y - root.cellH / 2, [], []);
                        desktopWin.externalDropActive = true;
                        desktopWin.externalDropLabel = paths.length > 1 ? (paths.length + " items") : (paths.length === 1 ? (paths[0].split("/").pop() || "File") : "Drop to Desktop");
                        desktopWin.externalDropIcon = Quickshell.iconPath("text-x-generic", true) || "";
                        desktopWin.externalDropX = snapped.x;
                        desktopWin.externalDropY = snapped.y;
                    }
                    drag.accepted = true;
                    return;
                }
                drag.accepted = false;
            }

            onEntered: drag => {
                if (DragState.active && DragState.kind === "desktop-items") {
                    handleDesktopItemsMove(drag);
                } else {
                    handleExternalOrAppMove(drag);
                }
            }

            onPositionChanged: drag => {
                if (DragState.active && DragState.kind === "desktop-items") {
                    handleDesktopItemsMove(drag);
                } else {
                    handleExternalOrAppMove(drag);
                }
            }

            onExited: {
                if (desktopWin.liftActive) {
                    liftHideOverlapTimer.stop();
                    desktopWin.liftActive = false;
                    desktopWin.liftHandedOff = false;
                }
                root.dropFolderName = "";
                root.dropActionLabel = "";
                desktopWin.externalDropActive = false;
                if (DragState.active && DragState.kind === "desktop-items") {
                    desktopWin.dragLeftDesktop = true;
                    const starts = DragState.startPositions || {};
                    for (let i = 0; i < iconRepeater.count; i++) {
                        const it = iconRepeater.itemAt(i);
                        if (it && starts[it.name]) {
                            it.dragging = false;
                            it.smoothMove = true;
                            it.targetX = starts[it.name].x;
                            it.targetY = starts[it.name].y;
                        }
                    }
                }
            }

            onDropped: drop => {
                root.dropFolderName = "";
                root.dropActionLabel = "";
                desktopWin.externalDropActive = false;

                // 1. Internal desktop icon(s) drop
                if (DragState.active && DragState.kind === "desktop-items") {
                    const starts = DragState.startPositions || {};
                    const isCopy = drop.proposedAction === Qt.CopyAction;
                    if (desktopWin.completeDesktopDrop(drop.x, drop.y, isCopy, starts)) {
                        DragState.droppedInternally = true;
                        drop.accept(isCopy ? Qt.CopyAction : Qt.MoveAction);
                    }
                    return;
                }

                // 2. App dropped from Launcher or Dock -> create .desktop shortcut with symmetrical landing morph
                if (isAppDrag(drop)) {
                    const appId = DragState.appId || (typeof drop.getDataAsString === "function" ? (drop.getDataAsString("application/x-expressive-app") || "").trim() : "");
                    if (appId) {
                        const snapped = root.snapIconPosFree(drop.x - root.cellW / 2, drop.y - root.cellH / 2, [], []);
                        const createdName = DesktopIcons.createAppShortcut(appId, DragState.appName, DragState.appIcon, snapped.x, snapped.y);
                        desktopWin.startLandMorph(
                            createdName,
                            DragState.appName || appId,
                            DragState.appIcon || Umbriel.iconForAppId(appId),
                            false,
                            drop.x,
                            drop.y,
                            snapped.x,
                            snapped.y,
                            1.0,
                            false,
                            true
                        );
                        DragState.droppedInternally = true;
                        drop.accept(Qt.CopyAction);
                    }
                    return;
                }

                // 3. External file(s) dropped from file manager / browser
                const extPaths = DragState.extractDropPaths(drop);
                if (extPaths.length > 0) {
                    const isMove = drop.proposedAction === Qt.MoveAction;
                    const folderHit = desktopWin.findFolderAt(drop.x, drop.y, null);
                    if (folderHit) {
                        DesktopIcons.importExternalFiles(extPaths, folderHit.path, isMove);
                    } else {
                        const snapped = root.snapIconPosFree(drop.x - root.cellW / 2, drop.y - root.cellH / 2, [], []);
                        DesktopIcons.importExternalFiles(extPaths, DesktopIcons.desktopDir, isMove, snapped.x, snapped.y);
                    }
                    drop.accept(isMove ? Qt.MoveAction : Qt.CopyAction);
                }
            }
        }

        // Translucent snap-target ghost preview when dragging an app or external file onto the Desktop
        Rectangle {
            id: externalDropGhost
            visible: opacity > 0.01
            z: 30
            x: desktopWin.externalDropX
            y: desktopWin.externalDropY
            width: root.cellW
            height: root.cellH
            radius: Theme.radiusMedium
            color: Theme.alpha(Theme.primaryContainer, 0.42)
            border.width: 1.5
            border.color: Theme.primary
            opacity: desktopWin.externalDropActive ? 0.55 : 0.0
            scale: desktopWin.externalDropActive ? 0.94 : 1.0

            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.005 } }
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on y { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }

            Column {
                anchors.fill: parent
                anchors.margins: 6
                spacing: 5

                Image {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: root.imgSize
                    height: root.imgSize
                    source: desktopWin.externalDropIcon
                    fillMode: Image.PreserveAspectFit
                    smooth: true
                    mipmap: true
                }

                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: desktopWin.externalDropLabel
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
        }

        // True continuous lift-off morph tile: smoothly compresses & glides the full desktop tile
        // (cellW x cellH at startX, startY) into the exact 56x56 Wayland drag badge under the cursor
        // before handing off to QDrag — zero disappear, zero pop, butter-smooth short drags.
        Rectangle {
            id: liftMorphTile
            visible: desktopWin.liftActive
            z: 34
            readonly property real p: desktopWin.liftProgress
            width: root.cellW + (56 - root.cellW) * p
            height: root.cellH + (56 - root.cellH) * p
            x: desktopWin.liftStartX + ((desktopWin.liftCursorX - 28) - desktopWin.liftStartX) * p
            y: desktopWin.liftStartY + ((desktopWin.liftCursorY - 28) - desktopWin.liftStartY) * p
            radius: Theme.radiusMedium + (14 - Theme.radiusMedium) * p
            color: Qt.rgba(
                Theme.primaryContainer.r * (1 - p) + Theme.glassSurfaceHigh.r * p,
                Theme.primaryContainer.g * (1 - p) + Theme.glassSurfaceHigh.g * p,
                Theme.primaryContainer.b * (1 - p) + Theme.glassSurfaceHigh.b * p,
                0.72 * (1 - p) + Theme.glassSurfaceHigh.a * p
            )
            border.width: 1.5
            border.color: Theme.alpha(Theme.primary, 0.65 + 0.35 * p)
            clip: true

            ClippingRectangle {
                id: liftImgWrap
                readonly property real sz: root.imgSize + (38 - root.imgSize) * liftMorphTile.p
                width: sz
                height: sz
                x: (liftMorphTile.width - sz) / 2
                y: 6 + (9 - 6) * liftMorphTile.p
                radius: (desktopWin.liftIsThumb ? 10 : 12) + ((desktopWin.liftIsThumb ? 8 : 10) - (desktopWin.liftIsThumb ? 10 : 12)) * liftMorphTile.p
                color: desktopWin.liftIsThumb ? Theme.surfaceContainer : "transparent"

                Image {
                    anchors.fill: parent
                    source: desktopWin.liftIcon
                    fillMode: desktopWin.liftIsThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                    smooth: true
                    mipmap: true
                }
            }

            Text {
                x: 6
                y: liftImgWrap.y + liftImgWrap.height + 5
                width: Math.max(0, liftMorphTile.width - 12)
                horizontalAlignment: Text.AlignHCenter
                text: desktopWin.liftLabel
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                maximumLineCount: 2
                elide: Text.ElideRight
                opacity: Math.max(0.0, 1.0 - liftMorphTile.p * 2.2)
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontSans
                font.pixelSize: root.labelSize
                font.weight: Font.DemiBold
                topPadding: 1
                bottomPadding: 3
            }

            Rectangle {
                visible: desktopWin.liftItemCount > 1
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.margins: 2
                height: 18
                width: Math.max(18, liftCountTxt.implicitWidth + 8)
                radius: 9
                color: Theme.primary
                opacity: Math.max(0.0, (liftMorphTile.p - 0.35) / 0.65)
                scale: 0.6 + 0.4 * liftMorphTile.p

                Text {
                    id: liftCountTxt
                    anchors.centerIn: parent
                    text: String(desktopWin.liftItemCount)
                    color: Theme.fgPrimary
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Bold
                }
            }
        }

        // Symmetrical reverse morph tile (56x56 Wayland drag badge -> full cellW x cellH desktop tile)
        // Used for both Desktop icon drops and Launcher/Dock -> Desktop drops.
        Rectangle {
            id: landMorphTile
            visible: desktopWin.landActive
            z: 34
            readonly property real p: desktopWin.landProgress
            width: root.cellW + (56 - root.cellW) * p
            height: root.cellH + (56 - root.cellH) * p
            x: desktopWin.landToX + (desktopWin.landFromX - desktopWin.landToX) * p
            y: desktopWin.landToY + (desktopWin.landFromY - desktopWin.landToY) * p
            radius: Theme.radiusMedium + (14 - Theme.radiusMedium) * p
            color: desktopWin.landSelectedStyle
                ? Qt.rgba(
                    Theme.primaryContainer.r * (1 - p) + Theme.glassSurfaceHigh.r * p,
                    Theme.primaryContainer.g * (1 - p) + Theme.glassSurfaceHigh.g * p,
                    Theme.primaryContainer.b * (1 - p) + Theme.glassSurfaceHigh.b * p,
                    0.72 * (1 - p) + Theme.glassSurfaceHigh.a * p
                )
                : Qt.rgba(Theme.glassSurfaceHigh.r, Theme.glassSurfaceHigh.g, Theme.glassSurfaceHigh.b, Theme.glassSurfaceHigh.a * p)
            border.width: (desktopWin.landSelectedStyle || p > 0.02) ? 1.5 : 0
            border.color: desktopWin.landSelectedStyle
                ? Theme.alpha(Theme.primary, 0.65 + 0.35 * p)
                : Theme.alpha(Theme.primary, p)
            clip: true

            ClippingRectangle {
                id: landImgWrap
                readonly property real sz: root.imgSize + (38 - root.imgSize) * landMorphTile.p
                width: sz
                height: sz
                x: (landMorphTile.width - sz) / 2
                y: 6 + (9 - 6) * landMorphTile.p
                radius: (desktopWin.landIsThumb ? 10 : 12) + ((desktopWin.landIsThumb ? 8 : 10) - (desktopWin.landIsThumb ? 10 : 12)) * landMorphTile.p
                color: desktopWin.landIsThumb ? Theme.surfaceContainer : "transparent"

                Image {
                    anchors.fill: parent
                    source: desktopWin.landIcon
                    fillMode: desktopWin.landIsThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                    smooth: true
                    mipmap: true
                }
            }

            Text {
                x: 6
                y: landImgWrap.y + landImgWrap.height + 5
                width: Math.max(0, landMorphTile.width - 12)
                horizontalAlignment: Text.AlignHCenter
                text: desktopWin.landLabel
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                maximumLineCount: 2
                elide: Text.ElideRight
                opacity: Math.max(0.0, 1.0 - landMorphTile.p * 2.2)
                color: desktopWin.landSelectedStyle ? Theme.fgPrimaryContainer : "#FFFFFF"
                font.family: Theme.fontSans
                font.pixelSize: root.labelSize
                font.weight: desktopWin.landSelectedStyle ? Font.DemiBold : Font.Medium
                topPadding: 1
                bottomPadding: 3
                layer.enabled: !desktopWin.landSelectedStyle
                layer.effect: labelShadowEffect
            }
        }

        // Small "Move" / "Copy" tooltip pill when dragging over a folder
        Rectangle {
            z: 40
            visible: root.dropFolderName.length > 0 && root.dropActionLabel.length > 0
            x: Math.max(8, Math.min(desktopWin.width - width - 8, root.dropTipX - width / 2))
            y: Math.max(4, root.dropTipY)
            height: 24
            width: dropTipTxt.implicitWidth + 16
            radius: 12
            color: Theme.primary
            border.width: 1
            border.color: Theme.glassBorder

            Text {
                id: dropTipTxt
                anchors.centerIn: parent
                text: root.dropActionLabel
                color: Theme.fgPrimary
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
        }
    }

    // Animated M3E right-click context menu
    PanelWindow {
        id: ctxWin
        screen: root.modelData
        visible: root.menuWindowVisible

        anchors { top: true; bottom: true; left: true; right: true }
        exclusiveZone: 0
        color: "transparent"

        WlrLayershell.namespace: "expressive-shade"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: root.menuOpen ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

        MouseArea {
            anchors.fill: parent
            onClicked: root.closeContextMenu()
        }

        Rectangle {
            id: ctxCard
            readonly property bool openLeft: (root.menuX + width + 10) > ctxWin.width
            readonly property bool openUp: (root.menuY + height + 10) > ctxWin.height

            x: openLeft
                ? Math.max(10, root.menuX - width)
                : Math.min(ctxWin.width - width - 10, root.menuX)
            y: openUp
                ? Math.max(42, root.menuY - height)
                : Math.min(ctxWin.height - height - 10, root.menuY)
            width: 224
            height: ctxCol.implicitHeight + 12
            radius: 18
            color: Theme.glassSurfaceHigh
            border.width: 1
            border.color: Theme.glassBorder
            clip: true

            transformOrigin: openLeft
                ? (openUp ? Item.BottomRight : Item.TopRight)
                : (openUp ? Item.BottomLeft : Item.TopLeft)
            state: root.menuOpen ? "open" : "closed"
            opacity: 0.0
            scale: 0.88
            transform: Translate { id: ctxTranslate; y: ctxCard.openUp ? 8 : -8 }

            states: [
                State {
                    name: "open"
                    PropertyChanges { target: ctxCard; opacity: 1.0; scale: 1.0 }
                    PropertyChanges { target: ctxTranslate; y: 0 }
                },
                State {
                    name: "closed"
                    PropertyChanges { target: ctxCard; opacity: 0.0; scale: 0.88 }
                    PropertyChanges { target: ctxTranslate; y: ctxCard.openUp ? 8 : -8 }
                }
            ]

            transitions: [
                Transition {
                    from: "closed"; to: "open"
                    ParallelAnimation {
                        NumberAnimation { target: ctxCard; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                        SpringAnimation { target: ctxCard; property: "scale"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                        SpringAnimation { target: ctxTranslate; property: "y"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                    }
                },
                Transition {
                    from: "open"; to: "closed"
                    ParallelAnimation {
                        NumberAnimation { target: ctxCard; property: "opacity"; duration: 100; easing.type: Easing.OutQuad }
                        NumberAnimation { target: ctxCard; property: "scale"; duration: 110; easing.type: Easing.InCubic }
                        NumberAnimation { target: ctxTranslate; property: "y"; duration: 110; easing.type: Easing.InCubic }
                    }
                }
            ]

            focus: root.menuOpen
            Keys.onEscapePressed: root.closeContextMenu()

            MouseArea { anchors.fill: parent }

            Column {
                id: ctxCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 6
                spacing: 2

                Repeater {
                    model: root.menuItem ? [
                        { id: "open",    icon: "󰏌", label: root.selectedNames.length > 1 ? ("Open (" + root.selectedNames.length + ")") : "Open", danger: false, checked: false },
                        { id: "folder",  icon: "󰉋", label: "Open Desktop folder", danger: false, checked: false },
                        { id: "refresh", icon: "󰑐", label: "Refresh", danger: false, checked: false },
                        { id: "trash",   icon: "󰆴", label: root.selectedNames.length > 1 ? ("Move to Trash (" + root.selectedNames.length + ")") : "Move to Trash", danger: true, checked: false }
                    ] : [
                        { id: "folder",      icon: "󰉋", label: "Open Desktop folder", danger: false, checked: false },
                        { id: "refresh",     icon: "󰑐", label: "Refresh", danger: false, checked: false },
                        { id: "toggleIcons", icon: "󰀻", label: "Show desktop icons", danger: false, checked: ShellState.desktopIconsVisible },
                        { id: "toggleGrid",  icon: "󰋁", label: "Snap icons to grid", danger: false, checked: ShellState.desktopIconsSnapGrid },
                        { id: "editWidgets", icon: "󰖲", label: ShellState.editingDesktopWidgets ? "Done editing widgets" : "Edit desktop widgets", danger: false, checked: ShellState.editingDesktopWidgets }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        width: ctxCol.width
                        height: 36
                        radius: 12
                        color: rowM.containsMouse
                            ? (modelData.danger ? Theme.error : Theme.surfaceContainerHighest)
                            : "transparent"
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Row {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 10
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: modelData.icon
                                color: rowM.containsMouse && modelData.danger ? Theme.fgError : (modelData.danger ? Theme.error : Theme.fgSurface)
                                font.family: Theme.fontMono
                                font.pixelSize: 15
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                            }
                            Text {
                                width: parent.width - 46
                                elide: Text.ElideRight
                                anchors.verticalCenter: parent.verticalCenter
                                text: modelData.label
                                color: rowM.containsMouse && modelData.danger ? Theme.fgError : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.Medium
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                            }
                            Text {
                                visible: modelData.checked
                                anchors.verticalCenter: parent.verticalCenter
                                text: "󰄬"
                                color: Theme.primary
                                font.family: Theme.fontMono
                                font.pixelSize: 14
                            }
                        }

                        MouseArea {
                            id: rowM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                const it = root.menuItem;
                                const sel = root.selectedNames.slice();
                                root.closeContextMenu();
                                if (modelData.id === "open") {
                                    const targets = (DesktopIcons.items || []).filter(x => sel.indexOf(x.name) !== -1);
                                    for (const t of (targets.length > 0 ? targets : [it])) DesktopIcons.openItem(t);
                                } else if (modelData.id === "folder") {
                                    DesktopIcons.openDesktopFolder();
                                } else if (modelData.id === "refresh") {
                                    DesktopIcons.refresh();
                                } else if (modelData.id === "toggleIcons") {
                                    ShellState.desktopIconsVisible = !ShellState.desktopIconsVisible;
                                } else if (modelData.id === "toggleGrid") {
                                    ShellState.desktopIconsSnapGrid = !ShellState.desktopIconsSnapGrid;
                                } else if (modelData.id === "editWidgets") {
                                    if (!ShellState.desktopWidgetsVisible) ShellState.desktopWidgetsVisible = true;
                                    ShellState.editingDesktopWidgets = !ShellState.editingDesktopWidgets;
                                } else if (modelData.id === "trash") {
                                    const targets = (DesktopIcons.items || []).filter(x => sel.indexOf(x.name) !== -1);
                                    for (const t of (targets.length > 0 ? targets : [it])) DesktopIcons.trashItem(t);
                                    root.selectedNames = [];
                                }
                            }
                        }
                    }
                }
            }
        }

    }

    // Animated Overflow Files Popup (click to open, or drag any item onto the desktop)
    PanelWindow {
        id: ovWin
        screen: root.modelData
        visible: root.overflowWindowVisible

        anchors { top: true; bottom: true; left: true; right: true }
        exclusiveZone: 0
        color: "transparent"

        WlrLayershell.namespace: "expressive-shade"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: root.overflowOpen ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

        property var draggingItem: null
        property real dragGhostX: 0
        property real dragGhostY: 0

        MouseArea {
            anchors.fill: parent
            onClicked: root.closeOverflowMenu()
        }

        Rectangle {
            id: ovCard
            readonly property real targetX: Math.max(12, Math.min(ovWin.width - width - 12, desktopWin.overflowX - width + root.cellW))
            readonly property real targetY: Math.max(42, Math.min(ovWin.height - height - 12, desktopWin.overflowY - height - 8))
            x: targetX
            y: targetY
            width: 248
            height: Math.min(340, ovCol.implicitHeight + 16)
            radius: 18
            color: Theme.glassSurfaceHigh
            border.width: 1
            border.color: Theme.glassBorder
            clip: true

            transformOrigin: Item.BottomRight
            state: root.overflowOpen ? "open" : "closed"
            opacity: 0.0
            scale: 0.88
            transform: Translate { id: ovTranslate; y: 8 }

            states: [
                State {
                    name: "open"
                    PropertyChanges { target: ovCard; opacity: ovWin.draggingItem ? 0.25 : 1.0; scale: 1.0 }
                    PropertyChanges { target: ovTranslate; y: 0 }
                },
                State {
                    name: "closed"
                    PropertyChanges { target: ovCard; opacity: 0.0; scale: 0.88 }
                    PropertyChanges { target: ovTranslate; y: 8 }
                }
            ]

            transitions: [
                Transition {
                    from: "closed"; to: "open"
                    ParallelAnimation {
                        NumberAnimation { target: ovCard; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                        SpringAnimation { target: ovCard; property: "scale"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                        SpringAnimation { target: ovTranslate; property: "y"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                    }
                },
                Transition {
                    from: "open"; to: "closed"
                    ParallelAnimation {
                        NumberAnimation { target: ovCard; property: "opacity"; duration: 100; easing.type: Easing.OutQuad }
                        NumberAnimation { target: ovCard; property: "scale"; duration: 110; easing.type: Easing.InCubic }
                        NumberAnimation { target: ovTranslate; property: "y"; duration: 110; easing.type: Easing.InCubic }
                    }
                }
            ]

            focus: root.overflowOpen
            Keys.onEscapePressed: root.closeOverflowMenu()

            MouseArea { anchors.fill: parent }

            Column {
                id: ovCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 8
                spacing: 6

                Row {
                    width: parent.width
                    spacing: 6
                    Text {
                        width: parent.width - openDirBtn.width - 6
                        anchors.verticalCenter: parent.verticalCenter
                        text: desktopWin.overflowCount + " hidden on desktop"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    Rectangle {
                        id: openDirBtn
                        height: 22; width: openDirTxt.implicitWidth + 12; radius: 11
                        color: odM.containsMouse ? Theme.primary : Theme.surfaceContainerHighest
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Text { id: openDirTxt; anchors.centerIn: parent; text: "Folder"; color: odM.containsMouse ? Theme.fgPrimary : Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.Medium }
                        MouseArea { id: odM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { root.closeOverflowMenu(); DesktopIcons.openDesktopFolder(); } }
                    }
                }

                ListView {
                    id: ovListView
                    width: parent.width
                    height: Math.min(280, contentHeight)
                    clip: true
                    spacing: 3
                    model: root.overflowItems
                    interactive: false
                    boundsBehavior: Flickable.StopAtBounds

                    WheelHandler {
                        onWheel: event => {
                            const maxY = Math.max(0, ovListView.contentHeight - ovListView.height);
                            ovListView.contentY = Math.max(0, Math.min(maxY, ovListView.contentY - event.angleDelta.y * 0.6));
                        }
                    }

                    delegate: Rectangle {
                        id: ovRow
                        required property var modelData
                        width: ListView.view.width
                        height: 36
                        radius: 10
                        color: ovRowM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Row {
                            anchors.fill: parent
                            anchors.leftMargin: 8; anchors.rightMargin: 8; spacing: 8

                            Image {
                                anchors.verticalCenter: parent.verticalCenter
                                width: 22; height: 22
                                source: modelData.iconSource || ""
                                fillMode: modelData.isThumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                                smooth: true
                            }

                            Text {
                                width: parent.width - 36
                                anchors.verticalCenter: parent.verticalCenter
                                elide: Text.ElideRight
                                text: modelData.label
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.Medium
                            }
                        }

                        MouseArea {
                            id: ovRowM
                            anchors.fill: parent
                            hoverEnabled: true
                            preventStealing: true
                            cursorShape: ovWin.draggingItem === modelData ? Qt.ClosedHandCursor : Qt.PointingHandCursor
                            property real pressX: 0
                            property real pressY: 0
                            property bool moved: false

                            onPressed: mouse => {
                                const pt = mapToItem(ovWin.contentItem, mouse.x, mouse.y);
                                pressX = pt.x; pressY = pt.y;
                                moved = false;
                            }
                            onPositionChanged: mouse => {
                                if (!pressed) return;
                                const pt = mapToItem(ovWin.contentItem, mouse.x, mouse.y);
                                if (!moved && Math.hypot(pt.x - pressX, pt.y - pressY) < 6) return;
                                moved = true;
                                ovWin.draggingItem = modelData;
                                ovWin.dragGhostX = pt.x - root.cellW / 2;
                                ovWin.dragGhostY = pt.y - root.cellH / 2;
                            }
                            onReleased: mouse => {
                                if (moved && ovWin.draggingItem) {
                                    const pt = mapToItem(ovWin.contentItem, mouse.x, mouse.y);
                                    const dropX = pt.x - root.cellW / 2;
                                    const dropY = pt.y - root.cellH / 2;
                                    const item = ovWin.draggingItem;
                                    ovWin.draggingItem = null;
                                    root.closeOverflowMenu();

                                    // Place into target slot (if slot is occupied, displace that icon into overflow)
                                    const maxX = Math.max(root.gridOriginX, desktopWin.width - root.cellW - 8);
                                    const maxY = Math.max(root.gridOriginY, desktopWin.height - root.cellH - 8);
                                    let nx = Math.max(8, Math.min(maxX, Math.round(dropX)));
                                    let ny = Math.max(4, Math.min(maxY, Math.round(dropY)));
                                    if (ShellState.desktopIconsSnapGrid) {
                                        const c = Math.max(0, Math.round((nx - root.gridOriginX) / root.gridStepX));
                                        const r = Math.max(0, Math.round((ny - root.gridOriginY) / root.gridStepY));
                                        nx = Math.min(maxX, root.gridOriginX + c * root.gridStepX);
                                        ny = Math.min(maxY, root.gridOriginY + r * root.gridStepY);
                                        for (let i = 0; i < iconModel.count; i++) {
                                            const row = iconModel.get(i);
                                            if (Math.abs(row.ix - nx) < root.gridStepX * 0.5 && Math.abs(row.iy - ny) < root.gridStepY * 0.5) {
                                                ShellState.removeDesktopIconPos(row.name);
                                                if (root.displacedNames.indexOf(row.name) === -1) {
                                                    root.displacedNames = [...root.displacedNames, row.name];
                                                }
                                                break;
                                            }
                                        }
                                    }
                                    root.displacedNames = root.displacedNames.filter(n => n !== item.name);
                                    ShellState.setDesktopIconPos(item.name, nx, ny);
                                    root.selectedNames = [item.name];
                                    return;
                                }
                                ovWin.draggingItem = null;
                            }
                            onDoubleClicked: {
                                root.closeOverflowMenu();
                                DesktopIcons.openItem(modelData);
                            }
                        }
                    }
                }
            }
        }

        // Wiggly drag ghost when dragging an item out of the overflow list onto the desktop
        Rectangle {
            visible: ovWin.draggingItem !== null
            x: ovWin.dragGhostX
            y: ovWin.dragGhostY
            width: root.cellW
            height: root.cellH
            radius: Theme.radiusMedium
            color: Theme.alpha(Theme.primaryContainer, 0.72)
            border.width: 1
            border.color: Theme.primary

            Behavior on x { SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
            Behavior on y { SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }

            Column {
                anchors.fill: parent
                anchors.margins: 6
                spacing: 5
                Image {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: root.imgSize; height: root.imgSize
                    source: ovWin.draggingItem ? (ovWin.draggingItem.iconSource || "") : ""
                    fillMode: (ovWin.draggingItem && ovWin.draggingItem.isThumb) ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                    smooth: true
                }
                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    text: ovWin.draggingItem ? ovWin.draggingItem.label : ""
                    color: "#FFFFFF"
                    font.family: Theme.fontSans
                    font.pixelSize: root.labelSize
                    font.weight: Font.Medium
                }
            }
        }

    }
}
