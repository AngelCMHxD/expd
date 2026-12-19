import Quickshell
import Quickshell.Wayland
import QtQuick
import "../../theme"
import "../../services"

PanelWindow {
    id: editWin
    required property var screenModelData
    screen: screenModelData
    visible: ShellState.desktopWidgetsVisible && ShellState.editingDesktopWidgets

    anchors { top: true; bottom: true; left: true; right: true }
    exclusiveZone: 0
    color: "transparent"

    WlrLayershell.namespace: "expressive-widget"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: visible ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

    property string selectedUid: ShellState.desktopWidgets.length > 0 ? ShellState.desktopWidgets[0].uid : ""
    property string justAddedUid: ""
    property int addTypeIdx: 0
    property bool typeMenuOpen: false
    property bool gridMenuOpen: false
    property bool showGrid: true
    property int gridSize: 16

    readonly property int selectedIdx: {
        for (let i = 0; i < ShellState.desktopWidgets.length; i++) {
            if (ShellState.desktopWidgets[i].uid === selectedUid) return i;
        }
        return -1;
    }
    readonly property var selectedWidget: selectedIdx >= 0 ? ShellState.desktopWidgets[selectedIdx] : null

    function widgetSize(wType) {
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

    function snapVal(v) {
        return showGrid ? Math.round(v / gridSize) * gridSize : Math.round(v);
    }

    onVisibleChanged: {
        if (visible) {
            typeMenuOpen = false;
            gridMenuOpen = false;
            syncEditModel();
            if (selectedIdx === -1 && ShellState.desktopWidgets.length > 0) {
                selectedUid = ShellState.desktopWidgets[0].uid;
            }
        }
    }

    ListModel { id: editWidgetsModel }

    function syncEditModel() {
        const list = ShellState.desktopWidgets || [];
        const nextUids = new Set(list.map(w => w.uid));
        for (let i = editWidgetsModel.count - 1; i >= 0; i--) {
            if (!nextUids.has(editWidgetsModel.get(i).uid)) {
                editWidgetsModel.remove(i);
            }
        }
        for (let target = 0; target < list.length; target++) {
            const w = list[target];
            let cur = -1;
            for (let j = target; j < editWidgetsModel.count; j++) {
                if (editWidgetsModel.get(j).uid === w.uid) { cur = j; break; }
            }
            if (cur === -1) {
                editWidgetsModel.insert(target, {
                    uid: w.uid,
                    type: w.type,
                    wx: Number(w.x || 24),
                    wy: Number(w.y || 52)
                });
            } else {
                if (cur !== target) editWidgetsModel.move(cur, target, 1);
                const row = editWidgetsModel.get(target);
                if (row.wx !== Number(w.x || 24)) editWidgetsModel.setProperty(target, "wx", Number(w.x || 24));
                if (row.wy !== Number(w.y || 52)) editWidgetsModel.setProperty(target, "wy", Number(w.y || 52));
            }
        }
    }

    Connections {
        target: ShellState
        function onDesktopWidgetsChanged() {
            if (editWin.visible) editWin.syncEditModel();
        }
    }

    // Subtle dim + click empty area to deselect / close dropdowns
    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.22)
        focus: editWin.visible
        Keys.onEscapePressed: ShellState.editingDesktopWidgets = false
        MouseArea {
            anchors.fill: parent
            onClicked: {
                editWin.typeMenuOpen = false;
                editWin.gridMenuOpen = false;
                editWin.selectedUid = "";
            }
        }
    }

    // Alignment Grid + Center Crosshairs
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

            // Center crosshairs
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

    // Draggable Widgets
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

            Behavior on x { enabled: !boxDrag.isDragging && editWin.visible; SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on y { enabled: !boxDrag.isDragging && editWin.visible; SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }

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
                    script: {
                        const uid = dragBox.modelData.uid;
                        ShellState.removeDesktopWidget(uid);
                        if (editWin.selectedUid === uid) {
                            editWin.selectedUid = ShellState.desktopWidgets.length > 0 ? ShellState.desktopWidgets[0].uid : "";
                        }
                    }
                }
            }

            WidgetBody {
                id: editBody
                widgetData: dragBox.modelData
                editMode: true
                selected: dragBox.isSel
                readonly property bool isNew: dragBox.modelData.uid === editWin.justAddedUid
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
                        ShellState.editingDesktopWidgets = false;
                        return;
                    }
                    editWin.selectedUid = dragBox.modelData.uid;
                    editWin.typeMenuOpen = false;
                    editWin.gridMenuOpen = false;
                    const pt = mapToItem(editWin.contentItem, mouse.x, mouse.y);
                    pressX = pt.x;
                    pressY = pt.y;
                    startBoxX = dragBox.x;
                    startBoxY = dragBox.y;
                    isDragging = true;
                }
                onPositionChanged: mouse => {
                    if (!isDragging) return;
                    const pt = mapToItem(editWin.contentItem, mouse.x, mouse.y);
                    const maxX = Math.max(24, editWin.width - dragBox.width);
                    const maxY = Math.max(52, editWin.height - dragBox.height);
                    dragBox.x = Math.max(0, Math.min(maxX, editWin.snapVal(startBoxX + (pt.x - pressX))));
                    dragBox.y = Math.max(0, Math.min(maxY, editWin.snapVal(startBoxY + (pt.y - pressY))));
                }
                onReleased: {
                    if (!isDragging) return;
                    const nx = dragBox.x;
                    const ny = dragBox.y;
                    ShellState.moveDesktopWidget(dragBox.uid, nx, ny);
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
