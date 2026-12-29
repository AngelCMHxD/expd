import QtQuick
import Expressive 1.0
import "../../theme"

LayerWindow {
    id: editWin
    signal doneRequested()

    property bool active: false
    readonly property var widgetsList: (Core.config && Core.config.desktopWidgets) ? Core.config.desktopWidgets : []

    readonly property var builtInWidgetCatalog: [
        { type: "clock",         label: "Clock & Actions",  icon: "󰥔" },
        { type: "clock_digital", label: "Digital Clock",    icon: "󰔟" },
        { type: "clock_analog",  label: "Analog Clock",     icon: "󰅐" },
        { type: "calendar",      label: "Calendar",         icon: "󰃭" },
        { type: "agenda",        label: "Today's Agenda",   icon: "󰃮" },
        { type: "mediacard",     label: "Stylized Media",   icon: "󰎈" },
        { type: "media",         label: "Now Playing",      icon: "󰎆" },
        { type: "sysmon",        label: "System Monitor",   icon: "󰘚" },
        { type: "storage",       label: "Storage & RAM",    icon: "󰋊" },
        { type: "battery",       label: "Battery & Power",  icon: "󰁹" },
        { type: "quicktoggles",  label: "Quick Toggles",    icon: "󰒓" },
        { type: "audio",         label: "Volume",           icon: "󰕾" },
        { type: "notifications", label: "Notifications",    icon: "󰂚" }
    ]

    readonly property var widgetCatalog: {
        const out = builtInWidgetCatalog.slice();
        const items = (Core.plugins && Core.plugins.items) ? Core.plugins.items : null;
        if (!items) return out;
        for (const pid in items) {
            const rec = items[pid];
            if (!rec || rec.status !== "ok" || !rec.widgetSlots) continue;
            const rawIcon = String(rec.icon || "");
            const glyphIcon = (rawIcon.length > 0 && !rawIcon.startsWith("file://")) ? rawIcon : "󰏗";
            for (let i = 0; i < rec.widgetSlots.length; i++) {
                const ws = rec.widgetSlots[i];
                out.push({
                    type: "plugin:" + pid + ":" + String(ws.id || ""),
                    label: String(ws.name || ws.id || pid),
                    icon: glyphIcon
                });
            }
        }
        return out;
    }

    layerVisible: active
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    exclusiveZone: 0
    layer: "overlay"
    keyboardFocus: active ? "ondemand" : "none"
    scope: "expressive-widget-editor"

    property string selectedUid: widgetsList.length > 0 ? String(widgetsList[0].uid) : ""
    property string justAddedUid: ""
    property int addTypeIdx: 0
    property bool typeMenuOpen: false
    property bool gridMenuOpen: false
    property bool showGrid: true
    property int gridSize: 16

    readonly property int selectedIdx: {
        for (let i = 0; i < widgetsList.length; i++) {
            if (String(widgetsList[i].uid) === selectedUid) return i;
        }
        return -1;
    }
    readonly property var selectedWidget: selectedIdx >= 0 ? widgetsList[selectedIdx] : null

    function widgetSize(wType) {
        const s = String(wType || "");
        if (s.startsWith("plugin:")) {
            const parts = s.slice(7).split(":");
            if (parts.length === 2) {
                const items = (Core.plugins && Core.plugins.items) ? Core.plugins.items : null;
                const rec = items ? items[parts[0]] : null;
                if (rec && rec.widgetSlots) {
                    for (let i = 0; i < rec.widgetSlots.length; i++) {
                        const ws = rec.widgetSlots[i];
                        if (String(ws.id || "") === parts[1]) {
                            return {
                                w: Math.max(80, Number(ws.width || 244)),
                                h: Math.max(60, Number(ws.height || 136))
                            };
                        }
                    }
                }
            }
            return { w: 244, h: 136 };
        }
        const w = (wType === "mediacard") ? 340
            : ((wType === "notifications" || wType === "quicktoggles") ? 286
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

    function snapVal(v) {
        return showGrid ? Math.round(v / gridSize) * gridSize : Math.round(v);
    }

    function cloneList() {
        const out = [];
        for (let i = 0; i < widgetsList.length; i++) {
            const w = widgetsList[i];
            out.push({ uid: String(w.uid), type: String(w.type), x: Number(w.x || 24), y: Number(w.y || 52) });
        }
        return out;
    }

    function saveList(list) {
        Core.dispatch("config.set", { desktopWidgets: list });
    }

    function addWidget(wType) {
        const list = cloneList();
        const uid = "w-" + Date.now() + "-" + Math.floor(Math.random() * 1000);
        const offset = (list.length % 6) * 24;
        const nx = snapVal(Math.min(Math.max(24, width - 280), 48 + offset));
        const ny = snapVal(Math.min(Math.max(64, height - 200), 68 + offset));
        list.push({ uid: uid, type: wType, x: nx, y: ny });
        justAddedUid = uid;
        selectedUid = uid;
        saveList(list);
    }

    function duplicateSelected() {
        const src = selectedWidget;
        if (!src) return;
        const list = cloneList();
        const uid = "w-" + Date.now() + "-" + Math.floor(Math.random() * 1000);
        const sz = widgetSize(String(src.type));
        const nx = Math.min(Math.max(0, width - sz.w), snapVal(Number(src.x || 24) + 24));
        const ny = Math.min(Math.max(0, height - sz.h), snapVal(Number(src.y || 52) + 24));
        list.push({ uid: uid, type: String(src.type), x: nx, y: ny });
        justAddedUid = uid;
        selectedUid = uid;
        saveList(list);
    }

    function moveWidget(uid, x, y) {
        const list = cloneList();
        for (let i = 0; i < list.length; i++) {
            if (list[i].uid === uid) {
                list[i].x = Math.round(x);
                list[i].y = Math.round(y);
                saveList(list);
                return;
            }
        }
    }

    function reorderWidget(fromIdx, toIdx) {
        const list = cloneList();
        if (fromIdx < 0 || fromIdx >= list.length || toIdx < 0 || toIdx >= list.length) return;
        const item = list.splice(fromIdx, 1)[0];
        list.splice(toIdx, 0, item);
        saveList(list);
    }

    function removeWidget(uid) {
        const list = cloneList().filter(w => w.uid !== uid);
        saveList(list);
        if (selectedUid === uid) {
            selectedUid = list.length > 0 ? list[0].uid : "";
        }
    }

    function centerSelectedH() {
        if (!selectedWidget) return;
        const sz = widgetSize(String(selectedWidget.type));
        const cx = snapVal((width - sz.w) / 2);
        moveWidget(selectedUid, cx, Number(selectedWidget.y || 52));
    }

    function centerSelectedV() {
        if (!selectedWidget) return;
        const sz = widgetSize(String(selectedWidget.type));
        const cy = snapVal((height - sz.h) / 2);
        moveWidget(selectedUid, Number(selectedWidget.x || 24), cy);
    }

    ListModel { id: editWidgetsModel }

    function syncEditModel() {
        const list = widgetsList || [];
        const nextUids = {};
        for (let i = 0; i < list.length; i++) nextUids[String(list[i].uid)] = true;
        for (let i = editWidgetsModel.count - 1; i >= 0; i--) {
            if (!nextUids[editWidgetsModel.get(i).uid]) {
                editWidgetsModel.remove(i);
            }
        }
        for (let target = 0; target < list.length; target++) {
            const w = list[target];
            const wUid = String(w.uid);
            const wx = Number(w.x || 24);
            const wy = Number(w.y || 52);
            let cur = -1;
            for (let j = target; j < editWidgetsModel.count; j++) {
                if (editWidgetsModel.get(j).uid === wUid) { cur = j; break; }
            }
            if (cur === -1) {
                editWidgetsModel.insert(target, { uid: wUid, type: String(w.type), wx: wx, wy: wy });
            } else {
                if (cur !== target) editWidgetsModel.move(cur, target, 1);
                const row = editWidgetsModel.get(target);
                if (row.wx !== wx) editWidgetsModel.setProperty(target, "wx", wx);
                if (row.wy !== wy) editWidgetsModel.setProperty(target, "wy", wy);
            }
        }
    }

    onActiveChanged: {
        if (active) {
            typeMenuOpen = false;
            gridMenuOpen = false;
            syncEditModel();
            if (selectedIdx === -1 && widgetsList.length > 0) {
                selectedUid = String(widgetsList[0].uid);
            }
        }
    }

    onWidgetsListChanged: if (active) syncEditModel()

    Rectangle {
        id: backdrop
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.22)
        focus: editWin.active
        Keys.onEscapePressed: editWin.doneRequested()

        MouseArea {
            anchors.fill: parent
            onClicked: {
                editWin.typeMenuOpen = false;
                editWin.gridMenuOpen = false;
                editWin.selectedUid = "";
            }
        }
    }

    Canvas {
        id: gridCanvas
        anchors.fill: parent
        visible: editWin.showGrid
        property int gSize: editWin.gridSize
        property color lineCol: Theme.alpha(Theme.primary, 0.14)
        property color centerCol: Theme.alpha(Theme.primary, 0.48)

        onGSizeChanged: requestPaint()
        onLineColChanged: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onVisibleChanged: if (visible) requestPaint()

        onPaint: {
            const ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);
            const step = Math.max(8, gSize);

            ctx.strokeStyle = lineCol;
            ctx.lineWidth = 1;
            ctx.beginPath();
            for (let x = step; x < width; x += step) {
                ctx.moveTo(x + 0.5, 0);
                ctx.lineTo(x + 0.5, height);
            }
            for (let y = step; y < height; y += step) {
                ctx.moveTo(0, y + 0.5);
                ctx.lineTo(width, y + 0.5);
            }
            ctx.stroke();

            ctx.strokeStyle = centerCol;
            ctx.lineWidth = 1.2;
            ctx.beginPath();
            ctx.moveTo(Math.round(width / 2) + 0.5, 0);
            ctx.lineTo(Math.round(width / 2) + 0.5, height);
            ctx.moveTo(0, Math.round(height / 2) + 0.5);
            ctx.lineTo(width, Math.round(height / 2) + 0.5);
            ctx.stroke();
        }
    }

    Repeater {
        id: editRepeater
        model: editWidgetsModel

        delegate: Item {
            id: dragBox
            required property string uid
            required property string type
            required property real wx
            required property real wy
            required property int index
            readonly property var modelData: ({ uid: uid, type: type, x: wx, y: wy })
            readonly property bool isSel: uid === editWin.selectedUid
            property bool closing: false
            x: wx
            y: wy
            width: editBody.width
            height: editBody.height
            z: index

            Behavior on x { enabled: !boxDrag.isDragging && editWin.active; SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on y { enabled: !boxDrag.isDragging && editWin.active; SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }

            function animateOutAndRemove() {
                if (closing) return;
                closing = true;
                delOutAnim.restart();
            }

            SequentialAnimation {
                id: delOutAnim
                ParallelAnimation {
                    NumberAnimation { target: editBody; property: "opacity"; to: 0.0; duration: 130; easing.type: Easing.OutQuad }
                    NumberAnimation { target: editBody; property: "scale"; to: 0.80; duration: 140; easing.type: Easing.InCubic }
                }
                ScriptAction {
                    script: editWin.removeWidget(dragBox.uid)
                }
            }

            WidgetBody {
                id: editBody
                widgetData: dragBox.modelData
                editMode: true
                selected: dragBox.isSel
                readonly property bool isNew: dragBox.uid === editWin.justAddedUid
                opacity: isNew ? 0.0 : 1.0
                scale: isNew ? 0.82 : 0.97
                Component.onCompleted: {
                    if (isNew) editWin.justAddedUid = "";
                    opacity = 1.0;
                    scale = 1.0;
                }
                Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutQuad } }
                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            }

            MouseArea {
                id: boxDrag
                anchors.fill: parent
                property bool isDragging: false
                property real pressX: 0
                property real pressY: 0
                property real startBoxX: 0
                property real startBoxY: 0

                cursorShape: isDragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                acceptedButtons: Qt.LeftButton | Qt.RightButton

                onPressed: mouse => {
                    if (mouse.button === Qt.RightButton) {
                        editWin.doneRequested();
                        return;
                    }
                    editWin.selectedUid = dragBox.uid;
                    editWin.typeMenuOpen = false;
                    editWin.gridMenuOpen = false;
                    const pt = mapToItem(backdrop, mouse.x, mouse.y);
                    pressX = pt.x;
                    pressY = pt.y;
                    startBoxX = dragBox.x;
                    startBoxY = dragBox.y;
                    isDragging = true;
                }
                onPositionChanged: mouse => {
                    if (!isDragging) return;
                    const pt = mapToItem(backdrop, mouse.x, mouse.y);
                    const maxX = Math.max(24, editWin.width - dragBox.width);
                    const maxY = Math.max(52, editWin.height - dragBox.height);
                    dragBox.x = Math.max(0, Math.min(maxX, editWin.snapVal(startBoxX + (pt.x - pressX))));
                    dragBox.y = Math.max(0, Math.min(maxY, editWin.snapVal(startBoxY + (pt.y - pressY))));
                }
                onReleased: {
                    if (!isDragging) return;
                    editWin.moveWidget(dragBox.uid, dragBox.x, dragBox.y);
                    isDragging = false;
                }
            }
        }
    }

    DesktopWidgetToolbar {
        editor: editWin
        widgetsRepeater: editRepeater
    }
}
