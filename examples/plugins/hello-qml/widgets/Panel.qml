import QtQuick
import QtQuick.Layouts

Item {
    id: panel
    required property var api

    readonly property string labelText: String((api.config && api.config.label) || "Hello")

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 16
        spacing: 6

        Text {
            text: panel.api.meta.name + " · " + panel.api.slotId
            color: panel.api.theme.primary
            font.family: panel.api.theme.fontSans
            font.pixelSize: 12
            font.weight: Font.DemiBold
        }

        Text {
            Layout.fillWidth: true
            elide: Text.ElideRight
            text: panel.labelText
            color: panel.api.theme.fgSurface
            font.family: panel.api.theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }

        Text {
            Layout.fillWidth: true
            elide: Text.ElideRight
            text: "instance: " + panel.api.instanceId
            color: panel.api.theme.fgSurfaceVariant
            font.family: panel.api.theme.fontMono
            font.pixelSize: 10
        }

        Item { Layout.fillHeight: true }
    }
}
