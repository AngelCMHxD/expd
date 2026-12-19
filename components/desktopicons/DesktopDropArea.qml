import QtQuick
import Quickshell
import "../../services"

DropArea {
    id: desktopDropArea
    required property var iconsLayer
    required property var win
    required property var repeater
    required property var liftHideTimer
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
        if (desktopDropArea.win.liftActive) {
            desktopDropArea.liftHideTimer.stop();
            desktopDropArea.win.liftActive = false;
            desktopDropArea.win.liftHandedOff = false;
        }
        desktopDropArea.win.dragLeftDesktop = false;
        desktopDropArea.win.externalDropActive = false;
        const starts = DragState.startPositions || {};
        const items = DragState.desktopItems || [];
        if (items.length === 0) return;

        const leadName = items[0].name;
        const leadStart = starts[leadName] || { x: 0, y: 0 };
        const dx = (drag.x - DragState.pressOffsetX) - leadStart.x;
        const dy = (drag.y - DragState.pressOffsetY) - leadStart.y;

        const maxX = Math.max(24, desktopDropArea.win.width - desktopDropArea.iconsLayer.cellW - 8);
        const maxY = Math.max(8, desktopDropArea.win.height - desktopDropArea.iconsLayer.cellH - 8);
        for (let i = 0; i < desktopDropArea.repeater.count; i++) {
            const it = desktopDropArea.repeater.itemAt(i);
            if (it && starts[it.name]) {
                it.dragging = true;
                it.targetX = Math.max(8, Math.min(maxX, starts[it.name].x + dx));
                it.targetY = Math.max(4, Math.min(maxY, starts[it.name].y + dy));
            }
        }

        const folderHit = desktopDropArea.win.findFolderAt(drag.x, drag.y, starts);
        if (folderHit) {
            desktopDropArea.iconsLayer.dropFolderName = folderHit.name;
            desktopDropArea.iconsLayer.dropActionLabel = (drag.proposedAction === Qt.CopyAction) ? "Copy" : "Move";
            desktopDropArea.iconsLayer.dropTipX = folderHit.targetX + desktopDropArea.iconsLayer.cellW / 2;
            desktopDropArea.iconsLayer.dropTipY = folderHit.targetY - 28;
        } else {
            desktopDropArea.iconsLayer.dropFolderName = "";
            desktopDropArea.iconsLayer.dropActionLabel = "";
        }
        drag.accepted = true;
    }

    function handleExternalOrAppMove(drag) {
        if (isAppDrag(drag)) {
            const snapped = desktopDropArea.iconsLayer.snapIconPosFree(drag.x - desktopDropArea.iconsLayer.cellW / 2, drag.y - desktopDropArea.iconsLayer.cellH / 2, [], []);
            desktopDropArea.win.externalDropActive = true;
            desktopDropArea.win.externalDropLabel = DragState.appName || DragState.appId || "Shortcut";
            desktopDropArea.win.externalDropIcon = DragState.appIcon || "";
            desktopDropArea.win.externalDropX = snapped.x;
            desktopDropArea.win.externalDropY = snapped.y;
            desktopDropArea.iconsLayer.dropFolderName = "";
            desktopDropArea.iconsLayer.dropActionLabel = "";
            drag.accepted = true;
            return;
        }
        const paths = DragState.extractDropPaths(drag);
        if (paths.length > 0 || drag.hasUrls) {
            const folderHit = desktopDropArea.win.findFolderAt(drag.x, drag.y, null);
            if (folderHit) {
                desktopDropArea.win.externalDropActive = false;
                desktopDropArea.iconsLayer.dropFolderName = folderHit.name;
                desktopDropArea.iconsLayer.dropActionLabel = (drag.proposedAction === Qt.MoveAction) ? "Move" : "Copy";
                desktopDropArea.iconsLayer.dropTipX = folderHit.targetX + desktopDropArea.iconsLayer.cellW / 2;
                desktopDropArea.iconsLayer.dropTipY = folderHit.targetY - 28;
            } else {
                desktopDropArea.iconsLayer.dropFolderName = "";
                desktopDropArea.iconsLayer.dropActionLabel = "";
                const snapped = desktopDropArea.iconsLayer.snapIconPosFree(drag.x - desktopDropArea.iconsLayer.cellW / 2, drag.y - desktopDropArea.iconsLayer.cellH / 2, [], []);
                desktopDropArea.win.externalDropActive = true;
                desktopDropArea.win.externalDropLabel = paths.length > 1 ? (paths.length + " items") : (paths.length === 1 ? (paths[0].split("/").pop() || "File") : "Drop to Desktop");
                desktopDropArea.win.externalDropIcon = Quickshell.iconPath("text-x-generic", true) || "";
                desktopDropArea.win.externalDropX = snapped.x;
                desktopDropArea.win.externalDropY = snapped.y;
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
        if (desktopDropArea.win.liftActive) {
            desktopDropArea.liftHideTimer.stop();
            desktopDropArea.win.liftActive = false;
            desktopDropArea.win.liftHandedOff = false;
        }
        desktopDropArea.iconsLayer.dropFolderName = "";
        desktopDropArea.iconsLayer.dropActionLabel = "";
        desktopDropArea.win.externalDropActive = false;
        if (DragState.active && DragState.kind === "desktop-items") {
            desktopDropArea.win.dragLeftDesktop = true;
            const starts = DragState.startPositions || {};
            for (let i = 0; i < desktopDropArea.repeater.count; i++) {
                const it = desktopDropArea.repeater.itemAt(i);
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
        desktopDropArea.iconsLayer.dropFolderName = "";
        desktopDropArea.iconsLayer.dropActionLabel = "";
        desktopDropArea.win.externalDropActive = false;

        // 1. Internal desktop icon(s) drop
        if (DragState.active && DragState.kind === "desktop-items") {
            const starts = DragState.startPositions || {};
            const isCopy = drop.proposedAction === Qt.CopyAction;
            if (desktopDropArea.win.completeDesktopDrop(drop.x, drop.y, isCopy, starts)) {
                DragState.droppedInternally = true;
                drop.accept(isCopy ? Qt.CopyAction : Qt.MoveAction);
            }
            return;
        }

        // 2. App dropped from Launcher or Dock -> create .desktop shortcut with symmetrical landing morph
        if (isAppDrag(drop)) {
            const appId = DragState.appId || (typeof drop.getDataAsString === "function" ? (drop.getDataAsString("application/x-expressive-app") || "").trim() : "");
            if (appId) {
                const snapped = desktopDropArea.iconsLayer.snapIconPosFree(drop.x - desktopDropArea.iconsLayer.cellW / 2, drop.y - desktopDropArea.iconsLayer.cellH / 2, [], []);
                const createdName = DesktopIcons.createAppShortcut(appId, DragState.appName, DragState.appIcon, snapped.x, snapped.y);
                desktopDropArea.win.startLandMorph(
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
            const folderHit = desktopDropArea.win.findFolderAt(drop.x, drop.y, null);
            if (folderHit) {
                DesktopIcons.importExternalFiles(extPaths, folderHit.path, isMove);
            } else {
                const snapped = desktopDropArea.iconsLayer.snapIconPosFree(drop.x - desktopDropArea.iconsLayer.cellW / 2, drop.y - desktopDropArea.iconsLayer.cellH / 2, [], []);
                DesktopIcons.importExternalFiles(extPaths, DesktopIcons.desktopDir, isMove, snapped.x, snapped.y);
            }
            drop.accept(isMove ? Qt.MoveAction : Qt.CopyAction);
        }
    }
}
