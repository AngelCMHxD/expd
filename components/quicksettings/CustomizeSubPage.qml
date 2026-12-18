import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Flickable {
    id: customizePage
    Layout.fillWidth: true
    Layout.preferredHeight: Math.min(460, custCol.implicitHeight)
    contentHeight: custCol.implicitHeight
    clip: true
    boundsBehavior: Flickable.StopAtBounds

    ColumnLayout {
        id: custCol
        width: parent.width
        spacing: 10

        readonly property var qsMeta: ({
            "wifi": { label: "Wi-Fi", icon: "󰤨" },
            "bluetooth": { label: "Bluetooth", icon: "󰂯" },
            "mic": { label: "Microphone", icon: "󰍬" },
            "widgets": { label: "Desktop widgets", icon: "󰕰" },
            "theme": { label: "Dark / Light theme", icon: "󰔎" },
            "dock": { label: "Taskbar mode", icon: "󰘔" },
            "dnd": { label: "Do Not Disturb", icon: "󰂚" },
            "ppd": { label: "Power profile", icon: "󰾅" },
            "screenshot": { label: "Screen capture", icon: "󰹑" },
            "nightlight": { label: "Night Light", icon: "󰖔" },
            "caffeine": { label: "Caffeine", icon: "󰅶" }
        })

        readonly property var barMeta: ({
            "media": { label: "Live media pill", icon: "󰎆" },
            "tray": { label: "Background tray", icon: "󰀻" },
            "keyboard": { label: "Keyboard layout", icon: "󰌌" },
            "notifications": { label: "Notification bell", icon: "󰂚" },
            "status": { label: "Status cluster", icon: "󰕾" }
        })

        // Build ordered list: enabled items first (in their current order), then disabled items
        readonly property var orderedQsIds: {
            const res = ShellState.qsTiles.slice();
            for (const id of ShellState.allQsTileIds) {
                if (res.indexOf(id) === -1) res.push(id);
            }
            return res;
        }

        readonly property var orderedBarIds: {
            const res = ShellState.topBarItems.slice();
            for (const id of ShellState.allTopBarItemIds) {
                if (res.indexOf(id) === -1) res.push(id);
            }
            return res;
        }

        // Section 1: Control Center buttons
        Text {
            text: "CONTROL CENTER BUTTONS"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
            font.weight: Font.Bold
            font.letterSpacing: 0.7
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3

            Repeater {
                model: custCol.orderedQsIds

                delegate: Rectangle {
                    id: qRow
                    required property string modelData
                    required property int index
                    readonly property string tid: modelData
                    readonly property bool isOn: ShellState.isQsTileEnabled(tid)
                    readonly property int enabledIdx: ShellState.qsTiles.indexOf(tid)
                    readonly property var meta: custCol.qsMeta[tid] || { label: tid, icon: "󰒓" }
                    readonly property bool isFirst: index === 0
                    readonly property bool isLast: index === custCol.orderedQsIds.length - 1

                    Layout.fillWidth: true
                    Layout.preferredHeight: 40
                    topLeftRadius: isFirst ? 16 : 6
                    topRightRadius: isFirst ? 16 : 6
                    bottomLeftRadius: isLast ? 16 : 6
                    bottomRightRadius: isLast ? 16 : 6
                    color: Theme.surfaceContainerHigh

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 8
                        spacing: 8

                        Text {
                            text: qRow.meta.icon
                            color: qRow.isOn ? Theme.primary : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 15
                        }

                        Text {
                            Layout.fillWidth: true
                            text: qRow.meta.label
                            color: qRow.isOn ? Theme.fgSurface : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }

                        // Reorder up
                        Rectangle {
                            visible: qRow.isOn
                            Layout.preferredWidth: 24
                            Layout.preferredHeight: 24
                            radius: 12
                            color: qUpM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                            opacity: qRow.enabledIdx > 0 ? 1.0 : 0.3
                            Text { anchors.centerIn: parent; text: "󰅃"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                            MouseArea {
                                id: qUpM
                                anchors.fill: parent
                                hoverEnabled: true
                                enabled: qRow.enabledIdx > 0
                                cursorShape: Qt.PointingHandCursor
                                onClicked: ShellState.moveQsTile(qRow.tid, -1)
                            }
                        }

                        // Reorder down
                        Rectangle {
                            visible: qRow.isOn
                            Layout.preferredWidth: 24
                            Layout.preferredHeight: 24
                            radius: 12
                            color: qDnM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                            opacity: qRow.enabledIdx < ShellState.qsTiles.length - 1 ? 1.0 : 0.3
                            Text { anchors.centerIn: parent; text: "󰅀"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                            MouseArea {
                                id: qDnM
                                anchors.fill: parent
                                hoverEnabled: true
                                enabled: qRow.enabledIdx < ShellState.qsTiles.length - 1
                                cursorShape: Qt.PointingHandCursor
                                onClicked: ShellState.moveQsTile(qRow.tid, 1)
                            }
                        }

                        // Toggle switch
                        Rectangle {
                            Layout.preferredWidth: 36
                            Layout.preferredHeight: 20
                            radius: 10
                            color: qRow.isOn ? Theme.primary : Theme.surfaceContainerHighest
                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                            Rectangle {
                                width: 14
                                height: 14
                                radius: 7
                                anchors.verticalCenter: parent.verticalCenter
                                x: qRow.isOn ? 19 : 3
                                color: qRow.isOn ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: ShellState.toggleQsTile(qRow.tid)
                            }
                        }
                    }
                }
            }
        }

        // Section 2: Top Bar icons
        Text {
            Layout.topMargin: 6
            text: "TOP BAR ICONS"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
            font.weight: Font.Bold
            font.letterSpacing: 0.7
        }

        ColumnLayout {
            id: barDragCol
            Layout.fillWidth: true
            spacing: 3
            property bool isDragging: false

            ListModel { id: barOrderModel }

            function syncBarOrderModel() {
                if (isDragging) return;
                const ord = ShellState.topBarOrder || [];
                if (barOrderModel.count === ord.length) {
                    let same = true;
                    for (let i = 0; i < ord.length; i++) {
                        if (barOrderModel.get(i).bid !== ord[i]) { same = false; break; }
                    }
                    if (same) return;
                }
                barOrderModel.clear();
                for (let i = 0; i < ord.length; i++) {
                    barOrderModel.append({ bid: ord[i] });
                }
            }

            Component.onCompleted: syncBarOrderModel()
            Connections {
                target: ShellState
                function onTopBarOrderChanged() { barDragCol.syncBarOrderModel(); }
            }

            Repeater {
                model: barOrderModel

                delegate: Rectangle {
                    id: bRow
                    required property string bid
                    required property int index
                    readonly property bool isOn: ShellState.isTopBarItemEnabled(bid)
                    readonly property var meta: custCol.barMeta[bid] || { label: bid, icon: "󰒓" }
                    readonly property bool isFirst: index === 0
                    readonly property bool isLast: index === barOrderModel.count - 1
                    property bool dragging: false
                    property real dragStartY: 0
                    property real dragOffsetY: 0

                    Layout.fillWidth: true
                    Layout.preferredHeight: 40
                    z: dragging ? 20 : 0
                    topLeftRadius: isFirst ? 16 : 6
                    topRightRadius: isFirst ? 16 : 6
                    bottomLeftRadius: isLast ? 16 : 6
                    bottomRightRadius: isLast ? 16 : 6
                    color: dragging ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    border.width: dragging ? 1.5 : 0
                    border.color: dragging ? Theme.primary : "transparent"
                    scale: dragging ? 1.03 : 1.0
                    transform: Translate { y: bRow.dragging ? bRow.dragOffsetY : 0 }
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 8

                        // 6-dot drag grip + icon + label
                        Item {
                            Layout.fillWidth: true
                            Layout.fillHeight: true

                            RowLayout {
                                anchors.fill: parent
                                spacing: 8

                                Text {
                                    text: "󰇙"
                                    color: bRow.dragging ? Theme.primary : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 16
                                }

                                Text {
                                    text: bRow.meta.icon
                                    color: bRow.isOn ? Theme.primary : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 15
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: bRow.meta.label
                                    color: bRow.isOn ? Theme.fgSurface : Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 12
                                    font.weight: Font.Medium
                                }
                            }

                            MouseArea {
                                anchors.fill: parent
                                preventStealing: true
                                cursorShape: bRow.dragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                                onPressed: mouse => {
                                    bRow.dragStartY = mapToItem(barDragCol, 0, mouse.y).y;
                                    bRow.dragOffsetY = 0;
                                    bRow.dragging = true;
                                    barDragCol.isDragging = true;
                                }
                                onPositionChanged: mouse => {
                                    if (!bRow.dragging) return;
                                    const curY = mapToItem(barDragCol, 0, mouse.y).y;
                                    const dy = curY - bRow.dragStartY;
                                    bRow.dragOffsetY = dy;
                                    const step = 43;
                                    if (dy > step * 0.6 && bRow.index < barOrderModel.count - 1) {
                                        const nextIdx = bRow.index + 1;
                                        bRow.dragStartY += step;
                                        bRow.dragOffsetY -= step;
                                        barOrderModel.move(bRow.index, nextIdx, 1);
                                        ShellState.moveTopBarItemTo(bRow.bid, nextIdx);
                                    } else if (dy < -step * 0.6 && bRow.index > 0) {
                                        const prevIdx = bRow.index - 1;
                                        bRow.dragStartY -= step;
                                        bRow.dragOffsetY += step;
                                        barOrderModel.move(bRow.index, prevIdx, 1);
                                        ShellState.moveTopBarItemTo(bRow.bid, prevIdx);
                                    }
                                }
                                onReleased: {
                                    bRow.dragging = false;
                                    bRow.dragOffsetY = 0;
                                    barDragCol.isDragging = false;
                                    barDragCol.syncBarOrderModel();
                                }
                                onCanceled: {
                                    bRow.dragging = false;
                                    bRow.dragOffsetY = 0;
                                    barDragCol.isDragging = false;
                                    barDragCol.syncBarOrderModel();
                                }
                            }
                        }

                        // Toggle switch
                        Rectangle {
                            Layout.preferredWidth: 36
                            Layout.preferredHeight: 20
                            radius: 10
                            color: bRow.isOn ? Theme.primary : Theme.surfaceContainerHighest
                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                            Rectangle {
                                width: 14
                                height: 14
                                radius: 7
                                anchors.verticalCenter: parent.verticalCenter
                                x: bRow.isOn ? 19 : 3
                                color: bRow.isOn ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: ShellState.toggleTopBarItem(bRow.bid)
                            }
                        }
                    }
                }
            }
        }
    }
}
