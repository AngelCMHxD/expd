import QtQuick
import QtQuick.Layouts
import "../../theme"
import ".."

ColumnLayout {
    id: nwCol
    property bool editMode: false
    property bool active: false
    anchors.fill: parent
    anchors.margins: 14
    spacing: 8

    readonly property var nState: Core.notifications || ({})
    readonly property int nCount: Number(nState.count || 0)
    readonly property bool dnd: Boolean(nState.dnd)
    readonly property var nHistory: nState.items || []

    RowLayout {
        Layout.fillWidth: true
        spacing: 6
        enabled: !nwCol.editMode

        Text { text: "󰂚"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 14 }
        Text {
            Layout.fillWidth: true
            text: "Notifications" + (nwCol.nCount > 0 ? (" (" + nwCol.nCount + ")") : "")
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 12
            font.weight: Font.DemiBold
        }

        Rectangle {
            Layout.preferredHeight: 22; Layout.preferredWidth: nwDndTxt.implicitWidth + 12; radius: 11
            color: nwCol.dnd ? Theme.primary : Theme.surfaceContainerHigh
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { id: nwDndTxt; anchors.centerIn: parent; text: "DND"; color: nwCol.dnd ? Theme.fgPrimary : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 9; font.weight: Font.DemiBold }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("notifications.toggleDnd") }
        }

        Rectangle {
            visible: nwCol.nCount > 0
            Layout.preferredHeight: 22; Layout.preferredWidth: nwClrTxt.implicitWidth + 12; radius: 11
            color: Theme.surfaceContainerHigh
            scale: nwClrM.pressed ? 0.92 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Rectangle {
                anchors.fill: parent; radius: parent.radius; color: Theme.error
                opacity: nwClrM.containsMouse ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
            }
            Text { id: nwClrTxt; anchors.centerIn: parent; text: "Clear"; color: nwClrM.containsMouse ? Theme.fgError : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 9; font.weight: Font.Medium }
            MouseArea { id: nwClrM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: nwClearAnim.restart() }
        }
    }

    ListModel { id: nwModel }

    function syncNwModel() {
        const list = (nwCol.nHistory || []).slice(0, 3);
        const nextUids = {};
        for (let i = 0; i < list.length; i++) nextUids[String(list[i].id || list[i].uid || i)] = true;
        for (let i = nwModel.count - 1; i >= 0; i--) {
            if (!nextUids[nwModel.get(i).uid]) {
                nwModel.remove(i);
            }
        }
        for (let target = 0; target < list.length; target++) {
            const n = list[target];
            const uid = String(n.id || n.uid || target);
            const appId = String(n.appIcon || n.appName || "");
            let cur = -1;
            for (let j = target; j < nwModel.count; j++) {
                if (nwModel.get(j).uid === uid) { cur = j; break; }
            }
            if (cur === -1) {
                nwModel.insert(target, {
                    uid: uid,
                    rawId: Number(n.id || n.uid || 0),
                    summary: String(n.summary || n.appName || ""),
                    body: String(n.body || ""),
                    appId: appId
                });
            } else if (cur !== target) {
                nwModel.move(cur, target, 1);
            }
        }
    }

    onNHistoryChanged: if (active) syncNwModel()
    Component.onCompleted: if (active) syncNwModel()

    SequentialAnimation {
        id: nwClearAnim
        ParallelAnimation {
            NumberAnimation { target: nwListSlide; property: "x"; to: 24; duration: 130; easing.type: Easing.InCubic }
            NumberAnimation { target: nwListView; property: "opacity"; to: 0.0; duration: 120; easing.type: Easing.OutQuad }
        }
        ScriptAction {
            script: {
                Core.dispatch("notifications.clearAll");
                nwListSlide.x = 0;
                nwListView.opacity = 1.0;
            }
        }
    }

    Text {
        visible: nwCol.nCount === 0
        Layout.fillWidth: true
        Layout.fillHeight: true
        verticalAlignment: Text.AlignVCenter
        horizontalAlignment: Text.AlignHCenter
        text: "All caught up"
        color: Theme.fgSurfaceVariant
        font.family: Theme.fontSans
        font.pixelSize: 11
    }

    ListView {
        id: nwListView
        visible: nwCol.nCount > 0
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        spacing: 8
        interactive: false
        model: nwModel
        transform: Translate { id: nwListSlide; x: 0 }

        add: Transition {
            ParallelAnimation {
                NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: 150; easing.type: Easing.OutQuad }
                NumberAnimation { property: "x"; from: -16; to: 0; duration: 170; easing.type: Easing.OutCubic }
            }
        }
        remove: Transition {
            ParallelAnimation {
                NumberAnimation { property: "opacity"; to: 0.0; duration: 120; easing.type: Easing.OutQuad }
                NumberAnimation { property: "x"; to: 24; duration: 130; easing.type: Easing.InCubic }
            }
        }
        displaced: Transition {
            SpringAnimation { properties: "y"; spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 }
        }

        delegate: Rectangle {
            id: nwRow
            required property string uid
            required property int rawId
            required property string summary
            required property string body
            required property string appId

            width: nwListView.width
            height: 46
            radius: 12
            color: nwRowHover.hovered ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            HoverHandler {
                id: nwRowHover
                enabled: !nwCol.editMode
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 8; anchors.rightMargin: 8; spacing: 8

                ClippingRect {
                    Layout.preferredWidth: 26; Layout.preferredHeight: 26; radius: 8
                    color: Theme.primaryContainer
                    AppIcon {
                        anchors.fill: parent
                        anchors.margins: 3
                        appId: nwRow.appId
                        fallbackName: nwRow.summary
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    Text { Layout.fillWidth: true; elide: Text.ElideRight; text: nwRow.summary; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold }
                    Text { Layout.fillWidth: true; elide: Text.ElideRight; visible: nwRow.body.length > 0; text: nwRow.body; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10 }
                }

                Rectangle {
                    enabled: !nwCol.editMode
                    visible: !nwCol.editMode
                    opacity: nwDelM.containsMouse ? 1.0 : (nwRowHover.hovered ? 0.95 : 0.55)
                    Layout.preferredWidth: 20
                    Layout.preferredHeight: 20
                    radius: 10
                    color: Theme.alpha(Theme.fgSurface, nwRowHover.hovered ? 0.12 : 0.06)
                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    Rectangle {
                        anchors.fill: parent; radius: parent.radius; color: Theme.error
                        opacity: nwDelM.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                    }
                    Text { anchors.centerIn: parent; text: "󰅖"; color: nwDelM.containsMouse ? Theme.fgError : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10 }
                    MouseArea {
                        id: nwDelM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("notifications.dismiss", { id: nwRow.rawId })
                    }
                }
            }
        }
    }
}
