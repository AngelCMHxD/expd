import Quickshell.Widgets
import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: widgetRoot
    property bool editMode: false
    anchors.fill: parent
    anchors.margins: 14
    spacing: 10

    RowLayout {
        Layout.fillWidth: true
        spacing: 10

        ClippingRectangle {
            Layout.preferredWidth: 46
            Layout.preferredHeight: 46
            radius: 12
            color: Theme.primaryContainer

            Image {
                anchors.fill: parent
                source: Media.artUrl
                fillMode: Image.PreserveAspectCrop
                visible: Media.artUrl.length > 0
                smooth: true
            }
            Text {
                anchors.centerIn: parent
                visible: Media.artUrl.length === 0
                text: "󰎆"
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontMono
                font.pixelSize: 20
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: Media.hasPlayer ? Media.title : "Nothing playing"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                visible: Media.hasPlayer && Media.artist.length > 0
                text: Media.artist
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
        }
    }

    RowLayout {
        Layout.alignment: Qt.AlignHCenter
        spacing: 14
        enabled: !widgetRoot.editMode

        Rectangle {
            Layout.preferredWidth: 32; Layout.preferredHeight: 32; radius: 16
            color: wPrevM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            scale: wPrevM.pressed ? 0.9 : (wPrevM.containsMouse ? 1.06 : 1.0)
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: "󰒮"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea { id: wPrevM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Media.previous() }
        }

        Rectangle {
            Layout.preferredWidth: 40; Layout.preferredHeight: 36
            radius: Media.isPlaying ? 12 : 18
            color: Theme.primary
            scale: wNextPlayM.pressed ? 0.9 : (wNextPlayM.containsMouse ? 1.06 : 1.0)
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: Media.isPlaying ? "󰏤" : "󰐊"; color: Theme.fgPrimary; font.family: Theme.fontMono; font.pixelSize: 18 }
            MouseArea { id: wNextPlayM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Media.togglePlay() }
        }

        Rectangle {
            Layout.preferredWidth: 32; Layout.preferredHeight: 32; radius: 16
            color: wNextM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            scale: wNextM.pressed ? 0.9 : (wNextM.containsMouse ? 1.06 : 1.0)
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: "󰒭"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea { id: wNextM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Media.next() }
        }
    }
}
