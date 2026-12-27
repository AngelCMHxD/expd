import QtQuick
import QtQuick.Layouts
import "../../theme"
import ".."

ColumnLayout {
    id: widgetRoot
    property bool editMode: false
    anchors.fill: parent
    anchors.margins: 14
    spacing: 10

    readonly property var m: Core.media || ({})
    readonly property bool hasPlayer: Boolean(m.hasPlayer)
    readonly property bool isPlaying: Boolean(m.isPlaying)
    readonly property string titleText: String(m.title || "")
    readonly property string artistText: String(m.artist || "")
    readonly property string artSource: m.localArtPath
        ? ("image://expressive/file/" + encodeURIComponent(String(m.localArtPath)))
        : ""

    RowLayout {
        Layout.fillWidth: true
        spacing: 10

        ClippingRect {
            Layout.preferredWidth: 46
            Layout.preferredHeight: 46
            radius: 12
            color: Theme.primaryContainer

            Image {
                anchors.fill: parent
                source: widgetRoot.artSource
                sourceSize.width: 96
                sourceSize.height: 96
                asynchronous: true
                fillMode: Image.PreserveAspectCrop
                visible: widgetRoot.artSource.length > 0 && status === Image.Ready
                smooth: true
            }
            Text {
                anchors.centerIn: parent
                visible: widgetRoot.artSource.length === 0
                text: "󰎆"
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontMono
                font.pixelSize: 20
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Item {
                Layout.fillWidth: true
                implicitHeight: npTitleRow.implicitHeight

                RowLayout {
                    id: npTitleRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    spacing: 4

                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: widgetRoot.hasPlayer && widgetRoot.titleText.length > 0 ? widgetRoot.titleText : "Nothing playing"
                        color: (!widgetRoot.editMode && widgetRoot.hasPlayer && npTitleM.containsMouse) ? Theme.primary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        font.underline: !widgetRoot.editMode && widgetRoot.hasPlayer && npTitleM.containsMouse
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                    }

                    Text {
                        visible: !widgetRoot.editMode && widgetRoot.hasPlayer && npTitleM.containsMouse
                        text: "󰏌"
                        color: Theme.primary
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                    }
                }

                MouseArea {
                    id: npTitleM
                    anchors.fill: parent
                    enabled: !widgetRoot.editMode && widgetRoot.hasPlayer
                    hoverEnabled: true
                    cursorShape: (!widgetRoot.editMode && widgetRoot.hasPlayer) ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: Core.dispatch("media.focusPlayer")
                }
            }
            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                visible: widgetRoot.hasPlayer && widgetRoot.artistText.length > 0
                text: widgetRoot.artistText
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
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: "󰒮"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea { id: wPrevM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.previous") }
        }

        Rectangle {
            Layout.preferredWidth: 40; Layout.preferredHeight: 36
            radius: widgetRoot.isPlaying ? 12 : 18
            color: Theme.primary
            scale: wPlayM.pressed ? 0.9 : (wPlayM.containsMouse ? 1.06 : 1.0)
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: widgetRoot.isPlaying ? "󰏤" : "󰐊"; color: Theme.fgPrimary; font.family: Theme.fontMono; font.pixelSize: 18 }
            MouseArea { id: wPlayM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.togglePlay") }
        }

        Rectangle {
            Layout.preferredWidth: 32; Layout.preferredHeight: 32; radius: 16
            color: wNextM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            scale: wNextM.pressed ? 0.9 : (wNextM.containsMouse ? 1.06 : 1.0)
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: "󰒭"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea { id: wNextM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.next") }
        }
    }
}
