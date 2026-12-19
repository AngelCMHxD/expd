import QtQuick
import QtQuick.Layouts
import Quickshell.Widgets
import "../../theme"

RowLayout {
    id: singleRow
    required property var slot
    required property bool cardHovered
    readonly property bool controlsHovered: sDismissM.containsMouse || sExpM.containsMouse
    visible: !singleRow.slot.isGroup && singleRow.slot.firstItem !== null
    anchors.left: parent.left
    anchors.right: parent.right
    anchors.top: parent.top
    anchors.leftMargin: 14
    anchors.rightMargin: 12
    anchors.topMargin: 12
    spacing: 12

    // Left 36px circular icon rail (context image + corner app badge, or app icon)
    Item {
        Layout.preferredWidth: 38
        Layout.preferredHeight: 38
        Layout.alignment: Qt.AlignTop

        ClippingRectangle {
            anchors.centerIn: parent
            width: 36
            height: 36
            radius: 18
            color: Theme.primaryContainer

            Image {
                id: singleIconImg
                anchors.fill: parent
                anchors.margins: (singleRow.slot.firstItem && singleRow.slot.firstItem.isContextImage) ? 0 : 4
                visible: singleRow.slot.firstItem !== null && (singleRow.slot.firstItem.iconSource || "").length > 0 && status === Image.Ready
                source: singleRow.slot.firstItem ? (singleRow.slot.firstItem.iconSource || "") : ""
                fillMode: (singleRow.slot.firstItem && singleRow.slot.firstItem.isContextImage) ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                sourceSize.width: 72
                sourceSize.height: 72
                smooth: true
                mipmap: true
            }

            Text {
                anchors.centerIn: parent
                visible: !singleIconImg.visible
                text: "󰂚"
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontMono
                font.pixelSize: 16
            }
        }

        // Small corner app badge when a context image is shown
        Rectangle {
            visible: singleRow.slot.firstItem !== null
                && singleRow.slot.firstItem.isContextImage
                && (singleRow.slot.firstItem.appBadgeSource || "").length > 0
                && singleBadgeImg.status === Image.Ready
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            width: 16
            height: 16
            radius: 8
            color: Theme.surfaceContainerHigh
            border.width: 1.5
            border.color: Theme.surfaceContainerHigh

            Image {
                id: singleBadgeImg
                anchors.centerIn: parent
                width: 11
                height: 11
                sourceSize.width: 22
                sourceSize.height: 22
                smooth: true
                mipmap: true
                source: singleRow.slot.firstItem ? (singleRow.slot.firstItem.appBadgeSource || "") : ""
            }
        }
    }

    // Right of icon rail: text + optional expanded BigPicture + Actions
    ColumnLayout {
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        spacing: 2

        // When expanded, show Android `App · Time` header line above bold title
        RowLayout {
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            spacing: 6

            ColumnLayout {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                spacing: 2

                Text {
                    visible: singleRow.slot.expanded && singleRow.slot.firstItem !== null && singleRow.slot.firstItem.summary !== singleRow.slot.appName
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    elide: Text.ElideRight
                    text: singleRow.slot.appName + "  ·  " + singleRow.slot.latestTime
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    spacing: 5

                    Text {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        Layout.maximumWidth: implicitWidth
                        text: singleRow.slot.firstItem ? (singleRow.slot.firstItem.summary || singleRow.slot.appName) : ""
                        elide: Text.ElideRight
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }

                    Text {
                        id: timeTxt
                        visible: !singleRow.slot.expanded || (singleRow.slot.firstItem !== null && singleRow.slot.firstItem.summary === singleRow.slot.appName)
                        text: "·  " + singleRow.slot.latestTime
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }

                    Item { Layout.fillWidth: true }
                }
            }

            // Separate hover dismiss × button (keeps steady layout slot so text never reflows)
            Rectangle {
                Layout.preferredWidth: 24
                Layout.preferredHeight: 24
                Layout.alignment: Qt.AlignTop
                radius: 12
                readonly property bool shown: singleRow.cardHovered || sDismissM.containsMouse || sExpM.containsMouse
                opacity: shown ? 1.0 : 0.0
                color: sDismissM.containsMouse
                    ? Theme.primaryContainer
                    : Theme.alpha(Theme.fgSurface, 0.10)

                Behavior on opacity { NumberAnimation { duration: 120 } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: "󰅖"
                    color: sDismissM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                }

                MouseArea {
                    id: sDismissM
                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: parent.shown
                    cursorShape: Qt.PointingHandCursor
                    onClicked: singleRow.slot.requestDismissGroup()
                }
            }

            // Dedicated expand/collapse chevron pill (never dismisses)
            Rectangle {
                Layout.preferredWidth: 24
                Layout.preferredHeight: 24
                Layout.alignment: Qt.AlignTop
                radius: 12
                color: sExpM.containsMouse
                    ? Theme.surfaceContainerHighest
                    : Theme.alpha(Theme.fgSurface, 0.10)

                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: singleRow.slot.expanded ? "󰅃" : "󰅀"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                }

                MouseArea {
                    id: sExpM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: singleRow.slot.expanded = !singleRow.slot.expanded
                }
            }
        }

        Text {
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            visible: singleRow.slot.firstItem !== null && (singleRow.slot.firstItem.body || "").length > 0
            text: singleRow.slot.firstItem ? singleRow.slot.firstItem.body : ""
            wrapMode: singleRow.slot.expanded ? Text.WordWrap : Text.NoWrap
            maximumLineCount: singleRow.slot.expanded ? 12 : 1
            elide: Text.ElideRight
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
        }

        // Smoothly expanding/collapsing BigPicture + Action row
        Item {
            id: singleExtra
            Layout.fillWidth: true
            Layout.preferredHeight: singleRow.slot.expanded ? singleExtraCol.implicitHeight : 0
            clip: true
            opacity: singleRow.slot.expanded ? 1.0 : 0.0

            Behavior on Layout.preferredHeight {
                NumberAnimation { duration: 240; easing.type: Easing.OutCubic }
            }
            Behavior on opacity {
                NumberAnimation { duration: 160; easing.type: Easing.OutQuad }
            }

            ColumnLayout {
                id: singleExtraCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 2

                BigImagePreview {
                    src: singleRow.slot.firstItem
                        ? (singleRow.slot.firstItem.attachmentImage || singleRow.slot.firstItem.contextImage || "")
                        : ""
                    onlyIfLarge: singleRow.slot.firstItem ? !(singleRow.slot.firstItem.attachmentImage || "").length : true
                }

                ActionRow {
                    uid: singleRow.slot.firstItem ? singleRow.slot.firstItem.uid : -1
                    actions: singleRow.slot.firstItem ? singleRow.slot.firstItem.actions : []
                }
            }
        }
    }
}
