import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "../theme"
import "../services"
import "notifications"

PanelWindow {
    id: notifWin

    required property var modelData
    screen: modelData

    readonly property bool isOpen: ShellState.activeOverlay === "notifications" && Umbriel.isOverlayOutput(modelData)
    property bool windowVisible: false
    property bool morphStart: false
    property bool morphBehaviorsEnabled: false
    property int morphSlideDir: 1
    visible: windowVisible

    Timer {
        id: morphOutTimer
        interval: 45
        onTriggered: {
            if (!notifWin.isOpen) {
                notifWin.windowVisible = false;
                card.state = "closed";
            }
        }
    }

    Timer {
        id: openTrigger
        interval: 25
        onTriggered: {
            const wasMorph = notifWin.morphStart;
            notifWin.morphBehaviorsEnabled = true;
            notifWin.morphStart = false;
            card.state = "open";
            if (wasMorph) notifSlideAnim.restart();
            ShellState.reportOverlayGeometry("notifications", 388, card.targetH, 12);
        }
    }

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    exclusiveZone: 0
    color: "transparent"

    WlrLayershell.namespace: "expressive-shade"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: isOpen ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

    onIsOpenChanged: {
        if (isOpen) {
            morphOutTimer.stop();
            syncGroupModel();
            const doMorph = ShellState.overlaysShareRegion(ShellState.previousOverlay, "notifications")
                && ShellState.morphFromW > 40 && ShellState.morphFromH > 40;
            morphBehaviorsEnabled = false;
            morphStart = doMorph;
            if (doMorph) {
                morphSlideDir = ShellState.overlaySlideDir(ShellState.previousOverlay, "notifications");
                contentCol.opacity = 0.0;
            } else {
                contentCol.opacity = 1.0;
                notifContentSlide.x = 0;
            }
            card.state = doMorph ? "morph" : "closed";
            windowVisible = true;
            if (doMorph) morphBehaviorsEnabled = true;
            openTrigger.restart();
        } else {
            openTrigger.stop();
            if (ShellState.overlaysShareRegion("notifications", ShellState.activeOverlay)) {
                morphOutTimer.restart();
            } else {
                card.state = "closed";
            }
        }
    }

    // Incremental per-app grouped ListModel (ordered by most recent notification per app)
    ListModel {
        id: groupModel
    }

    function buildGroups() {
        const list = Notifications.history || [];
        const byKey = {};
        const ordered = [];

        for (let i = 0; i < list.length; i++) {
            const n = list[i];
            const aName = n.appName || "Notification";
            const key = aName.toLowerCase();
            if (!byKey[key]) {
                const grp = {
                    appKey: key,
                    appName: aName,
                    appIcon: n.appIconSource || n.appBadgeSource || n.iconSource || "",
                    latestTime: n.time || "",
                    items: []
                };
                byKey[key] = grp;
                ordered.push(grp);
            }
            const g = byKey[key];
            if (!g.appIcon && (n.appIconSource || n.appBadgeSource || n.iconSource)) {
                g.appIcon = n.appIconSource || n.appBadgeSource || n.iconSource;
            }
            g.items.push({
                uid: n.uid,
                appName: aName,
                iconSource: n.iconSource || "",
                appIconSource: n.appIconSource || "",
                appBadgeSource: n.appBadgeSource || "",
                attachmentImage: n.attachmentImage || "",
                contextImage: n.contextImage || "",
                isContextImage: Boolean(n.isContextImage),
                summary: n.summary || "",
                body: n.body || "",
                actions: Array.isArray(n.actions) ? n.actions : [],
                time: n.time || ""
            });
        }
        return ordered;
    }

    function syncGroupModel() {
        const groups = buildGroups();
        const nextKeys = new Set(groups.map(g => g.appKey));

        for (let i = groupModel.count - 1; i >= 0; i--) {
            if (!nextKeys.has(groupModel.get(i).appKey)) {
                groupModel.remove(i);
            }
        }

        for (let target = 0; target < groups.length; target++) {
            const g = groups[target];
            const serialized = JSON.stringify(g.items);
            let cur = -1;
            for (let j = target; j < groupModel.count; j++) {
                if (groupModel.get(j).appKey === g.appKey) {
                    cur = j;
                    break;
                }
            }
            if (cur === -1) {
                groupModel.insert(target, {
                    appKey: g.appKey,
                    appName: g.appName,
                    appIcon: g.appIcon,
                    latestTime: g.latestTime,
                    itemCount: g.items.length,
                    itemsJson: serialized,
                    removing: false,
                    animateIn: notifWin.isOpen && card.state === "open"
                });
            } else {
                if (cur !== target) groupModel.move(cur, target, 1);
                const row = groupModel.get(target);
                if (row.appIcon !== g.appIcon) groupModel.setProperty(target, "appIcon", g.appIcon);
                if (row.latestTime !== g.latestTime) groupModel.setProperty(target, "latestTime", g.latestTime);
                if (row.itemCount !== g.items.length) groupModel.setProperty(target, "itemCount", g.items.length);
                if (row.itemsJson !== serialized) groupModel.setProperty(target, "itemsJson", serialized);
            }
        }
    }

    Connections {
        target: Notifications
        function onHistoryChanged() {
            notifWin.syncGroupModel();
        }
    }

    Component.onCompleted: syncGroupModel()

    Timer {
        id: clearAllTimer
        interval: 220
        onTriggered: Notifications.clearAll()
    }

    function animateClearAll() {
        if (groupModel.count === 0) return;
        for (let i = 0; i < groupModel.count; i++) {
            groupModel.setProperty(i, "removing", true);
        }
        clearAllTimer.restart();
    }

    // Reusable rounded attached-image preview (Android BigPicture style when expanded)
    // Click outside to close
    MouseArea {
        anchors.fill: parent
        onClicked: ShellState.closeOverlay()
    }

    // Expressive Shell / Android 17 Notifications Shade (anchored top-right beneath the bell)
    Rectangle {
        id: card
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.topMargin: 6
        anchors.rightMargin: notifWin.morphStart ? ShellState.morphFromRight : 12
        width: notifWin.morphStart ? ShellState.morphFromW : 388
        readonly property real maxBodyHeight: Math.max(260, Math.min(520, notifWin.height - 170))
        readonly property real listHeight: Math.min(maxBodyHeight, notifListCol.implicitHeight)
        readonly property real targetH: contentCol.implicitHeight + 28
        height: notifWin.morphStart ? ShellState.morphFromH : targetH
        radius: Theme.radiusExtraLarge
        color: Theme.glassSurface
        border.width: 1
        border.color: Theme.glassBorder
        clip: true

        onTargetHChanged: if (notifWin.isOpen && !notifWin.morphStart) ShellState.reportOverlayGeometry("notifications", 388, targetH, 12)

        Behavior on anchors.rightMargin {
            enabled: notifWin.morphBehaviorsEnabled
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }
        Behavior on width {
            enabled: notifWin.morphBehaviorsEnabled
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }
        Behavior on height {
            enabled: notifWin.morphBehaviorsEnabled
            SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
        }

        focus: notifWin.isOpen
        Keys.onEscapePressed: ShellState.closeOverlay()

        MouseArea { anchors.fill: parent }

        // Expressive M3E spring pop-in/out from top-right
        transformOrigin: Item.TopRight
        state: "closed"
        opacity: 0.0
        scale: 0.86
        transform: Translate { id: cardTranslate; y: -12 }

        states: [
            State {
                name: "morph"
                PropertyChanges { target: card; opacity: 1.0; scale: 1.0 }
                PropertyChanges { target: cardTranslate; y: 0 }
            },
            State {
                name: "open"
                PropertyChanges { target: card; opacity: 1.0; scale: 1.0 }
                PropertyChanges { target: cardTranslate; y: 0 }
            },
            State {
                name: "closed"
                PropertyChanges { target: card; opacity: 0.0; scale: 0.86 }
                PropertyChanges { target: cardTranslate; y: -12 }
            }
        ]

        transitions: [
            Transition {
                from: "closed"; to: "open"
                ParallelAnimation {
                    NumberAnimation { target: card; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                    SpringAnimation { target: card; property: "scale"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                    SpringAnimation { target: cardTranslate; property: "y"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                }
            },
            Transition {
                from: "open"; to: "closed"
                SequentialAnimation {
                    ParallelAnimation {
                        NumberAnimation { target: card; property: "opacity"; duration: 120; easing.type: Easing.OutQuad }
                        NumberAnimation { target: card; property: "scale"; duration: 130; easing.type: Easing.InCubic }
                        NumberAnimation { target: cardTranslate; property: "y"; duration: 130; easing.type: Easing.InCubic }
                    }
                    ScriptAction {
                        script: { if (!notifWin.isOpen) notifWin.windowVisible = false; }
                    }
                }
            }
        ]

        ParallelAnimation {
            id: notifSlideAnim
            NumberAnimation { target: notifContentSlide; property: "x"; from: notifWin.morphSlideDir * 26; to: 0; duration: 210; easing.type: Easing.OutCubic }
            NumberAnimation { target: contentCol; property: "opacity"; from: 0.0; to: 1.0; duration: 170; easing.type: Easing.OutQuad }
        }

        ColumnLayout {
            id: contentCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14
            spacing: 12
            transform: Translate { id: notifContentSlide; x: 0 }

            // Empty state card
            Rectangle {
                visible: groupModel.count === 0
                Layout.fillWidth: true
                Layout.preferredHeight: 92
                radius: 22
                color: Theme.surfaceContainerHigh

                Column {
                    anchors.centerIn: parent
                    spacing: 4

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: ShellState.dnd ? "Do Not Disturb is active" : "No notifications"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: ShellState.dnd ? "Notifications are silenced" : "You're all caught up"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                }
            }

            // Rounded ClippingRectangle around the scrollable stack so scrolled cards crop cleanly
            // right against Android 17's 22px rounded stack edge
            ClippingRectangle {
                visible: groupModel.count > 0
                Layout.fillWidth: true
                Layout.preferredHeight: card.listHeight
                radius: 22
                color: "transparent"

                Flickable {
                    id: notifFlick
                    anchors.fill: parent
                    contentWidth: width
                    contentHeight: notifListCol.implicitHeight
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds

                    NumberAnimation {
                        id: shelfScrollAnim
                        target: notifFlick
                        property: "contentY"
                        duration: 280
                        easing.type: Easing.OutCubic
                    }

                    Column {
                        id: notifListCol
                        width: parent.width
                        spacing: 0

                        Repeater {
                            id: groupRepeater
                            model: groupModel


                            delegate: NotificationGroupCard {
                                groupCount: groupRepeater.count
                                listWidth: notifListCol.width
                            }
                        }
                    }
                }

                NotificationOverflowShelf {
                    flick: notifFlick
                    listCol: notifListCol
                    repeater: groupRepeater
                    groupsModel: groupModel
                }
            }

            // Expressive Shell Bottom Action Bar: [DND Circle] [   Clear all   ] [Settings Circle]
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                // Left pill: DND / Silent mode toggle
                Rectangle {
                    Layout.preferredWidth: 48
                    Layout.preferredHeight: 38
                    radius: 19
                    color: ShellState.dnd
                        ? Theme.primary
                        : (dndBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    scale: dndBtnM.pressed ? 0.92 : 1.0

                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Text {
                        anchors.centerIn: parent
                        text: ShellState.dnd ? "󰂛" : "󰂚"
                        color: ShellState.dnd ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 16
                    }

                    MouseArea {
                        id: dndBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellState.dnd = !ShellState.dnd
                    }
                }

                // Center wide pill: Clear all
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 38
                    radius: 19
                    color: clearAllM.containsMouse && Notifications.count > 0
                        ? Theme.surfaceContainerHighest
                        : Theme.surfaceContainerHigh
                    opacity: Notifications.count > 0 ? 1.0 : 0.55
                    scale: clearAllM.pressed && Notifications.count > 0 ? 0.96 : 1.0

                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }

                    Text {
                        anchors.centerIn: parent
                        text: "Clear all"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }

                    MouseArea {
                        id: clearAllM
                        anchors.fill: parent
                        hoverEnabled: true
                        enabled: Notifications.count > 0
                        cursorShape: Qt.PointingHandCursor
                        onClicked: notifWin.animateClearAll()
                    }
                }

                // Right pill: Open Quick Settings / Controls
                Rectangle {
                    Layout.preferredWidth: 48
                    Layout.preferredHeight: 38
                    radius: 19
                    color: qsBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    scale: qsBtnM.pressed ? 0.92 : 1.0

                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Text {
                        anchors.centerIn: parent
                        text: "󰒓"
                        color: Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 16
                    }

                    MouseArea {
                        id: qsBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellState.toggleOverlay("quicksettings")
                    }
                }
            }
        }
    }
}
