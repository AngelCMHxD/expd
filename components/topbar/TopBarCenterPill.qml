import QtQuick
import "../../theme"
import "../../services"
import ".."

Rectangle {
    id: wsContainer
    required property var barWin
    readonly property string outputName: barWin ? barWin.outputName : ""

    // Stable ListModel of workspaces for this output so delegates stay alive
    // across workspace switches and morph smoothly with SpringAnimation
    ListModel {
        id: wsModel
    }
    property bool firstWsActive: false
    property bool lastWsActive: false

    function syncWorkspaces() {
        const list = Umbriel.workspacesForOutput(outputName);
        firstWsActive = list.length > 0 && Boolean(list[0].active);
        lastWsActive = list.length > 0 && Boolean(list[list.length - 1].active);
        // Update in-place if IDs match, otherwise reconcile minimal changes
        let sameIds = list.length === wsModel.count;
        if (sameIds) {
            for (let i = 0; i < list.length; i++) {
                if (wsModel.get(i).wsId !== list[i].id) {
                    sameIds = false;
                    break;
                }
            }
        }
        if (sameIds) {
            for (let i = 0; i < list.length; i++) {
                const w = list[i];
                wsModel.setProperty(i, "wsIndex", w.index);
                wsModel.setProperty(i, "active", Boolean(w.active));
                wsModel.setProperty(i, "occupied", Boolean(w.occupied));
            }
        } else {
            wsModel.clear();
            for (const w of list) {
                wsModel.append({
                    wsId: w.id,
                    wsIndex: w.index,
                    active: Boolean(w.active),
                    occupied: Boolean(w.occupied)
                });
            }
        }
    }

    Connections {
        target: Umbriel
        function onWorkspacesChanged() { wsContainer.syncWorkspaces(); }
    }

    Component.onCompleted: syncWorkspaces()
    readonly property int padLeft: wsContainer.firstWsActive ? 2 : 9
    readonly property bool rightEdgePillActive: scratchpadModel.count > 0
        ? scratchpadModel.get(scratchpadModel.count - 1).spVisible
        : wsContainer.lastWsActive
    readonly property int padRight: rightEdgePillActive ? 2 : 9

    anchors.centerIn: parent
    height: 26
    width: wsRow.implicitWidth + padLeft + padRight
    radius: Theme.radiusPill
    color: Theme.glassSurface
    border.width: 1
    border.color: Theme.glassBorder

    Behavior on width {
        SpringAnimation {
            spring: Motion.morphSpring
            damping: Motion.morphDamping
        }
    }

    WheelHandler {
        onWheel: event => {
            if (event.angleDelta.y > 0) Umbriel.previousWorkspace();
            else if (event.angleDelta.y < 0) Umbriel.nextWorkspace();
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

            delegate: Rectangle {
                id: wsPill
                required property string wsId
                required property int wsIndex
                required property bool active
                required property bool occupied

                readonly property bool isActive: active
                readonly property bool isOccupied: occupied
                property int focusedWinIdx: -1

                // Incremental ListModel of windows in this workspace so reordering columns
                // (Mod+Shift+Left/Right) smoothly spring-slides icons past each other!
                ListModel { id: winModel }

                function syncWorkspaceWindows() {
                    const list = Umbriel.windowsInWorkspace(wsId);
                    const nextIds = new Set(list.map(w => w.id));

                    for (let i = winModel.count - 1; i >= 0; i--) {
                        if (!nextIds.has(winModel.get(i).winId)) {
                            winModel.remove(i);
                        }
                    }

                    let focusIdx = -1;
                    for (let target = 0; target < list.length; target++) {
                        const w = list[target];
                        if (w.active || w.focused) focusIdx = target;

                        let cur = -1;
                        for (let j = target; j < winModel.count; j++) {
                            if (winModel.get(j).winId === w.id) {
                                cur = j;
                                break;
                            }
                        }

                        if (cur === -1) {
                            winModel.insert(target, {
                                winId: w.id,
                                appId: w.app_id || ""
                            });
                        } else {
                            if (cur !== target) winModel.move(cur, target, 1);
                            if (winModel.get(target).appId !== (w.app_id || "")) {
                                winModel.setProperty(target, "appId", w.app_id || "");
                            }
                        }
                    }
                    focusedWinIdx = focusIdx;
                }

                Connections {
                    target: Umbriel
                    function onWindowsChanged() { wsPill.syncWorkspaceWindows(); }
                }

                Component.onCompleted: syncWorkspaceWindows()
                onWsIdChanged: syncWorkspaceWindows()

                anchors.verticalCenter: parent.verticalCenter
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

                // Inactive workspace click area
                MouseArea {
                    id: wsMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                    onClicked: mouse => {
                        if (mouse.button === Qt.MiddleButton) {
                            Umbriel.toggleOverview();
                        } else if (!wsPill.isActive) {
                            Umbriel.switchWorkspace(wsPill.wsIndex);
                        }
                    }
                }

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

                        // Smoothly spring-glide icons when reordering columns in scrolling mode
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
                                    source: Umbriel.iconForAppId(appId, false)
                                    fallbackName: Umbriel.displayNameForAppId(appId)
                                    badgeRadius: 4
                                    fontPixelSize: 9
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Umbriel.focusWindow(winId)
                                }
                            }
                        }
                    }
                }
            }
        }

        // Incremental ListModel for scratchpads so delegates stay alive and spring-animate smoothly on toggle
        ListModel { id: scratchpadModel }

        function syncScratchpads() {
            const wins = Umbriel.scratchpadWindows();
            const byName = {};
            const list = [];
            for (let i = 0; i < wins.length; i++) {
                const w = wins[i];
                const name = String(w.scratchpad || "");
                if (!name) continue;
                if (!byName[name]) {
                    byName[name] = { spName: name, appId: w.app_id || "", spVisible: Boolean(w.visible) };
                    list.push(byName[name]);
                } else if (w.visible) {
                    byName[name].spVisible = true;
                }
            }

            const nextNames = new Set(list.map(s => s.spName));
            for (let i = scratchpadModel.count - 1; i >= 0; i--) {
                if (!nextNames.has(scratchpadModel.get(i).spName)) {
                    scratchpadModel.remove(i);
                }
            }
            for (let target = 0; target < list.length; target++) {
                const s = list[target];
                let cur = -1;
                for (let j = target; j < scratchpadModel.count; j++) {
                    if (scratchpadModel.get(j).spName === s.spName) { cur = j; break; }
                }
                if (cur === -1) {
                    scratchpadModel.insert(target, s);
                } else {
                    if (cur !== target) scratchpadModel.move(cur, target, 1);
                    if (scratchpadModel.get(target).spVisible !== s.spVisible) {
                        scratchpadModel.setProperty(target, "spVisible", s.spVisible);
                    }
                    if (scratchpadModel.get(target).appId !== s.appId) {
                        scratchpadModel.setProperty(target, "appId", s.appId);
                    }
                }
            }
        }

        Component.onCompleted: syncScratchpads()

        Connections {
            target: Umbriel
            function onWindowsChanged() { wsRow.syncScratchpads(); }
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
                color: (!spVisible && spM.containsMouse) ? Theme.surfaceContainerHighest : "transparent"

                Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                // Spring-popping active pill background (stays alive via ListModel so animation always plays!)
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
                        source: Umbriel.iconForAppId(spChip.appId, false)
                        fallbackName: spChip.displayName || Umbriel.displayNameForAppId(spChip.appId)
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
                    onClicked: Umbriel.toggleScratchpad(spChip.spName)
                }
            }
        }
    }
}
