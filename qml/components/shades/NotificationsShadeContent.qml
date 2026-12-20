import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

// Exact v1 Android 17 / M3E Notifications Shade Content
Item {
    id: notifRoot

    property real maxBodyHeight: 460
    signal requestClose()
    signal openQuickSettings()

    readonly property bool isDnd: Boolean(Core.notifications && Core.notifications.dnd)
    readonly property int totalCount: (Core.notifications && Core.notifications.count) ? Core.notifications.count : 0
    readonly property real listHeight: Math.min(maxBodyHeight, notifListCol.implicitHeight)
    readonly property real preferredHeight: contentCol.implicitHeight + 28

    function toFileUrl(path) {
        if (!path || path.length === 0) return "";
        let p = String(path);
        if (p.indexOf("file://") === 0) p = p.slice(7);
        if (p.indexOf("/") === 0) {
            return "image://expressive/file/" + encodeURIComponent(p);
        }
        return "image://expressive/icon/" + encodeURIComponent(p);
    }

    function resolveAppIcon(n) {
        if (n.desktopEntry && n.desktopEntry.length > 0) {
            return "image://expressive/app/" + encodeURIComponent(n.desktopEntry);
        }
        if (n.appIcon && n.appIcon.length > 0) {
            return toFileUrl(n.appIcon);
        }
        if (n.appName && n.appName.length > 0) {
            return "image://expressive/app/" + encodeURIComponent(n.appName);
        }
        return "";
    }

    function resolveNotifItem(n) {
        const appIconSrc = resolveAppIcon(n);
        let contextImg = "";
        if (n.hasImageData) {
            contextImg = "image://expressive/notif/" + n.id;
        } else if (n.imagePath && n.imagePath.length > 0) {
            contextImg = toFileUrl(n.imagePath);
        }
        const attachImg = (n.attachmentPath && n.attachmentPath.length > 0)
            ? toFileUrl(n.attachmentPath)
            : "";
        const isCtx = contextImg.length > 0;
        return {
            id: n.id,
            appName: n.appName || "Notification",
            desktopEntry: n.desktopEntry || "",
            iconSource: isCtx ? contextImg : appIconSrc,
            appIconSource: appIconSrc,
            appBadgeSource: appIconSrc,
            attachmentImage: attachImg,
            contextImage: contextImg,
            isContextImage: isCtx,
            summary: n.summary || "",
            body: n.body || "",
            actions: n.actions || [],
            hasDefaultAction: Boolean(n.hasDefaultAction),
            time: n.timeLabel || ""
        };
    }

    function openNotificationItem(item) {
        if (!item) return;
        if (item.hasDefaultAction) {
            Core.dispatch("notifications.invokeAction", { id: item.id, actionId: "default" });
        }
        // Also try focusing matching compositor window
        const wins = (Core.umbriel && Core.umbriel.windows) ? Core.umbriel.windows : [];
        const targetEntry = (item.desktopEntry || "").toLowerCase();
        const targetApp = (item.appName || "").toLowerCase();
        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            const aid = (w.appId || "").toLowerCase();
            if ((targetEntry && aid === targetEntry) || (targetApp && aid.indexOf(targetApp) !== -1)) {
                Core.dispatch("umbriel.focusWindow", { id: w.id });
                break;
            }
        }
        notifRoot.requestClose();
    }

    // Incremental per-app grouped ListModel (ordered by most recent notification per app)
    ListModel {
        id: groupModel
    }

    function buildGroups() {
        const list = (Core.notifications && Core.notifications.items) ? Core.notifications.items : [];
        const byKey = {};
        const ordered = [];

        for (let i = 0; i < list.length; i++) {
            const raw = list[i];
            const aName = raw.appName || "Notification";
            const key = aName.toLowerCase();
            const item = resolveNotifItem(raw);

            if (!byKey[key]) {
                const grp = {
                    appKey: key,
                    appName: aName,
                    appIcon: item.appIconSource || item.iconSource || "",
                    latestTime: item.time || "",
                    items: []
                };
                byKey[key] = grp;
                ordered.push(grp);
            }
            const g = byKey[key];
            if (!g.appIcon && (item.appIconSource || item.iconSource)) {
                g.appIcon = item.appIconSource || item.iconSource;
            }
            g.items.push(item);
        }
        return ordered;
    }

    function syncGroupModel(animateNew) {
        const groups = buildGroups();
        const nextKeys = {};
        for (let i = 0; i < groups.length; i++) nextKeys[groups[i].appKey] = true;

        for (let i = groupModel.count - 1; i >= 0; i--) {
            if (!nextKeys[groupModel.get(i).appKey]) {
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
                    animateIn: Boolean(animateNew)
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
        target: Core
        function onNotificationsChanged() {
            notifRoot.syncGroupModel(notifRoot.visible);
        }
    }

    Component.onCompleted: syncGroupModel(false)

    Timer {
        id: clearAllTimer
        interval: 220
        onTriggered: Core.dispatch("notifications.clearAll", {})
    }

    function animateClearAll() {
        if (groupModel.count === 0) return;
        for (let i = 0; i < groupModel.count; i++) {
            groupModel.setProperty(i, "removing", true);
        }
        clearAllTimer.restart();
    }

    ColumnLayout {
        id: contentCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 14
        spacing: 12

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
                    text: notifRoot.isDnd ? "Do Not Disturb is active" : "No notifications"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: notifRoot.isDnd ? "Notifications are silenced" : "You're all caught up"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
        }

        // Rounded ClippingRect around the scrollable notification stack
        ClippingRect {
            visible: groupModel.count > 0
            Layout.fillWidth: true
            Layout.preferredHeight: notifRoot.listHeight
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
                            onDismissNotification: id => Core.dispatch("notifications.dismiss", { id: id })
                            onDismissGroup: ids => {
                                for (let i = 0; i < ids.length; i++) {
                                    Core.dispatch("notifications.dismiss", { id: ids[i] });
                                }
                            }
                            onOpenNotification: item => notifRoot.openNotificationItem(item)
                            onInvokeAction: (id, actionId) => {
                                Core.dispatch("notifications.invokeAction", { id: id, actionId: actionId });
                                notifRoot.requestClose();
                            }
                        }
                    }
                }
            }

            // Android 17 Overflow Shelf (shows icons of notifications scrolled below fold)
            Item {
                id: notifShelf
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 43
                z: 20

                readonly property bool hasOverflow: notifFlick.contentHeight > notifFlick.height + 6
                    && notifFlick.contentY < (notifFlick.contentHeight - notifFlick.height - 6)

                readonly property int overflowCount: {
                    const cy = notifFlick.contentY;
                    const vh = notifFlick.height;
                    const _ch = notifFlick.contentHeight;
                    const _lh = notifListCol.implicitHeight;
                    const n = groupModel.count;
                    if (!hasOverflow || n === 0) return 0;

                    const cutoff = cy + vh - 34;
                    let cnt = 0;
                    for (let i = 0; i < n; i++) {
                        const slot = groupRepeater.itemAt(i);
                        if (slot && (slot.y + slot.height > cutoff)) cnt++;
                    }
                    return cnt;
                }

                readonly property bool shown: hasOverflow && overflowCount > 0
                opacity: shown ? 1.0 : 0.0
                visible: opacity > 0.01
                transform: Translate {
                    y: notifShelf.shown ? 0 : 12
                    Behavior on y { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                }
                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutQuad } }

                Rectangle {
                    anchors.fill: parent
                    color: Theme.glassSurface
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 40
                    radius: 20
                    color: shelfM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Row {
                        anchors.left: parent.left
                        anchors.leftMargin: 16
                        anchors.right: parent.right
                        anchors.rightMargin: 16
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 0
                        clip: true

                        Repeater {
                            model: groupModel

                            delegate: Item {
                                id: shelfSlot
                                required property string appIcon
                                required property int index

                                readonly property bool inShelf: {
                                    const cy = notifFlick.contentY;
                                    const vh = notifFlick.height;
                                    const _ch = notifFlick.contentHeight;
                                    const _lh = notifListCol.implicitHeight;
                                    if (!notifShelf.hasOverflow) return false;
                                    const slot = groupRepeater.itemAt(index);
                                    return slot !== null && (slot.y + slot.height > cy + vh - 34);
                                }

                                width: inShelf ? 26 : 0
                                height: 22

                                Behavior on width {
                                    NumberAnimation { duration: 200; easing.type: Easing.OutCubic }
                                }

                                Item {
                                    width: 18
                                    height: 18
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter

                                    opacity: shelfSlot.inShelf ? 1.0 : 0.0
                                    scale: shelfSlot.inShelf ? 1.0 : 0.35
                                    transform: Translate {
                                        y: shelfSlot.inShelf ? 0 : -6
                                        Behavior on y { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                                    }
                                    Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutQuad } }
                                    Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }

                                    Image {
                                        id: shelfIconImg
                                        anchors.fill: parent
                                        visible: shelfSlot.appIcon.length > 0 && status === Image.Ready && implicitWidth > 1 && implicitHeight > 1
                                        source: shelfSlot.appIcon
                                        fillMode: Image.PreserveAspectFit
                                        sourceSize.width: 36
                                        sourceSize.height: 36
                                        asynchronous: true
                                        smooth: true
                                        mipmap: true
                                    }

                                    Text {
                                        anchors.centerIn: parent
                                        visible: !shelfIconImg.visible
                                        text: "󰂚"
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 13
                                    }
                                }
                            }
                        }
                    }

                    MouseArea {
                        id: shelfM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const maxY = Math.max(0, notifFlick.contentHeight - notifFlick.height);
                            shelfScrollAnim.to = Math.min(maxY, notifFlick.contentY + 200);
                            shelfScrollAnim.restart();
                        }
                    }
                }
            }
        }

        // Bottom Action Bar: [DND Circle] [ Clear all ] [Settings Circle]
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.preferredWidth: 48
                Layout.preferredHeight: 38
                radius: 19
                color: notifRoot.isDnd
                    ? Theme.primary
                    : (dndBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                scale: dndBtnM.pressed ? 0.92 : 1.0

                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                VectorIcon {
                    anchors.centerIn: parent
                    name: "bell"
                    iconSize: 16
                    color: notifRoot.isDnd ? Theme.fgPrimary : Theme.fgSurface
                    stateDnd: notifRoot.isDnd
                    stateUnread: false
                }

                MouseArea {
                    id: dndBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Core.dispatch("notifications.toggleDnd", {})
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 38
                radius: 19
                color: clearAllM.containsMouse && notifRoot.totalCount > 0
                    ? Theme.surfaceContainerHighest
                    : Theme.surfaceContainerHigh
                opacity: notifRoot.totalCount > 0 ? 1.0 : 0.55
                scale: clearAllM.pressed && notifRoot.totalCount > 0 ? 0.96 : 1.0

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
                    enabled: notifRoot.totalCount > 0
                    cursorShape: Qt.PointingHandCursor
                    onClicked: notifRoot.animateClearAll()
                }
            }

            Rectangle {
                Layout.preferredWidth: 48
                Layout.preferredHeight: 38
                radius: 19
                color: qsBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                scale: qsBtnM.pressed ? 0.92 : 1.0

                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                VectorIcon {
                    anchors.centerIn: parent
                    name: "settings"
                    iconSize: 16
                    color: Theme.fgSurface
                }

                MouseArea {
                    id: qsBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: notifRoot.openQuickSettings()
                }
            }
        }
    }
}
