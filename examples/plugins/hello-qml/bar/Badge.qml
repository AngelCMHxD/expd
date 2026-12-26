import QtQuick

Rectangle {
    id: pill
    required property var api

    readonly property string labelText: String((api.config && api.config.label) || "Hello")
    readonly property string posTag: (api.context && api.context.barPosition === "bottom") ? "↓" : "↑"

    implicitWidth: label.implicitWidth + 18
    implicitHeight: 26
    height: 26
    radius: api.context ? api.context.pillRadius : api.theme.radiusPill
    color: api.theme.primaryContainer
    Behavior on color { ColorAnimation { duration: 220 } }

    Text {
        id: label
        anchors.centerIn: parent
        text: pill.posTag + " " + pill.labelText
        color: api.theme.fgPrimaryContainer
        font.family: api.theme.fontSans
        font.pixelSize: 12
        font.weight: Font.DemiBold
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: pill.api.notify(pill.api.meta.name, "Clicked " + pill.api.instanceId)
    }
}
