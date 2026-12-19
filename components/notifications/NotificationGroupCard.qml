import QtQuick
import "../../theme"
import "../../services"

Item {
    id: grpSlot
    required property int groupCount
    required property real listWidth
    required property string appKey
    required property string appName
    required property string appIcon
    required property string latestTime
    required property int itemCount
    required property string itemsJson
    required property bool removing
    required property bool animateIn
    required property int index

    readonly property var items: {
        try { return JSON.parse(itemsJson); }
        catch (e) { return []; }
    }
    readonly property var firstItem: items.length > 0 ? items[0] : null
    readonly property bool isGroup: items.length > 1

    property bool appeared: !animateIn
    property bool expanded: false
    property bool localRemoving: false
    readonly property bool isRemoving: removing || localRemoving
    readonly property bool isShown: appeared && !isRemoving
    readonly property bool isFirst: index === 0
    readonly property bool isLast: index === grpSlot.groupCount - 1

    readonly property real cardInnerHeight: grpCard.implicitHeight
    readonly property real targetHeight: cardInnerHeight + (isLast ? 0 : 3)

    Component.onCompleted: {
        if (animateIn) {
            Qt.callLater(() => {
                if (grpSlot) grpSlot.appeared = true;
            });
        }
    }

    width: grpSlot.listWidth
    height: isShown ? targetHeight : 0
    clip: true

    Behavior on height {
        NumberAnimation {
            duration: 230
            easing.type: Easing.OutCubic
        }
    }

    Timer {
        id: dismissGrpTimer
        interval: 235
        onTriggered: {
            if (grpSlot.isGroup) Notifications.dismissApp(grpSlot.appKey);
            else if (grpSlot.firstItem) Notifications.dismiss(grpSlot.firstItem.uid);
        }
    }

    function requestDismissGroup() {
        if (localRemoving) return;
        localRemoving = true;
        dismissGrpTimer.restart();
    }

    Rectangle {
        id: grpCard
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        implicitHeight: isGroup
            ? (grpSlot.expanded ? expandedGroupCol.implicitHeight : (collapsedGroupRow.implicitHeight + 24))
            : (singleRow.implicitHeight + 24)
        height: implicitHeight
        clip: true

        Behavior on height {
            NumberAnimation { duration: 240; easing.type: Easing.OutCubic }
        }

        opacity: grpSlot.isShown ? 1.0 : 0.0
        scale: grpSlot.isShown ? 1.0 : 0.92
        transformOrigin: Item.Top

        Behavior on opacity { NumberAnimation { duration: 170; easing.type: Easing.OutQuad } }
        Behavior on scale { SpringAnimation { spring: 11.0; damping: 0.58; epsilon: 0.002 } }

        topLeftRadius: grpSlot.isFirst ? 22 : 6
        topRightRadius: grpSlot.isFirst ? 22 : 6
        bottomLeftRadius: grpSlot.isLast ? 22 : 6
        bottomRightRadius: grpSlot.isLast ? 22 : 6

        Behavior on topLeftRadius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        Behavior on topRightRadius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        Behavior on bottomLeftRadius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        Behavior on bottomRightRadius { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }

        readonly property bool isCardHovered: cardHover.containsMouse || collapsedGroupRow.controlsHovered || singleRow.controlsHovered

        color: (!grpSlot.expanded && isCardHovered)
            ? Theme.surfaceContainerHighest
            : Theme.surfaceContainerHigh
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        MouseArea {
            id: cardHover
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: mouse => {
                if (mouse.button === Qt.RightButton) {
                    grpSlot.requestDismissGroup();
                } else if (grpSlot.isGroup) {
                    if (!grpSlot.expanded) grpSlot.expanded = true;
                } else if (grpSlot.firstItem) {
                    Notifications.openNotification(grpSlot.firstItem.uid);
                }
            }
        }


        SingleNotificationRow {
            id: singleRow
            slot: grpSlot
            cardHovered: cardHover.containsMouse
        }

        CollapsedGroupRow {
            id: collapsedGroupRow
            slot: grpSlot
            cardHovered: cardHover.containsMouse
        }

        ExpandedGroupView {
            id: expandedGroupCol
            slot: grpSlot
        }
    }
}
