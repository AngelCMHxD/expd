import QtQuick
import "../../theme"
import ".."

// Exact v1 TopBarCenterPill: incremental ListModels so every workspace morph,
// icon pop-in, column reorder, gliding focus halo, and scratchpad spring plays smoothly!
Rectangle {
    id: wsContainer
    required property var barWin

    ListModel { id: wsModel }
    ListModel { id: scratchpadModel }

    property bool firstWsActive: false
    property bool lastWsActive: false

    readonly property var cfg: Core.config || ({})
    readonly property bool wsHideEmpty: Boolean(cfg.wsHideEmpty)
    readonly property bool wsShowScratchpads: cfg.wsShowScratchpads !== undefined ? Boolean(cfg.wsShowScratchpads) : true
    readonly property bool wsScrollSwitch: cfg.wsScrollSwitch !== undefined ? Boolean(cfg.wsScrollSwitch) : true
    readonly property real pillOpacity: cfg.barPillOpacity !== undefined ? Number(cfg.barPillOpacity) : 1.0
    readonly property int pillRadius: (cfg.barPillRadius !== undefined && Number(cfg.barPillRadius) >= 0) ? Number(cfg.barPillRadius) : Theme.radiusPill
    readonly property int pillBorderWidth: cfg.barPillBorderWidth !== undefined ? Number(cfg.barPillBorderWidth) : 1

    function syncAll() {
        const umb = Core.umbriel || ({});
        const rawList = umb.workspaces || [];
        const list = wsHideEmpty ? rawList.filter(w => Boolean(w.active) || Boolean(w.occupied)) : rawList;
        firstWsActive = list.length > 0 && Boolean(list[0].active);
        lastWsActive = list.length > 0 && Boolean(list[list.length - 1].active);

        let sameIds = list.length === wsModel.count;
        if (sameIds) {
            for (let i = 0; i < list.length; i++) {
                if (wsModel.get(i).wsId !== String(list[i].id)) {
                    sameIds = false;
                    break;
                }
            }
        }
        if (sameIds) {
            for (let i = 0; i < list.length; i++) {
                const w = list[i];
                wsModel.setProperty(i, "wsIndex", w.index);
                wsModel.setProperty(i, "wsOutput", String(w.output || ""));
                wsModel.setProperty(i, "active", Boolean(w.active));
                wsModel.setProperty(i, "occupied", Boolean(w.occupied));
            }
        } else {
            wsModel.clear();
            for (let i = 0; i < list.length; i++) {
                const w = list[i];
                wsModel.append({
                    wsId: String(w.id),
                    wsIndex: w.index,
                    wsOutput: String(w.output || ""),
                    active: Boolean(w.active),
                    occupied: Boolean(w.occupied)
                });
            }
        }

        // Incremental scratchpads sync
        const supportsSp = umb.supportsScratchpads !== false;
        const spList = (wsShowScratchpads && supportsSp) ? (umb.scratchpads || []) : [];
        const nextNames = {};
        for (let i = 0; i < spList.length; i++) {
            nextNames[String(spList[i].name)] = true;
        }
        for (let i = scratchpadModel.count - 1; i >= 0; i--) {
            if (!nextNames[scratchpadModel.get(i).spName]) {
                scratchpadModel.remove(i);
            }
        }
        for (let target = 0; target < spList.length; target++) {
            const s = spList[target];
            const spName = String(s.name || "");
            const appId = String(s.appId || "");
            const spVisible = Boolean(s.visible);
            let cur = -1;
            for (let j = target; j < scratchpadModel.count; j++) {
                if (scratchpadModel.get(j).spName === spName) {
                    cur = j;
                    break;
                }
            }
            if (cur === -1) {
                scratchpadModel.insert(target, { spName: spName, appId: appId, spVisible: spVisible });
            } else {
                if (cur !== target) scratchpadModel.move(cur, target, 1);
                if (scratchpadModel.get(target).spVisible !== spVisible) {
                    scratchpadModel.setProperty(target, "spVisible", spVisible);
                }
                if (scratchpadModel.get(target).appId !== appId) {
                    scratchpadModel.setProperty(target, "appId", appId);
                }
            }
        }
    }

    function windowsForWorkspace(wsId) {
        const list = (Core.umbriel && Core.umbriel.workspaces) ? Core.umbriel.workspaces : [];
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].id) === wsId) {
                return list[i].windows || [];
            }
        }
        return [];
    }

    Connections {
        target: Core
        function onUmbrielChanged() { wsContainer.syncAll(); }
        function onConfigChanged() { wsContainer.syncAll(); }
    }

    Component.onCompleted: syncAll()

    readonly property int padLeft: wsContainer.firstWsActive ? 2 : 9
    readonly property bool rightEdgePillActive: scratchpadModel.count > 0
        ? scratchpadModel.get(scratchpadModel.count - 1).spVisible
        : wsContainer.lastWsActive
    readonly property int padRight: rightEdgePillActive ? 2 : 9

    readonly property bool barShown: wsModel.count > 0 || scratchpadModel.count > 0
    visible: barShown
    height: 26
    implicitWidth: Math.max(36, wsRow.implicitWidth + padLeft + padRight)
    implicitHeight: 26
    width: implicitWidth
    radius: pillRadius
    color: barWin.pillBgColor(
        "workspaces",
        Theme.alpha(Theme.surfaceContainer, (Theme.darkMode ? 0.62 : 0.74) * pillOpacity),
        "filled"
    )
    border.width: barWin.pillBorderWidth("workspaces", "filled")
    border.color: barWin.pillBorderColor("workspaces", Theme.glassBorder, "filled")

    Behavior on implicitWidth {
        SpringAnimation {
            spring: Motion.morphSpring
            damping: Motion.morphDamping
        }
    }

    property real _wheelAccum: 0
    property double _lastWheelSwitchMs: 0

    Timer {
        id: wheelResetTimer
        interval: 220
        repeat: false
        onTriggered: wsContainer._wheelAccum = 0
    }

    WheelHandler {
        enabled: wsContainer.wsScrollSwitch
        acceptedDevices: PointerDevice.AllDevices
        onWheel: event => {
            const dy = Number(event.angleDelta.y || 0);
            const dx = Number(event.angleDelta.x || 0);
            let delta = dy !== 0 ? dy : dx;
            if (delta === 0) {
                const py = Number(event.pixelDelta.y || 0);
                const px = Number(event.pixelDelta.x || 0);
                delta = (py !== 0 ? py : px) * 3;
            }
            if (delta === 0) return;
            event.accepted = true;

            if ((wsContainer._wheelAccum > 0 && delta < 0) || (wsContainer._wheelAccum < 0 && delta > 0)) {
                wsContainer._wheelAccum = 0;
            }
            wsContainer._wheelAccum += delta;
            wheelResetTimer.restart();

            if (Math.abs(wsContainer._wheelAccum) < 100) return;
            const now = Date.now();
            if (now - wsContainer._lastWheelSwitchMs < 110) {
                wsContainer._wheelAccum = 0;
                return;
            }
            const dir = wsContainer._wheelAccum > 0 ? -1 : 1;
            wsContainer._wheelAccum = 0;
            wsContainer._lastWheelSwitchMs = now;
            if (dir < 0) Core.dispatch("umbriel.prevWorkspace", {});
            else Core.dispatch("umbriel.nextWorkspace", {});
        }
    }

    Row {
        id: wsRow
        anchors.left: parent.left
        anchors.leftMargin: wsContainer.padLeft
        anchors.verticalCenter: parent.verticalCenter
        spacing: 6

        Behavior on anchors.leftMargin {
            SpringAnimation {
                spring: Motion.morphSpring
                damping: Motion.morphDamping
            }
        }

        Repeater {
            model: wsModel

            delegate: Item {
                id: wsSlot
                required property string wsId
                required property int wsIndex
                required property string wsOutput
                required property bool active
                required property bool occupied

                anchors.verticalCenter: parent.verticalCenter
                height: wsContainer.height
                width: wsPill.width

                MouseArea {
                    id: wsMouse
                    anchors.fill: parent
                    anchors.leftMargin: -3
                    anchors.rightMargin: -3
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                    onEntered: Core.playSound("hover", 0)
                    onClicked: mouse => {
                        if (mouse.button === Qt.MiddleButton) {
                            if (!Core.umbriel || Core.umbriel.supportsOverview !== false) {
                                Core.dispatch("umbriel.toggleOverview", {});
                            }
                        } else if (!wsSlot.active) {
                            Core.dispatch("umbriel.focusWorkspace", {
                                index: wsSlot.wsIndex,
                                output: wsSlot.wsOutput
                            });
                        }
                    }
                }

                Rectangle {
                    id: wsPill
                    readonly property string wsId: wsSlot.wsId
                    readonly property int wsIndex: wsSlot.wsIndex
                    readonly property bool isActive: wsSlot.active
                    readonly property bool isOccupied: wsSlot.occupied
                    property int focusedWinIdx: -1

                    ListModel { id: winModel }

                    function syncWorkspaceWindows() {
                        const list = wsContainer.windowsForWorkspace(wsId);
                        const nextIds = {};
                        for (let i = 0; i < list.length; i++) {
                            nextIds[String(list[i].id)] = true;
                        }
                        for (let i = winModel.count - 1; i >= 0; i--) {
                            if (!nextIds[winModel.get(i).winId]) {
                                winModel.remove(i);
                            }
                        }

                        let focusIdx = -1;
                        for (let target = 0; target < list.length; target++) {
                            const w = list[target];
                            if (w.active || w.focused) focusIdx = target;
                            const wid = String(w.id);
                            const aid = String(w.appId || "");

                            let cur = -1;
                            for (let j = target; j < winModel.count; j++) {
                                if (winModel.get(j).winId === wid) {
                                    cur = j;
                                    break;
                                }
                            }
                            if (cur === -1) {
                                winModel.insert(target, { winId: wid, appId: aid });
                            } else {
                                if (cur !== target) winModel.move(cur, target, 1);
                                if (winModel.get(target).appId !== aid) {
                                    winModel.setProperty(target, "appId", aid);
                                }
                            }
                        }
                        focusedWinIdx = focusIdx;
                    }

                    Connections {
                        target: Core
                        function onUmbrielChanged() { wsPill.syncWorkspaceWindows(); }
                    }

                    Component.onCompleted: syncWorkspaceWindows()
                    onWsIdChanged: syncWorkspaceWindows()

                    anchors.centerIn: parent
                    height: isActive ? 22 : (isOccupied ? 8 : 6)
                    width: isActive
                        ? Math.max(26, iconContainer.implicitWidth + 10)
                        : (isOccupied ? 8 : 6)
                    radius: Theme.radiusPill
                    color: isActive
                        ? Theme.primaryContainer
                        : (wsMouse.containsMouse
                            ? Theme.primary
                            : (isOccupied ? Theme.alpha(Theme.fgSurface, 0.72) : Theme.alpha(Theme.fgSurfaceVariant, 0.35)))
                    clip: true

                    Behavior on width {
                        SpringAnimation {
                            spring: Motion.morphSpring
                            damping: Motion.morphDamping
                        }
                    }
                    Behavior on height {
                        SpringAnimation {
                            spring: Motion.morphSpring
                            damping: Motion.morphDamping
                        }
                    }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                // Active workspace: mini icons spring-pop in/out + gliding focus circle
                Item {
                    id: iconContainer
                    anchors.centerIn: parent
                    implicitWidth: iconRow.implicitWidth
                    implicitHeight: 18
                    width: implicitWidth
                    height: implicitHeight
                    opacity: wsPill.isActive ? 1.0 : 0.0
                    scale: wsPill.isActive ? 1.0 : 0.45
                    visible: opacity > 0.02

                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    Behavior on scale {
                        SpringAnimation {
                            spring: Motion.morphSpring
                            damping: Motion.morphDamping
                        }
                    }

                    // Pixel-centered gliding focus halo behind the focused app icon
                    Rectangle {
                        visible: winModel.count > 0 && wsPill.focusedWinIdx >= 0
                        y: 0
                        x: Math.max(0, wsPill.focusedWinIdx) * (18 + 4)
                        width: 18
                        height: 18
                        radius: 9
                        color: Theme.alpha(Theme.primary, 0.35)

                        Behavior on x {
                            SpringAnimation {
                                spring: Motion.morphSpring
                                damping: Motion.morphDamping
                            }
                        }
                    }

                    // Fallback dot when active workspace is empty
                    Rectangle {
                        visible: winModel.count === 0
                        anchors.centerIn: parent
                        width: 6
                        height: 6
                        radius: 3
                        color: Theme.fgPrimaryContainer
                    }

                    Row {
                        id: iconRow
                        anchors.centerIn: parent
                        spacing: 4

                        move: Transition {
                            SpringAnimation {
                                properties: "x"
                                spring: Motion.morphSpring
                                damping: Motion.morphDamping
                                epsilon: 0.1
                            }
                        }

                        add: Transition {
                            ParallelAnimation {
                                NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: 140; easing.type: Easing.OutCubic }
                                SpringAnimation { property: "scale"; from: 0.4; to: 1.0; spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.005 }
                            }
                        }

                        Repeater {
                            model: winModel

                            delegate: Item {
                                required property string winId
                                required property string appId
                                width: 18
                                height: 18

                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 14
                                    height: 14
                                    appId: parent.appId
                                    fallbackName: parent.appId
                                    badgeRadius: 4
                                    fontPixelSize: 9
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Core.dispatch("umbriel.focusWindow", { id: winId })
                                }
                            }
                        }
                    }
                }
                }
            }
        }

        Rectangle {
            visible: scratchpadModel.count > 0
            anchors.verticalCenter: parent.verticalCenter
            width: 1
            height: 12
            color: Theme.glassBorder
        }

        Repeater {
            model: scratchpadModel

            delegate: Rectangle {
                id: spChip
                required property string spName
                required property string appId
                required property bool spVisible
                readonly property string displayName: spName ? (spName.charAt(0).toUpperCase() + spName.slice(1)) : ""

                anchors.verticalCenter: parent.verticalCenter
                height: 22
                width: spVisible ? (spContentRow.implicitWidth + 14) : 22
                radius: Theme.radiusPill
                clip: true
                color: (!spVisible && spM.containsMouse) ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0)

                Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Rectangle {
                    anchors.fill: parent
                    radius: Theme.radiusPill
                    color: Theme.primaryContainer
                    opacity: spChip.spVisible ? 1.0 : 0.0
                    scale: spChip.spVisible ? 1.0 : 0.45

                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    Behavior on scale { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                }

                Row {
                    id: spContentRow
                    anchors.centerIn: parent
                    spacing: 5

                    AppIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 14
                        height: 14
                        opacity: spChip.spVisible ? 1.0 : 0.6
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                        appId: spChip.appId
                        fallbackName: spChip.displayName || spChip.appId
                        selected: spChip.spVisible
                        badgeRadius: 4
                        fontPixelSize: 9
                    }

                    Text {
                        visible: spChip.spVisible && spChip.displayName.length > 0
                        anchors.verticalCenter: parent.verticalCenter
                        text: spChip.displayName
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        opacity: spChip.spVisible ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }
                }

                MouseArea {
                    id: spM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        Core.dispatch("umbriel.toggleScratchpad", { name: spChip.spName });
                    }
                }
            }
        }
    }
}
