import QtQuick
import QtQuick.Layouts
import "../../theme"

// Compositor-agnostic drag-and-drop monitor arrangement canvas.
// Accepts an array of output objects with:
//   { name, config_name, logical_w, logical_h, pos_x, pos_y }
// Emits layoutSaved(positions) where positions is [{ config_name, x, y }, ...].
ColumnLayout {
    id: root
    spacing: 8

    property var outputs: []
    property bool draggingMonitor: false
    property string selectedOut: ""
    property var draftPositions: ({})

    signal layoutSaved(var positions)
    signal outputSelected(string configName)

    function _list() {
        return (outputs && outputs.length !== undefined) ? outputs : [];
    }

    function resetDraft() {
        const map = {};
        const outs = _list();
        for (let i = 0; i < outs.length; i++) {
            map[outs[i].config_name] = { x: outs[i].pos_x || 0, y: outs[i].pos_y || 0 };
        }
        draftPositions = map;
        dispCanvas.refreshBounds();
    }

    onOutputsChanged: {
        if (!draggingMonitor) resetDraft();
    }
    Component.onCompleted: resetDraft()

    function getPos(out) {
        const p = draftPositions[out.config_name];
        return p ? p : { x: out.pos_x || 0, y: out.pos_y || 0 };
    }

    function computeBounds() {
        const outs = _list();
        if (outs.length === 0) return { minX: 0, minY: 0, maxX: 1920, maxY: 1080 };
        let minX = 1e9, minY = 1e9, maxX = -1e9, maxY = -1e9;
        for (let i = 0; i < outs.length; i++) {
            const o = outs[i];
            const p = getPos(o);
            const w = o.logical_w || 1920;
            const h = o.logical_h || 1080;
            if (p.x < minX) minX = p.x;
            if (p.y < minY) minY = p.y;
            if (p.x + w > maxX) maxX = p.x + w;
            if (p.y + h > maxY) maxY = p.y + h;
        }
        return { minX: minX, minY: minY, maxX: maxX, maxY: maxY };
    }

    function snapPosition(cname, rawX, rawY, w, h) {
        const outs = _list();
        const others = [];
        for (let i = 0; i < outs.length; i++) {
            if (outs[i].config_name === cname) continue;
            const op = getPos(outs[i]);
            others.push({
                x: op.x,
                y: op.y,
                w: outs[i].logical_w || 1920,
                h: outs[i].logical_h || 1080
            });
        }
        if (others.length === 0) return { x: 0, y: 0 };

        function overlapsAny(cx, cy) {
            for (let i = 0; i < others.length; i++) {
                const o = others[i];
                if (cx < o.x + o.w && cx + w > o.x && cy < o.y + o.h && cy + h > o.y) {
                    return true;
                }
            }
            return false;
        }

        function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)); }
        function magnetAlign(val, targets) {
            for (let i = 0; i < targets.length; i++) {
                if (Math.abs(val - targets[i]) <= 70) return targets[i];
            }
            return val;
        }

        const minOverlap = 120;
        let best = null;
        let bestDist = 1e18;

        for (let i = 0; i < others.length; i++) {
            const o = others[i];
            const yMin = o.y - h + Math.min(minOverlap, h, o.h);
            const yMax = o.y + o.h - Math.min(minOverlap, h, o.h);
            const xMin = o.x - w + Math.min(minOverlap, w, o.w);
            const xMax = o.x + o.w - Math.min(minOverlap, w, o.w);

            const yAl = magnetAlign(clamp(rawY, yMin, yMax), [o.y, o.y + o.h - h, o.y + (o.h - h) / 2]);
            const xAl = magnetAlign(clamp(rawX, xMin, xMax), [o.x, o.x + o.w - w, o.x + (o.w - w) / 2]);

            const cands = [
                { x: o.x + o.w, y: yAl },
                { x: o.x - w,   y: yAl },
                { x: xAl,       y: o.y + o.h },
                { x: xAl,       y: o.y - h }
            ];

            for (let k = 0; k < cands.length; k++) {
                const c = cands[k];
                if (overlapsAny(c.x, c.y)) continue;
                const d = Math.hypot(c.x - rawX, c.y - rawY);
                if (d < bestDist) {
                    bestDist = d;
                    best = c;
                }
            }
        }
        if (!best) return { x: Math.round(rawX), y: Math.round(rawY) };
        return { x: Math.round(best.x), y: Math.round(best.y) };
    }

    function commitLayout() {
        const outs = _list();
        const payload = [];
        for (let i = 0; i < outs.length; i++) {
            const p = getPos(outs[i]);
            payload.push({ config_name: outs[i].config_name, x: p.x, y: p.y });
        }
        root.layoutSaved(payload);
    }

    Rectangle {
        id: dispCanvas
        Layout.fillWidth: true
        Layout.preferredHeight: 196
        radius: 14
        color: Theme.alpha(Theme.surface, 0.85)
        border.width: 1
        border.color: Theme.alpha(Theme.outlineVariant, 0.5)
        clip: true

        property var frozenBounds: ({ minX: 0, minY: 0, maxX: 1920, maxY: 1080 })
        property real dragZoom: root.draggingMonitor ? 0.68 : 1.0
        Behavior on dragZoom { SpringAnimation { spring: 8.5; damping: 0.80; epsilon: 0.002 } }

        function refreshBounds() {
            if (!root.draggingMonitor) {
                frozenBounds = root.computeBounds();
            }
        }
        Component.onCompleted: refreshBounds()
        Connections {
            target: root
            function onDraggingMonitorChanged() {
                if (!root.draggingMonitor) dispCanvas.refreshBounds();
            }
        }

        readonly property var bounds: frozenBounds
        readonly property real spanW: Math.max(1920, (bounds.maxX - bounds.minX) + 500)
        readonly property real spanH: Math.max(1080, (bounds.maxY - bounds.minY) + 400)
        readonly property real fitScale: Math.min((width - 36) / spanW, (height - 28) / spanH)
        readonly property real originX: width / 2 - ((bounds.minX + bounds.maxX) / 2) * fitScale
        readonly property real originY: height / 2 - ((bounds.minY + bounds.maxY) / 2) * fitScale

        Canvas {
            anchors.fill: parent
            onPaint: {
                const ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                ctx.fillStyle = "rgba(255,255,255,0.08)";
                for (let gx = 16; gx < width; gx += 20) {
                    for (let gy = 16; gy < height; gy += 20) {
                        ctx.fillRect(gx, gy, 1.5, 1.5);
                    }
                }
            }
        }

        Item {
            id: dispStage
            anchors.fill: parent
            scale: dispCanvas.dragZoom
            transformOrigin: Item.Center

            Repeater {
                model: root._list()
                delegate: Rectangle {
                    id: monTile
                    required property var modelData
                    readonly property var pos: root.getPos(modelData)
                    readonly property int lw: modelData.logical_w || 1920
                    readonly property int lh: modelData.logical_h || 1080
                    readonly property bool isSel: root.selectedOut === modelData.config_name
                    property bool dragging: false

                    x: dispCanvas.originX + pos.x * dispCanvas.fitScale
                    y: dispCanvas.originY + pos.y * dispCanvas.fitScale
                    width: Math.max(28, lw * dispCanvas.fitScale)
                    height: Math.max(18, lh * dispCanvas.fitScale)
                    radius: 10
                    z: dragging ? 20 : (isSel ? 10 : 1)
                    color: dragging
                        ? Theme.primaryContainer
                        : (isSel ? Theme.alpha(Theme.primaryContainer, 0.78) : Theme.surfaceContainerHigh)
                    border.width: (dragging || isSel) ? 2 : 1.5
                    border.color: (dragging || isSel) ? Theme.primary : Theme.outlineVariant

                    Behavior on x { enabled: !monTile.dragging && !root.draggingMonitor; SpringAnimation { spring: 9.0; damping: 0.78; epsilon: 0.4 } }
                    Behavior on y { enabled: !monTile.dragging && !root.draggingMonitor; SpringAnimation { spring: 9.0; damping: 0.78; epsilon: 0.4 } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Column {
                        anchors.centerIn: parent
                        width: parent.width - 8
                        spacing: 1
                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            elide: Text.ElideRight
                            text: modelData.name || ""
                            color: (monTile.dragging || monTile.isSel) ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.Bold
                        }
                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            elide: Text.ElideRight
                            text: monTile.lw + "×" + monTile.lh
                            color: (monTile.dragging || monTile.isSel) ? Theme.alpha(Theme.fgPrimaryContainer, 0.85) : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 9
                        }
                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            text: "(" + monTile.pos.x + ", " + monTile.pos.y + ")"
                            color: (monTile.dragging || monTile.isSel) ? Theme.alpha(Theme.fgPrimaryContainer, 0.75) : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 8
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        preventStealing: true
                        cursorShape: monTile.dragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                        property real startMouseX: 0
                        property real startMouseY: 0
                        property real startLogX: 0
                        property real startLogY: 0
                        property bool moved: false

                        onPressed: mouse => {
                            root.selectedOut = modelData.config_name;
                            root.outputSelected(modelData.config_name);
                            const pt = mapToItem(dispStage, mouse.x, mouse.y);
                            startMouseX = pt.x;
                            startMouseY = pt.y;
                            startLogX = monTile.pos.x;
                            startLogY = monTile.pos.y;
                            moved = false;
                            monTile.dragging = true;
                            root.draggingMonitor = true;
                        }
                        onPositionChanged: mouse => {
                            if (!monTile.dragging) return;
                            const pt = mapToItem(dispStage, mouse.x, mouse.y);
                            const dx = (pt.x - startMouseX) / Math.max(0.01, dispCanvas.fitScale);
                            const dy = (pt.y - startMouseY) / Math.max(0.01, dispCanvas.fitScale);
                            if (!moved && Math.hypot(pt.x - startMouseX, pt.y - startMouseY) < 3) return;
                            moved = true;
                            const snapped = root.snapPosition(
                                modelData.config_name,
                                startLogX + dx,
                                startLogY + dy,
                                monTile.lw,
                                monTile.lh
                            );
                            const nextMap = Object.assign({}, root.draftPositions);
                            nextMap[modelData.config_name] = snapped;
                            root.draftPositions = nextMap;
                        }
                        onReleased: {
                            monTile.dragging = false;
                            root.draggingMonitor = false;
                            if (moved && root._list().length > 1) {
                                root.commitLayout();
                            } else if (moved) {
                                root.resetDraft();
                            }
                        }
                        onCanceled: {
                            monTile.dragging = false;
                            root.draggingMonitor = false;
                            root.resetDraft();
                        }
                    }
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        Text {
            Layout.fillWidth: true
            text: root._list().length > 1
                ? "Drag displays to rearrange (edges snap flush)"
                : "Connect another display to rearrange multi-monitor layout"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
            elide: Text.ElideRight
        }

        Rectangle {
            visible: root._list().length > 1
            Layout.preferredWidth: alignTxt.implicitWidth + 18
            Layout.preferredHeight: 26
            radius: 13
            color: Theme.surfaceContainerHigh

            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                color: Theme.alpha(Theme.fgSurface, 0.08)
                opacity: alignM.containsMouse ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
            }

            Text {
                id: alignTxt
                anchors.centerIn: parent
                text: "Align side-by-side"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: Font.Medium
            }

            MouseArea {
                id: alignM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    const outs = root._list();
                    let curX = 0;
                    const nextMap = {};
                    for (let i = 0; i < outs.length; i++) {
                        nextMap[outs[i].config_name] = { x: curX, y: 0 };
                        curX += (outs[i].logical_w || 1920);
                    }
                    root.draftPositions = nextMap;
                    root.commitLayout();
                }
            }
        }
    }
}
