import QtQuick
import QtQuick.Layouts
import Quickshell.Widgets
import "../../theme"

RowLayout {
    id: collapsedGroupRow
    required property var slot
    required property bool cardHovered
    readonly property bool controlsHovered: gCloseM.containsMouse || gPillM.containsMouse
    opacity: (collapsedGroupRow.slot.isGroup && !collapsedGroupRow.slot.expanded) ? 1.0 : 0.0
    visible: collapsedGroupRow.slot.isGroup && opacity > 0.01
    anchors.left: parent.left
    anchors.right: parent.right
    anchors.top: parent.top
    anchors.leftMargin: 14
    anchors.rightMargin: 12
    anchors.topMargin: 12
    spacing: 12

    Behavior on opacity { NumberAnimation { duration: 170; easing.type: Easing.OutQuad } }

    // Full 36px App circular icon
    ClippingRectangle {
        Layout.preferredWidth: 36
        Layout.preferredHeight: 36
        Layout.alignment: Qt.AlignTop
        radius: 18
        color: Theme.primaryContainer

        Image {
            id: grpAppImg
            anchors.fill: parent
            anchors.margins: 4
            visible: collapsedGroupRow.slot.appIcon.length > 0 && status === Image.Ready
            source: collapsedGroupRow.slot.appIcon
            fillMode: Image.PreserveAspectFit
            sourceSize.width: 72
            sourceSize.height: 72
            smooth: true
            mipmap: true
        }

        Text {
            anchors.centerIn: parent
            visible: !grpAppImg.visible
            text: "󰂚"
            color: Theme.fgPrimaryContainer
            font.family: Theme.fontMono
            font.pixelSize: 16
        }
    }

    // Header + up to 2 single-line previews (with 16px pfp only when child has context image)
    ColumnLayout {
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        spacing: 4

        RowLayout {
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            spacing: 6

            Text {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                elide: Text.ElideRight
                text: collapsedGroupRow.slot.appName + "  ·  " + collapsedGroupRow.slot.latestTime
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }

            // Separate hover dismiss × for collapsed group (steady slot, zero reflow)
            Rectangle {
                Layout.preferredWidth: 22
                Layout.preferredHeight: 22
                radius: 11
                readonly property bool shown: collapsedGroupRow.cardHovered || gCloseM.containsMouse || gPillM.containsMouse
                opacity: shown ? 1.0 : 0.0
                color: gCloseM.containsMouse ? Theme.primaryContainer : Theme.alpha(Theme.fgSurface, 0.10)
                Behavior on opacity { NumberAnimation { duration: 120 } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: "󰅖"
                    color: gCloseM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                }

                MouseArea {
                    id: gCloseM
                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: parent.shown
                    cursorShape: Qt.PointingHandCursor
                    onClicked: collapsedGroupRow.slot.requestDismissGroup()
                }
            }

            // Android `[ 3 ⌄ ]` count pill (expands group)
            Rectangle {
                Layout.preferredHeight: 22
                Layout.preferredWidth: gPillRow.implicitWidth + 12
                radius: 11
                color: gPillM.containsMouse
                    ? Theme.primaryContainer
                    : Theme.alpha(Theme.fgSurface, 0.12)
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Row {
                    id: gPillRow
                    anchors.centerIn: parent
                    spacing: 3

                    Text {
                        text: collapsedGroupRow.slot.itemCount
                        color: gPillM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: "󰅀"
                        color: gPillM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                    }
                }

                MouseArea {
                    id: gPillM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: collapsedGroupRow.slot.expanded = true
                }
            }
        }

        Repeater {
            model: collapsedGroupRow.slot.items.slice(0, 2)

            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 6

                // Tiny 16x16 sender/context avatar ONLY when child has a context image (WhatsApp vs DiDi)
                ClippingRectangle {
                    visible: Boolean(modelData.isContextImage) && (modelData.iconSource || "").length > 0
                    Layout.preferredWidth: 16
                    Layout.preferredHeight: 16
                    radius: 8
                    color: Theme.surfaceContainerHighest

                    Image {
                        anchors.fill: parent
                        source: modelData.iconSource || ""
                        fillMode: Image.PreserveAspectCrop
                        sourceSize.width: 32
                        sourceSize.height: 32
                        smooth: true
                        mipmap: true
                    }
                }

                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    maximumLineCount: 1
                    textFormat: Text.StyledText
                    text: {
                        const esc = s => String(s || "")
                            .replace(/&/g, "&amp;")
                            .replace(/</g, "&lt;")
                            .replace(/>/g, "&gt;");
                        const title = esc(modelData.summary || collapsedGroupRow.slot.appName);
                        const body = esc(modelData.body || "");
                        return body.length > 0
                            ? ("<b>" + title + "</b>  " + body)
                            : ("<b>" + title + "</b>");
                    }
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
        }
    }
}
