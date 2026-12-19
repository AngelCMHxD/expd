import QtQuick
import "../../theme"

Item {
    id: notifShelf
    required property var flick
    required property var listCol
    required property var repeater
    required property var groupsModel
    anchors.left: parent.left
    anchors.right: parent.right
    anchors.bottom: parent.bottom
    height: 43
    z: 20

    readonly property bool hasOverflow: notifShelf.flick.contentHeight > notifShelf.flick.height + 6
        && notifShelf.flick.contentY < (notifShelf.flick.contentHeight - notifShelf.flick.height - 6)

    readonly property int overflowCount: {
        const cy = notifShelf.flick.contentY;
        const vh = notifShelf.flick.height;
        const _ch = notifShelf.flick.contentHeight;
        const _lh = notifShelf.listCol.implicitHeight;
        const n = notifShelf.groupsModel.count;
        if (!hasOverflow || n === 0) return 0;

        const cutoff = cy + vh - 34;
        let cnt = 0;
        for (let i = 0; i < n; i++) {
            const slot = notifShelf.repeater.itemAt(i);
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

    // Crisp 3px backing lip so the card above crops cleanly right above the rounded shelf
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

            // Stable delegates bound directly to notifShelf.groupsModel so each icon smoothly
            // pops/scales/slides into and out of the shelf as you scroll
            Repeater {
                model: notifShelf.groupsModel

                delegate: Item {
                    id: shelfSlot
                    required property string appIcon
                    required property int index

                    readonly property bool inShelf: {
                        const cy = notifShelf.flick.contentY;
                        const vh = notifShelf.flick.height;
                        const _ch = notifShelf.flick.contentHeight;
                        const _lh = notifShelf.listCol.implicitHeight;
                        if (!notifShelf.hasOverflow) return false;
                        const slot = notifShelf.repeater.itemAt(index);
                        return slot !== null && (slot.y + slot.height > cy + vh - 34);
                    }

                    width: inShelf ? 26 : 0
                    height: 22
                    clip: false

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
                            visible: shelfSlot.appIcon.length > 0 && status === Image.Ready
                            source: shelfSlot.appIcon
                            fillMode: Image.PreserveAspectFit
                            sourceSize.width: 36
                            sourceSize.height: 36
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

        NumberAnimation {
            id: shelfScrollAnim
            target: notifShelf.flick
            property: "contentY"
            duration: 280
            easing.type: Easing.OutCubic
        }

        MouseArea {
            id: shelfM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                const maxY = Math.max(0, notifShelf.flick.contentHeight - notifShelf.flick.height);
                shelfScrollAnim.to = Math.min(maxY, notifShelf.flick.contentY + 200);
                shelfScrollAnim.restart();
            }
        }
    }
}
