import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

// Android 17 Quick Settings tile editor:
// - 4-column active tile grid inside a primary-outlined container
// - Click to select (crisp primary border + right-edge pill resize handle)
// - Drag handle to resize between 1x1 (compact icon) and 2x1 (wide icon + label)
// - Drag tile body to reorder with live spring-animated reflow
// - Undo button + Remove primary pill in header
// - Grouped available-tiles tray below with "+" badges to add removed tiles
Item {
    id: editRoot

    required property var qs
    signal requestBack()

    readonly property var pluginQsTiles: {
        const out = [];
        const items = (Core.plugins && Core.plugins.items) ? Core.plugins.items : null;
        if (!items) return out;
        const pids = Object.keys(items).sort();
        for (let i = 0; i < pids.length; i++) {
            const p = items[pids[i]];
            if (!p || p.status !== "ok" || !p.qsTiles) continue;
            for (let j = 0; j < p.qsTiles.length; j++) {
                const t = p.qsTiles[j];
                if (!t || !t.id) continue;
                out.push({
                    id: "plugin:" + p.id + ":" + String(t.id),
                    label: String(t.name || p.name || t.id),
                    icon: "plugin"
                });
            }
        }
        return out;
    }

    readonly property var tileMeta: {
        const m = {
            wifi:       { label: "Wi-Fi",          icon: "wifi",         group: "Connectivity" },
            bluetooth:  { label: "Bluetooth",      icon: "bluetooth",    group: "Connectivity" },
            audio:      { label: "Sound",          icon: "volume",       group: "Sound & Media" },
            mic:        { label: "Microphone",     icon: "mic",          group: "Sound & Media" },
            visualizer: { label: "Visualizer",     icon: "visualizer",   group: "Sound & Media" },
            sounds:     { label: "Shell Sounds",   icon: "sounds",       group: "Sound & Media" },
            theme:      { label: "Theme",          icon: "themeSwitch",  group: "System & Power" },
            nightlight: { label: "Night Light",    icon: "moon",         group: "System & Power" },
            dnd:        { label: "Do Not Disturb", icon: "bell",         group: "System & Power" },
            gamemode:   { label: "Game Mode",      icon: "gamemode",     group: "System & Power" },
            screenshot: { label: "Screen capture", icon: "screenshot",   group: "System & Power" },
            ppd:        { label: "Power",          icon: "powerProfile", group: "System & Power" }
        };
        for (let i = 0; i < pluginQsTiles.length; i++) {
            const pt = pluginQsTiles[i];
            m[pt.id] = { label: pt.label, icon: pt.icon, group: "Plugins" };
        }
        return m;
    }

    readonly property var groups: {
        const sysIds = ["theme", "nightlight", "dnd", "gamemode"];
        if (qs.featureScreenshots) sysIds.push("screenshot");
        if (qs.hasPowerProfiles) sysIds.push("ppd");
        const g = [
            { name: "Connectivity",   icon: "wifi",   ids: ["wifi", "bluetooth"] },
            { name: "Sound & Media",  icon: "volume", ids: ["audio", "mic", "visualizer", "sounds"] },
            { name: "System & Power", icon: "settings", ids: sysIds }
        ];
        if (pluginQsTiles.length > 0) {
            const pids = [];
            for (let i = 0; i < pluginQsTiles.length; i++) pids.push(pluginQsTiles[i].id);
            g.push({ name: "Plugins", icon: "plugin", ids: pids });
        }
        return g;
    }

    property var activeTiles: []
    property var tileSpans: ({})
    property string selectedId: ""
    property var undoStack: []

    // Grid geometry constants
    readonly property int cols: 4
    readonly property real gridGap: 8
    readonly property real rowH: 58
    readonly property real gridPad: 10
    readonly property real gridInnerW: Math.max(120, activeBox.width - gridPad * 2)
    readonly property real colW: (gridInnerW - gridGap * (cols - 1)) / cols

    readonly property var allTileIds: {
        const list = ["wifi", "bluetooth", "audio", "mic", "visualizer", "sounds", "theme", "nightlight", "dnd", "gamemode", "screenshot", "ppd"];
        for (let i = 0; i < pluginQsTiles.length; i++) list.push(pluginQsTiles[i].id);
        return list;
    }

    // Drag state (in fixed gridArea coordinates to avoid feedback loops)
    property string draggingId: ""
    property real dragStartPx: 0
    property real dragStartPy: 0
    property real dragGrabOffsetX: 0
    property real dragGrabOffsetY: 0
    property real dragPointerX: 0
    property real dragPointerY: 0
    property bool didDragMove: false
    property double lastSwapMs: 0
    property string resizingId: ""
    property real resizeStartX: 0
    property int resizeStartSpan: 2

    implicitHeight: editCol.implicitHeight

    function loadFromConfig() {
        const rawTiles = (Core.config && Core.config.qsTiles && Core.config.qsTiles.length !== undefined)
            ? Core.config.qsTiles
            : ["wifi", "bluetooth", "mic", "theme", "dnd", "ppd", "screenshot", "audio", "visualizer"];
        const outTiles = [];
        for (let i = 0; i < rawTiles.length; i++) {
            const id = String(rawTiles[i]);
            if (tileMeta[id] && outTiles.indexOf(id) === -1) outTiles.push(id);
        }
        const rawSpans = (Core.config && Core.config.qsTileSpans) ? Core.config.qsTileSpans : ({});
        const outSpans = {};
        const allIds = Object.keys(tileMeta);
        for (let i = 0; i < allIds.length; i++) {
            const id = allIds[i];
            outSpans[id] = Number(rawSpans[id] || 2) <= 1 ? 1 : 2;
        }
        activeTiles = outTiles;
        tileSpans = outSpans;
        if (selectedId.length === 0 && outTiles.length > 0) {
            selectedId = outTiles[0];
        } else if (selectedId.length > 0 && outTiles.indexOf(selectedId) === -1) {
            selectedId = outTiles.length > 0 ? outTiles[0] : "";
        }
        undoStack = [];
    }

    function snapshot() {
        const spCopy = {};
        const keys = Object.keys(tileSpans);
        for (let i = 0; i < keys.length; i++) spCopy[keys[i]] = tileSpans[keys[i]];
        return { tiles: activeTiles.slice(), spans: spCopy, sel: selectedId };
    }

    function pushUndo() {
        const st = undoStack.slice();
        st.push(snapshot());
        if (st.length > 24) st.shift();
        undoStack = st;
    }

    function persist() {
        Core.dispatch("config.set", {
            qsTiles: activeTiles,
            qsTileSpans: tileSpans
        });
    }

    function undo() {
        if (undoStack.length === 0) return;
        const st = undoStack.slice();
        const prev = st.pop();
        undoStack = st;
        activeTiles = prev.tiles;
        tileSpans = prev.spans;
        selectedId = prev.sel;
        persist();
    }

    function removeSelected() {
        if (!selectedId || activeTiles.length <= 1) return;
        const idx = activeTiles.indexOf(selectedId);
        if (idx === -1) return;
        pushUndo();
        const next = activeTiles.slice();
        next.splice(idx, 1);
        activeTiles = next;
        selectedId = next.length > 0 ? next[Math.min(idx, next.length - 1)] : "";
        persist();
    }

    function addTile(id) {
        if (!tileMeta[id] || activeTiles.indexOf(id) !== -1) return;
        pushUndo();
        const next = activeTiles.slice();
        next.push(id);
        activeTiles = next;
        selectedId = id;
        persist();
    }

    function setTileSpan(id, span, recordUndo) {
        const sp = span <= 1 ? 1 : 2;
        if (Number(tileSpans[id] || 2) === sp) return;
        if (recordUndo) pushUndo();
        const copy = {};
        const keys = Object.keys(tileSpans);
        for (let i = 0; i < keys.length; i++) copy[keys[i]] = tileSpans[keys[i]];
        copy[id] = sp;
        tileSpans = copy;
        persist();
    }

    function spanOf(id) {
        return Number(tileSpans[id] || 2) <= 1 ? 1 : 2;
    }

    // Greedy 4-column row packer
    readonly property var packedLayout: {
        const map = {};
        let col = 0;
        let row = 0;
        for (let i = 0; i < activeTiles.length; i++) {
            const id = activeTiles[i];
            const sp = spanOf(id);
            if (col + sp > cols) {
                row += 1;
                col = 0;
            }
            map[id] = { id: id, col: col, row: row, span: sp, idx: i };
            col += sp;
        }
        const totalRows = activeTiles.length === 0 ? 1 : (row + 1);
        return { map: map, rows: totalRows };
    }

    function findTargetIndex(cx, cy, ignoreId) {
        // First check if pointer is directly inside another tile's slot rect
        for (let i = 0; i < activeTiles.length; i++) {
            const id = activeTiles[i];
            if (id === ignoreId) continue;
            const slot = packedLayout.map[id];
            if (!slot) continue;
            const sx = slot.col * (colW + gridGap);
            const sy = slot.row * (rowH + gridGap);
            const sw = slot.span * colW + (slot.span - 1) * gridGap;
            if (cx >= sx + 4 && cx <= sx + sw - 4 && cy >= sy + 4 && cy <= sy + rowH - 4) {
                return i;
            }
        }
        return activeTiles.indexOf(ignoreId);
    }

    function moveTileTo(id, targetIdx) {
        const curIdx = activeTiles.indexOf(id);
        if (curIdx === -1 || targetIdx === curIdx || targetIdx < 0 || targetIdx >= activeTiles.length) return;
        const next = activeTiles.slice();
        const item = next.splice(curIdx, 1)[0];
        next.splice(targetIdx, 0, item);
        activeTiles = next;
    }

    Component.onCompleted: loadFromConfig()

    ColumnLayout {
        id: editCol
        width: parent.width
        spacing: 12

        // ── Header: Back · Title · Undo · Remove ──
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.preferredWidth: 34
                Layout.preferredHeight: 34
                Layout.alignment: Qt.AlignVCenter
                radius: 17
                color: "transparent"
                Rectangle {
                    anchors.fill: parent; radius: 17
                    color: Theme.alpha(Theme.fgSurface, 0.10)
                    opacity: backM.containsMouse ? 1.0 : 0.0
                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                }
                VectorIcon { anchors.centerIn: parent; name: "arrowLeft"; iconSize: 16; color: Theme.fgSurface }
                MouseArea {
                    id: backM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: editRoot.requestBack()
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignVCenter
                spacing: 0
                Text {
                    Layout.fillWidth: true
                    text: "Edit tiles"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }
                Text {
                    Layout.fillWidth: true
                    text: "Select tiles to rearrange and resize"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    elide: Text.ElideRight
                }
            }

            // Undo button (shown once edits exist)
            Rectangle {
                visible: editRoot.undoStack.length > 0
                Layout.preferredWidth: 34
                Layout.preferredHeight: 34
                Layout.alignment: Qt.AlignVCenter
                radius: 17
                color: Theme.surfaceContainerHigh
                scale: undoM.pressed ? 0.92 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Rectangle {
                    anchors.fill: parent; radius: 17
                    color: Theme.alpha(Theme.fgSurface, 0.10)
                    opacity: undoM.containsMouse ? 1.0 : 0.0
                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                }
                Text {
                    anchors.centerIn: parent
                    text: "󰕌"
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 15
                }
                MouseArea {
                    id: undoM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: editRoot.undo()
                }
            }

            // Remove selected tile pill (pinned to the right)
            Rectangle {
                Layout.preferredHeight: 34
                Layout.preferredWidth: rmLbl.implicitWidth + 24
                Layout.alignment: Qt.AlignVCenter
                radius: 17
                readonly property bool canRemove: editRoot.selectedId.length > 0 && editRoot.activeTiles.length > 1
                color: canRemove ? Theme.primary : Theme.surfaceContainerHigh
                opacity: canRemove ? 1.0 : 0.5
                scale: rmM.pressed ? 0.94 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Text {
                    id: rmLbl
                    anchors.centerIn: parent
                    text: "Remove"
                    color: parent.canRemove ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: rmM
                    anchors.fill: parent
                    enabled: parent.canRemove
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: editRoot.removeSelected()
                }
            }
        }

        // ── Active 4-Column Tile Grid Container (primary border) ──
        Rectangle {
            id: activeBox
            Layout.fillWidth: true
            Layout.preferredHeight: editRoot.gridPad * 2
                + editRoot.packedLayout.rows * editRoot.rowH
                + Math.max(0, editRoot.packedLayout.rows - 1) * editRoot.gridGap
            radius: 24
            color: Theme.alpha(Theme.primary, 0.08)
            border.width: 1.5
            border.color: Theme.alpha(Theme.primary, 0.85)
            clip: false

            Behavior on Layout.preferredHeight {
                SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 }
            }

            Item {
                id: gridArea
                anchors.fill: parent
                anchors.margins: editRoot.gridPad

                Repeater {
                    // Stable model: delegates are never destroyed mid-drag during reorder/resize!
                    model: editRoot.allTileIds
                    delegate: Item {
                        id: tileWrap
                        required property string modelData
                        readonly property var meta: editRoot.tileMeta[modelData] || ({ label: modelData, icon: "settings" })
                        readonly property var slot: editRoot.packedLayout.map[modelData] || null
                        readonly property bool isPresent: slot !== null
                        readonly property bool isSelected: isPresent && editRoot.selectedId === modelData
                        readonly property bool isDragging: editRoot.draggingId === modelData
                        readonly property bool isResizing: editRoot.resizingId === modelData
                        readonly property bool isWide: slot ? slot.span >= 2 : true

                        readonly property real targetX: slot ? slot.col * (editRoot.colW + editRoot.gridGap) : 0
                        readonly property real targetY: slot ? slot.row * (editRoot.rowH + editRoot.gridGap) : 0
                        readonly property real targetW: slot ? (slot.span * editRoot.colW + (slot.span - 1) * editRoot.gridGap) : editRoot.colW

                        visible: isPresent
                        x: isDragging ? (editRoot.dragPointerX - editRoot.dragGrabOffsetX) : targetX
                        y: isDragging ? (editRoot.dragPointerY - editRoot.dragGrabOffsetY) : targetY
                        width: targetW
                        height: editRoot.rowH
                        z: (isDragging || isResizing) ? 30 : (isSelected ? 10 : 1)
                        scale: isDragging ? 1.04 : 1.0

                        Behavior on x {
                            enabled: !tileWrap.isDragging
                            SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 }
                        }
                        Behavior on y {
                            enabled: !tileWrap.isDragging
                            SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 }
                        }
                        Behavior on width {
                            SpringAnimation { spring: Motion.spatialSpring; damping: 0.70; epsilon: 0.4 }
                        }
                        Behavior on scale {
                            SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping }
                        }

                        // Tile pill body
                        Rectangle {
                            anchors.fill: parent
                            radius: height / 2
                            color: tileWrap.isSelected ? Theme.surfaceContainerHigh : Theme.surfaceContainer
                            border.width: tileWrap.isSelected ? 2 : 0
                            border.color: Theme.primary

                            // Clean opacity hover overlay
                            Rectangle {
                                anchors.fill: parent
                                radius: parent.radius
                                color: Theme.alpha(Theme.fgSurface, 0.07)
                                opacity: (!tileWrap.isDragging && tileMouse.containsMouse) ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                            }

                            // Compact (1x1): centered icon
                            VectorIcon {
                                visible: !tileWrap.isWide
                                anchors.centerIn: parent
                                name: tileWrap.meta.icon
                                iconSize: 18
                                color: Theme.fgSurface
                            }

                            // Wide (2x1): circular icon well + label
                            RowLayout {
                                visible: tileWrap.isWide
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 12
                                spacing: 8

                                Rectangle {
                                    Layout.preferredWidth: 38
                                    Layout.preferredHeight: 38
                                    radius: 19
                                    color: Theme.alpha(Theme.fgSurface, 0.10)
                                    VectorIcon {
                                        anchors.centerIn: parent
                                        name: tileWrap.meta.icon
                                        iconSize: 16
                                        color: Theme.fgSurface
                                    }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: tileWrap.meta.label
                                    color: Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    font.weight: Font.Medium
                                    elide: Text.ElideRight
                                }
                            }

                            // Main drag / select handler
                            MouseArea {
                                id: tileMouse
                                anchors.fill: parent
                                anchors.rightMargin: tileWrap.isSelected ? 16 : 0
                                hoverEnabled: true
                                cursorShape: tileWrap.isDragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor

                                onPressed: mouse => {
                                    editRoot.selectedId = tileWrap.modelData;
                                    const p = mapToItem(gridArea, mouse.x, mouse.y);
                                    editRoot.dragStartPx = p.x;
                                    editRoot.dragStartPy = p.y;
                                    editRoot.dragPointerX = p.x;
                                    editRoot.dragPointerY = p.y;
                                    editRoot.dragGrabOffsetX = p.x - tileWrap.targetX;
                                    editRoot.dragGrabOffsetY = p.y - tileWrap.targetY;
                                    editRoot.didDragMove = false;
                                }
                                onPositionChanged: mouse => {
                                    if (!pressed || !tileWrap.slot) return;
                                    const p = mapToItem(gridArea, mouse.x, mouse.y);
                                    editRoot.dragPointerX = p.x;
                                    editRoot.dragPointerY = p.y;
                                    if (!editRoot.didDragMove && Math.hypot(p.x - editRoot.dragStartPx, p.y - editRoot.dragStartPy) > 7) {
                                        editRoot.pushUndo();
                                        editRoot.draggingId = tileWrap.modelData;
                                        editRoot.didDragMove = true;
                                    }
                                    if (editRoot.draggingId === tileWrap.modelData) {
                                        const now = Date.now();
                                        if (now - editRoot.lastSwapMs > 120) {
                                            const tIdx = editRoot.findTargetIndex(p.x, p.y, tileWrap.modelData);
                                            if (tIdx !== tileWrap.slot.idx) {
                                                editRoot.moveTileTo(tileWrap.modelData, tIdx);
                                                editRoot.lastSwapMs = now;
                                            }
                                        }
                                    }
                                }
                                onReleased: {
                                    if (editRoot.draggingId === tileWrap.modelData) {
                                        editRoot.draggingId = "";
                                        editRoot.persist();
                                    }
                                }
                                onCanceled: {
                                    if (editRoot.draggingId === tileWrap.modelData) {
                                        editRoot.draggingId = "";
                                    }
                                }
                                onDoubleClicked: {
                                    editRoot.setTileSpan(tileWrap.modelData, tileWrap.isWide ? 1 : 2, true);
                                }
                            }
                        }

                        // A17 right-edge pill resize handle (only on selected tile)
                        Item {
                            visible: tileWrap.isSelected
                            width: 18
                            height: 36
                            anchors.right: parent.right
                            anchors.rightMargin: -9
                            anchors.verticalCenter: parent.verticalCenter
                            z: 5

                            Rectangle {
                                anchors.centerIn: parent
                                width: 6
                                height: resizeM.containsMouse || resizeM.pressed ? 22 : 16
                                radius: 3
                                color: Theme.primary
                                Behavior on height { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                            }

                            MouseArea {
                                id: resizeM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.SizeHorCursor
                                onPressed: mouse => {
                                    editRoot.resizingId = tileWrap.modelData;
                                    editRoot.resizeStartX = mapToItem(gridArea, mouse.x, mouse.y).x;
                                    editRoot.resizeStartSpan = tileWrap.slot.span;
                                }
                                onPositionChanged: mouse => {
                                    if (!pressed || editRoot.resizingId !== tileWrap.modelData) return;
                                    const gx = mapToItem(gridArea, mouse.x, mouse.y).x;
                                    const dx = gx - editRoot.resizeStartX;
                                    if (editRoot.resizeStartSpan === 1 && dx > editRoot.colW * 0.42) {
                                        editRoot.setTileSpan(tileWrap.modelData, 2, true);
                                        editRoot.resizeStartSpan = 2;
                                        editRoot.resizeStartX = gx;
                                    } else if (editRoot.resizeStartSpan === 2 && dx < -editRoot.colW * 0.42) {
                                        editRoot.setTileSpan(tileWrap.modelData, 1, true);
                                        editRoot.resizeStartSpan = 1;
                                        editRoot.resizeStartX = gx;
                                    }
                                }
                                onReleased: {
                                    editRoot.resizingId = "";
                                }
                            }
                        }
                    }
                }
            }
        }

        // ── Available Tiles Tray (grouped cards with "+" badges) ──
        Repeater {
            model: editRoot.groups
            delegate: Rectangle {
                id: grpCard
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredHeight: grpCol.implicitHeight + 24
                radius: 22
                color: Theme.alpha(Theme.surfaceContainerLow, 0.92)

                ColumnLayout {
                    id: grpCol
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 10

                    RowLayout {
                        spacing: 8
                        VectorIcon { name: grpCard.modelData.icon; iconSize: 15; color: Theme.fgSurface }
                        Text {
                            text: grpCard.modelData.name
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                    }

                    Grid {
                        Layout.fillWidth: true
                        columns: 4
                        columnSpacing: 8
                        rowSpacing: 8
                        Repeater {
                            model: grpCard.modelData.ids
                            delegate: Item {
                                id: availTile
                                required property string modelData
                                readonly property var meta: editRoot.tileMeta[modelData]
                                readonly property bool isActive: editRoot.activeTiles.indexOf(modelData) !== -1
                                width: Math.floor((grpCol.width - 24) / 4)
                                height: 74
                                opacity: isActive ? 0.34 : 1.0
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }

                                ColumnLayout {
                                    anchors.fill: parent
                                    spacing: 4

                                    Item {
                                        Layout.alignment: Qt.AlignHCenter
                                        width: 48
                                        height: 48

                                        Rectangle {
                                            anchors.fill: parent
                                            radius: availTile.isActive ? 24 : 16
                                            color: Theme.surfaceContainer
                                            scale: (!availTile.isActive && addM.pressed) ? 0.92 : 1.0
                                            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                            Behavior on radius { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }

                                            VectorIcon {
                                                anchors.centerIn: parent
                                                name: availTile.meta.icon
                                                iconSize: 18
                                                color: Theme.fgSurface
                                            }
                                        }

                                        // Primary "+" badge on removed tiles
                                        Rectangle {
                                            visible: !availTile.isActive
                                            width: 20; height: 20; radius: 10
                                            anchors.top: parent.top
                                            anchors.right: parent.right
                                            anchors.topMargin: -4
                                            anchors.rightMargin: -4
                                            color: Theme.primary
                                            Text {
                                                anchors.centerIn: parent
                                                text: "+"
                                                color: Theme.fgPrimary
                                                font.family: Theme.fontSans
                                                font.pixelSize: 13
                                                font.weight: Font.Bold
                                            }
                                        }
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        horizontalAlignment: Text.AlignHCenter
                                        text: availTile.meta.label
                                        color: availTile.isActive ? Theme.fgSurfaceVariant : Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 10
                                        elide: Text.ElideRight
                                    }
                                }

                                MouseArea {
                                    id: addM
                                    anchors.fill: parent
                                    enabled: !availTile.isActive
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: editRoot.addTile(availTile.modelData)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
