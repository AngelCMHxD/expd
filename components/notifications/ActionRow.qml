import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Flow {
    id: actFlow
    property int uid: -1
    property var actions: []

    visible: actions && actions.length > 0
    Layout.fillWidth: true
    Layout.topMargin: visible ? 6 : 0
    spacing: 14

    Repeater {
        model: actFlow.actions || []

        delegate: Text {
            required property var modelData
            text: modelData.text || ""
            color: actM.containsMouse ? Theme.fgSurface : Theme.primary
            font.family: Theme.fontSans
            font.pixelSize: 12
            font.weight: Font.DemiBold
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            MouseArea {
                id: actM
                anchors.fill: parent
                anchors.margins: -4
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Notifications.invokeAction(actFlow.uid, modelData.identifier)
            }
        }
    }
}
