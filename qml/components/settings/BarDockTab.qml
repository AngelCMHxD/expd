import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property string dockMode: String(cfg.dockMode || "popup")
    readonly property string dockTooltips: String(cfg.dockTooltips || "name")
    readonly property var pinnedApps: cfg.pinnedApps || []
    readonly property var topBarLeft: cfg.topBarLeft || ["clock"]
    readonly property var topBarCenter: cfg.topBarCenter || ["workspaces"]
    readonly property var topBarRight: cfg.topBarRight || ["media", "tray", "keyboard", "notifications", "status"]

    readonly property var topBarMeta: ({
        clock: { label: "Clock & Date", desc: "Time, date, and calendar toggle" },
        pss: { label: "Memory (PSS)", desc: "Shell memory footprint badge" },
        workspaces: { label: "Workspaces", desc: "Workspace dots, active apps, scratchpads" },
        media: { label: "Media pill", desc: "Active player controls and visualizer" },
        tray: { label: "System tray", desc: "StatusNotifier app icons" },
        keyboard: { label: "Keyboard layout", desc: "Shown when multiple layouts are active" },
        notifications: { label: "Notifications", desc: "Bell icon, unread badge, and DND state" },
        status: { label: "Status cluster", desc: "Audio, network, Bluetooth, and battery" }
    })

    function barSectionList(sectionId) {
        if (sectionId === "left") return topBarLeft.slice();
        if (sectionId === "center") return topBarCenter.slice();
        return topBarRight.slice();
    }

    function commitBarSections(left, center, right) {
        Core.dispatch("config.set", {
            topBarLeft: left,
            topBarCenter: center,
            topBarRight: right
        });
    }

    function moveBarItem(itemId, fromSection, toSection) {
        if (fromSection === toSection) return;
        const left = topBarLeft.filter(id => id !== itemId);
        const center = topBarCenter.filter(id => id !== itemId);
        const right = topBarRight.filter(id => id !== itemId);
        if (toSection === "left") left.push(itemId);
        else if (toSection === "center") center.push(itemId);
        else right.push(itemId);
        commitBarSections(left, center, right);
    }

    function reorderBarItem(sectionId, index, delta) {
        const left = topBarLeft.slice();
        const center = topBarCenter.slice();
        const right = topBarRight.slice();
        const target = sectionId === "left" ? left : (sectionId === "center" ? center : right);
        const nextIdx = index + delta;
        if (nextIdx < 0 || nextIdx >= target.length) return;
        const tmp = target[index];
        target[index] = target[nextIdx];
        target[nextIdx] = tmp;
        commitBarSections(left, center, right);
    }

    readonly property var allTopBarIds: ["clock", "pss", "workspaces", "media", "tray", "keyboard", "notifications", "status"]
    readonly property var hiddenTopBarItems: {
        const used = {};
        for (const id of topBarLeft) used[id] = true;
        for (const id of topBarCenter) used[id] = true;
        for (const id of topBarRight) used[id] = true;
        return allTopBarIds.filter(id => !used[id]);
    }

    function addBarItem(itemId, toSection) {
        const left = topBarLeft.filter(id => id !== itemId);
        const center = topBarCenter.filter(id => id !== itemId);
        const right = topBarRight.filter(id => id !== itemId);
        if (toSection === "left") left.push(itemId);
        else if (toSection === "center") center.push(itemId);
        else right.push(itemId);
        commitBarSections(left, center, right);
    }

    function removeBarItem(itemId) {
        const left = topBarLeft.filter(id => id !== itemId);
        const center = topBarCenter.filter(id => id !== itemId);
        const right = topBarRight.filter(id => id !== itemId);
        commitBarSections(left, center, right);
    }

    function resetBarLayout() {
        commitBarSections(
            ["clock"],
            ["workspaces"],
            ["media", "tray", "keyboard", "notifications", "status"]
        );
    }

    component SettingCard: Rectangle {
        default property alias body: col.data
        Layout.fillWidth: true
        radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1
        border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        clip: true
        Behavior on implicitHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14
            spacing: 12
        }
    }

    ColumnLayout {
        spacing: 2
        Text {
            text: "Bar & Dock"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Top bar layout, taskbar visibility mode, and pinned applications"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    Layout.fillWidth: true
                    text: "Top bar layout"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }
                Text {
                    Layout.fillWidth: true
                    text: "Add, remove, reorder, and align items to the left, center, or right"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }
            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: resetTxt.implicitWidth + 20
                radius: 14
                color: resetM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text {
                    id: resetTxt
                    anchors.centerIn: parent
                    text: "Reset"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: resetM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.resetBarLayout()
                }
            }
        }

        Item {
            id: barLayoutCanvas
            Layout.fillWidth: true
            implicitHeight: layoutData.totalHeight
            property bool ready: false
            property string lastMovedId: ""

            Timer {
                id: movedZTimer
                interval: 480
                repeat: false
                onTriggered: barLayoutCanvas.lastMovedId = ""
            }

            function markMoved(id) {
                lastMovedId = id;
                movedZTimer.restart();
            }

            Component.onCompleted: Qt.callLater(function() { barLayoutCanvas.ready = true; })

            readonly property int rowH: 46
            readonly property int rowGap: 6
            readonly property int secGap: 10
            readonly property int headerH: 30
            readonly property int emptyH: 22

            readonly property var layoutData: {
                let y = 0;
                const headers = {};
                const empties = {};
                const items = {};
                const secs = [
                    { id: "left", list: root.topBarLeft },
                    { id: "center", list: root.topBarCenter },
                    { id: "right", list: root.topBarRight }
                ];

                for (let s = 0; s < secs.length; s++) {
                    if (s > 0) y += secGap;
                    const secId = secs[s].id;
                    const list = secs[s].list;
                    headers[secId] = { y: y, count: list.length };
                    y += headerH;
                    if (list.length === 0) {
                        empties[secId] = y;
                        y += emptyH;
                    } else {
                        empties[secId] = y;
                        for (let i = 0; i < list.length; i++) {
                            const id = String(list[i]);
                            items[id] = { y: y, section: secId, index: i, count: list.length };
                            y += rowH + (i < list.length - 1 ? rowGap : 0);
                        }
                    }
                }

                const hidden = root.hiddenTopBarItems;
                if (hidden.length > 0) {
                    y += secGap;
                    headers["add"] = { y: y, count: hidden.length, visible: true };
                    y += headerH;
                    for (let i = 0; i < hidden.length; i++) {
                        const id = String(hidden[i]);
                        items[id] = { y: y, section: "add", index: i, count: hidden.length };
                        y += rowH + (i < hidden.length - 1 ? rowGap : 0);
                    }
                } else {
                    headers["add"] = { y: y, count: 0, visible: false };
                }

                return {
                    headers: headers,
                    empties: empties,
                    items: items,
                    totalHeight: y
                };
            }

            // Sliding section headers: Left, Center, Right, Add items
            Repeater {
                model: [
                    { id: "left", label: "LEFT", isAdd: false },
                    { id: "center", label: "CENTER", isAdd: false },
                    { id: "right", label: "RIGHT", isAdd: false },
                    { id: "add", label: "ADD ITEMS", isAdd: true }
                ]

                delegate: Column {
                    id: secHdr
                    required property var modelData
                    readonly property var info: barLayoutCanvas.layoutData.headers[modelData.id] || { y: 0, count: 0, visible: true }
                    readonly property bool shown: modelData.isAdd ? Boolean(info.visible) : true

                    width: barLayoutCanvas.width
                    y: info.y
                    spacing: 8
                    opacity: shown ? 1.0 : 0.0
                    visible: opacity > 0.01

                    Behavior on y {
                        enabled: barLayoutCanvas.ready
                        SpringAnimation {
                            spring: Motion.morphSpring
                            damping: Motion.morphDamping
                            epsilon: 0.5
                        }
                    }
                    Behavior on opacity {
                        NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic }
                    }

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: Theme.alpha(Theme.outlineVariant, 0.28)
                    }

                    Row {
                        spacing: 6
                        Text {
                            text: secHdr.modelData.label
                            color: secHdr.modelData.isAdd ? Theme.fgSurfaceVariant : Theme.primary
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            font.weight: Font.Bold
                            font.letterSpacing: 0.6
                        }
                        Text {
                            text: "(" + secHdr.info.count + ")"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }
                    }
                }
            }

            // Empty section hints (fade/slide cleanly)
            Repeater {
                model: ["left", "center", "right"]

                delegate: Text {
                    required property string modelData
                    readonly property var hdr: barLayoutCanvas.layoutData.headers[modelData] || { count: 0 }
                    readonly property bool empty: hdr.count === 0
                    x: 4
                    y: (barLayoutCanvas.layoutData.empties[modelData] || 0) + 2
                    text: "No items in this section"
                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.65)
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.italic: true
                    opacity: empty ? 1.0 : 0.0
                    visible: opacity > 0.01

                    Behavior on y {
                        enabled: barLayoutCanvas.ready
                        SpringAnimation {
                            spring: Motion.morphSpring
                            damping: Motion.morphDamping
                            epsilon: 0.5
                        }
                    }
                    Behavior on opacity {
                        NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic }
                    }
                }
            }

            // Persistent spring-sliding rows for all 8 top bar items
            Repeater {
                model: root.allTopBarIds

                delegate: Rectangle {
                    id: barItemRow
                    required property string modelData
                    readonly property var meta: root.topBarMeta[modelData] || { label: modelData, desc: "" }
                    readonly property var slot: barLayoutCanvas.layoutData.items[modelData] || { y: 0, section: "add", index: 0, count: 1 }
                    readonly property bool isHidden: slot.section === "add"
                    readonly property bool canUp: !isHidden && slot.index > 0
                    readonly property bool canDown: !isHidden && slot.index < slot.count - 1
                    readonly property bool isMoved: barLayoutCanvas.lastMovedId === modelData

                    width: barLayoutCanvas.width
                    height: barLayoutCanvas.rowH
                    y: slot.y
                    z: isMoved ? 10 : 1
                    radius: 12
                    color: isMoved
                        ? Theme.surfaceContainerHighest
                        : Theme.surfaceContainerHigh
                    opacity: isHidden ? 0.85 : 1.0
                    scale: isMoved ? 1.012 : 1.0

                    Behavior on y {
                        enabled: barLayoutCanvas.ready
                        SpringAnimation {
                            spring: Motion.morphSpring
                            damping: Motion.morphDamping
                            epsilon: 0.5
                        }
                    }
                    Behavior on scale {
                        SpringAnimation {
                            spring: Motion.popSpring
                            damping: Motion.popDamping
                            epsilon: 0.005
                        }
                    }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 8
                        spacing: 8

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0
                            Text {
                                text: barItemRow.meta.label
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.Medium
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                text: barItemRow.meta.desc
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }

                        // Crossfading right-side control slot (active vs hidden)
                        Item {
                            Layout.preferredHeight: 26
                            Layout.preferredWidth: barItemRow.isHidden ? addControls.implicitWidth : activeControls.implicitWidth
                            Behavior on Layout.preferredWidth { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

                            // Active controls (L/C/R + up/down + remove)
                            RowLayout {
                                id: activeControls
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 6
                                visible: opacity > 0.01
                                opacity: barItemRow.isHidden ? 0.0 : 1.0
                                enabled: !barItemRow.isHidden
                                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

                            Rectangle {
                                Layout.preferredHeight: 26
                                Layout.preferredWidth: alignRow.implicitWidth + 4
                                radius: 13
                                color: Theme.surfaceContainerLow

                                RowLayout {
                                    id: alignRow
                                    anchors.centerIn: parent
                                    spacing: 2

                                    Repeater {
                                        model: [
                                            { id: "left", label: "L" },
                                            { id: "center", label: "C" },
                                            { id: "right", label: "R" }
                                        ]

                                        delegate: Rectangle {
                                            required property var modelData
                                            readonly property bool sel: barItemRow.slot.section === modelData.id
                                            Layout.preferredWidth: 24
                                            Layout.preferredHeight: 22
                                            radius: 11
                                            color: sel
                                                ? Theme.primaryContainer
                                                : (segM.containsMouse ? Theme.alpha(Theme.fgSurface, 0.08) : "transparent")
                                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                                            Text {
                                                anchors.centerIn: parent
                                                text: modelData.label
                                                color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                                font.family: Theme.fontSans
                                                font.pixelSize: 10
                                                font.weight: sel ? Font.Bold : Font.Medium
                                            }

                                            MouseArea {
                                                id: segM
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: {
                                                    if (!sel) {
                                                        barLayoutCanvas.markMoved(barItemRow.modelData);
                                                        root.moveBarItem(barItemRow.modelData, barItemRow.slot.section, modelData.id);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 24
                                Layout.preferredHeight: 24
                                radius: 12
                                color: barItemRow.canUp && upM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                                opacity: barItemRow.canUp ? 1.0 : 0.3

                                Text {
                                    anchors.centerIn: parent
                                    text: "↑"
                                    color: Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 12
                                    font.weight: Font.Bold
                                }

                                MouseArea {
                                    id: upM
                                    anchors.fill: parent
                                    enabled: barItemRow.canUp
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        barLayoutCanvas.markMoved(barItemRow.modelData);
                                        root.reorderBarItem(barItemRow.slot.section, barItemRow.slot.index, -1);
                                    }
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 24
                                Layout.preferredHeight: 24
                                radius: 12
                                color: barItemRow.canDown && dnM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                                opacity: barItemRow.canDown ? 1.0 : 0.3

                                Text {
                                    anchors.centerIn: parent
                                    text: "↓"
                                    color: Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 12
                                    font.weight: Font.Bold
                                }

                                MouseArea {
                                    id: dnM
                                    anchors.fill: parent
                                    enabled: barItemRow.canDown
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        barLayoutCanvas.markMoved(barItemRow.modelData);
                                        root.reorderBarItem(barItemRow.slot.section, barItemRow.slot.index, 1);
                                    }
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 24
                                Layout.preferredHeight: 24
                                radius: 12
                                color: rmBarM.containsMouse ? Theme.alpha(Theme.error, 0.18) : "transparent"
                                Behavior on color { ColorAnimation { duration: Motion.fast } }

                                VectorIcon {
                                    anchors.centerIn: parent
                                    name: "close"
                                    iconSize: 10
                                    color: rmBarM.containsMouse ? Theme.error : Theme.fgSurfaceVariant
                                }

                                MouseArea {
                                    id: rmBarM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        barLayoutCanvas.markMoved(barItemRow.modelData);
                                        root.removeBarItem(barItemRow.modelData);
                                    }
                                }
                            }
                        }

                            // Hidden controls (+ L / + C / + R)
                            RowLayout {
                                id: addControls
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 4
                                visible: opacity > 0.01
                                opacity: barItemRow.isHidden ? 1.0 : 0.0
                                enabled: barItemRow.isHidden
                                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

                                Repeater {
                                    model: [
                                        { id: "left", label: "+ L" },
                                        { id: "center", label: "+ C" },
                                        { id: "right", label: "+ R" }
                                    ]

                                    delegate: Rectangle {
                                        required property var modelData
                                        Layout.preferredHeight: 24
                                        Layout.preferredWidth: addTxt.implicitWidth + 14
                                        radius: 12
                                        color: addM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerLow
                                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                                        Text {
                                            id: addTxt
                                            anchors.centerIn: parent
                                            text: modelData.label
                                            color: addM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                            font.family: Theme.fontSans
                                            font.pixelSize: 10
                                            font.weight: Font.DemiBold
                                        }

                                        MouseArea {
                                            id: addM
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                barLayoutCanvas.markMoved(barItemRow.modelData);
                                                root.addBarItem(barItemRow.modelData, modelData.id);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    SettingCard {
        Text {
            text: "Dock mode"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: [
                    { id: "popup", label: "Pop-up", desc: "Reveal on bottom hover" },
                    { id: "always", label: "Always visible", desc: "Reserve screen space" },
                    { id: "off", label: "Hidden", desc: "Disable taskbar" }
                ]

                delegate: Rectangle {
                    id: modeCard
                    required property var modelData
                    readonly property bool sel: root.dockMode === modelData.id
                    Layout.fillWidth: true
                    Layout.preferredHeight: 62
                    radius: sel ? 18 : 12
                    color: sel
                        ? Theme.primaryContainer
                        : (modeM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    border.width: sel ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.45)

                    Behavior on radius { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    ColumnLayout {
                        anchors.centerIn: parent
                        spacing: 2
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: modeCard.modelData.label
                            color: modeCard.sel ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: modeCard.modelData.desc
                            color: modeCard.sel ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }
                    }

                    MouseArea {
                        id: modeM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("dock.setMode", { mode: modeCard.modelData.id })
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "Taskbar tooltips"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [{ id: "none", label: "None" }, { id: "name", label: "Name" }, { id: "window", label: "Window" }]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.dockTooltips === modelData.id
                    Layout.preferredHeight: 28; Layout.preferredWidth: ttTxt.implicitWidth + 18; radius: 14
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { id: ttTxt; anchors.centerIn: parent; text: modelData.label; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("config.set", { dockTooltips: modelData.id }) }
                }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            Text {
                Layout.fillWidth: true
                text: "Pinned apps"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Text {
                text: root.pinnedApps.length + " pinned"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: root.pinnedApps

                delegate: Rectangle {
                    id: pinRow
                    required property string modelData
                    Layout.fillWidth: true
                    Layout.preferredHeight: 42
                    radius: 12
                    color: Theme.surfaceContainerHigh

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 10

                        AppIcon {
                            width: 24
                            height: 24
                            appId: pinRow.modelData
                            fallbackName: pinRow.modelData
                        }

                        Text {
                            Layout.fillWidth: true
                            text: pinRow.modelData
                            elide: Text.ElideRight
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                        }

                        Rectangle {
                            Layout.preferredWidth: 26
                            Layout.preferredHeight: 26
                            radius: 13
                            color: rmM.containsMouse ? Theme.alpha(Theme.error, 0.18) : "transparent"

                            VectorIcon {
                                anchors.centerIn: parent
                                name: "close"
                                iconSize: 11
                                color: rmM.containsMouse ? Theme.error : Theme.fgSurfaceVariant
                            }

                            MouseArea {
                                id: rmM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Core.dispatch("dock.unpinApp", { appId: pinRow.modelData })
                            }
                        }
                    }
                }
            }

            Text {
                visible: root.pinnedApps.length === 0
                text: "No pinned apps yet. Right-click any app in the launcher or dock to pin it."
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }
    }
}
